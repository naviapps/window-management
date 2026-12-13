//! Native macOS window queries and control.
#![cfg(target_os = "macos")]

mod accessibility;
mod capture;
mod placement;

pub use accessibility::{
    AccessibilityError, FocusedWindowCommand, perform_focused_window_command, read_window_frame,
};
pub use capture::capture_accessibility_window;
pub use objc2::MainThreadMarker;
pub use objc2_application_services::{AXError, AXUIElement};
pub use placement::{
    DisplayFallback, WindowPlacementError, move_focused_window, place_focused_window, place_window,
};

use objc2_app_kit::NSRunningApplication;
use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowName, kCGWindowNumber,
    kCGWindowOwnerName, kCGWindowOwnerPID,
};
use serde::Serialize;
use window_management::{Rect, SnapshotFilter, SnapshotIdentityMatch};

type WindowDictionary = CFDictionary<CFString, CFType>;

/// Which result to select from the native list, independently of the list's options.
#[derive(Clone, Copy)]
pub enum Selection {
    All,
    First,
    AtPoint { x: f64, y: f64 },
    Window(u32),
    Owner(u32),
}

/// Result of a window-list request. An empty result means the list was available.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum WindowList {
    Windows(Vec<WindowSnapshot>),
    Owner(Option<i32>),
}

/// A copied window snapshot. Strings are absent when the system omits the metadata.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSnapshot {
    pub window_identifier: u32,
    pub owner_process_identifier: i32,
    pub owner_name: Option<String>,
    pub owner_bundle_identifier: Option<String>,
    pub title: Option<String>,
    #[serde(serialize_with = "serialize_frame")]
    pub frame: Rect,
}

fn serialize_frame<S: serde::Serializer>(
    frame: &Rect,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Frame {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    }
    Frame {
        x: frame.x,
        y: frame.y,
        width: frame.width,
        height: frame.height,
    }
    .serialize(serializer)
}

#[derive(Clone, Copy)]
pub struct Query<'a> {
    pub selection: Selection,
    pub filter: &'a SnapshotFilter,
    pub levels: &'a [i32],
}

impl<'a> Query<'a> {
    /// Select normal-level windows in system front-to-back order.
    pub fn new(selection: Selection, filter: &'a SnapshotFilter) -> Self {
        Self {
            selection,
            filter,
            levels: &[0],
        }
    }

    /// Read the system list using the native window and application lookup.
    /// None indicates the window server is unavailable.
    pub fn read(&self) -> Option<WindowList> {
        let (options, relative) = match self.selection {
            Selection::Window(id) | Selection::Owner(id) => (
                CGWindowListOption::OptionIncludingWindow
                    | CGWindowListOption::ExcludeDesktopElements,
                id,
            ),
            _ => (
                CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
                0,
            ),
        };
        self.read_with(options.bits(), relative, bundle_identifier, |x, y| (x, y))
    }

    /// Override the system list options and synchronous host callbacks.
    pub fn read_with(
        &self,
        options: u32,
        relative_window: u32,
        owner: impl Fn(i32) -> Option<String>,
        transform_point: impl FnOnce(f64, f64) -> (f64, f64),
    ) -> Option<WindowList> {
        let array = CGWindowListCopyWindowInfo(
            CGWindowListOption::from_bits_retain(options),
            relative_window,
        )?;
        Some(unsafe { self.project(&array, owner, transform_point) })
    }

    /// Select from an existing Core Graphics window list.
    ///
    /// # Safety
    /// The array and its entries must remain valid and immutable for the call.
    /// Its entries must be CF objects, and dictionary keys must be CFStrings.
    pub unsafe fn project(
        &self,
        array: &CFArray,
        owner: impl Fn(i32) -> Option<String>,
        transform_point: impl FnOnce(f64, f64) -> (f64, f64),
    ) -> WindowList {
        let mut query = *self;
        if let Selection::AtPoint { x, y } = query.selection {
            let (x, y) = transform_point(x, y);
            query.selection = Selection::AtPoint { x, y };
        }
        // CGWindowListCopyWindowInfo returns an array of Core Foundation dictionaries.
        let rows = unsafe { array.cast_unchecked::<CFType>() };
        let entries = rows
            .iter()
            .filter_map(|value| value.downcast::<CFDictionary>().ok());
        if let Selection::Owner(target) = self.selection {
            // The AX resolver needs the first matching CG owner regardless of layer or geometry.
            return WindowList::Owner(
                entries
                    .filter_map(|entry| {
                        let values = unsafe { entry.cast_unchecked::<CFString, CFType>() };
                        (window_id(values) == Some(target)).then(|| process_id(values))
                    })
                    .next()
                    .flatten(),
            );
        }
        let matches = entries.filter_map(|entry| {
            let values = unsafe { entry.cast_unchecked::<CFString, CFType>() };
            query.snapshot(values, &owner)
        });
        WindowList::Windows(if matches!(self.selection, Selection::All) {
            matches.collect()
        } else {
            matches.take(1).collect()
        })
    }

    fn snapshot(
        &self,
        values: &WindowDictionary,
        owner: &impl Fn(i32) -> Option<String>,
    ) -> Option<WindowSnapshot> {
        let requested = if let Selection::Window(id) = self.selection {
            if window_id(values)? != id {
                return None;
            }
            Some(id)
        } else {
            None
        };
        let layer = values.get(unsafe { kCGWindowLayer })?;
        if !self
            .levels
            .contains(&layer.downcast_ref::<CFNumber>()?.as_i32()?)
        {
            return None;
        }
        let frame = frame(values)?;
        if let Selection::AtPoint { x, y } = self.selection {
            if !frame.contains(x, y) || alpha(values) == Some(0.0) {
                return None;
            }
        }

        let pid = process_id(values)?;
        let id = requested.or_else(|| window_id(values))?;
        let match_identity = self.filter.match_identity(id.into(), pid.into());
        if match_identity == SnapshotIdentityMatch::Excluded {
            return None;
        }
        let bundle_id = owner(pid);
        if match_identity == SnapshotIdentityMatch::RequiresApplicationIdentifier
            && !self
                .filter
                .includes(id.into(), pid.into(), bundle_id.as_deref())
        {
            return None;
        }
        Some(WindowSnapshot {
            window_identifier: id,
            owner_process_identifier: pid,
            owner_name: string(values, unsafe { kCGWindowOwnerName }),
            owner_bundle_identifier: bundle_id,
            title: string(values, unsafe { kCGWindowName }),
            frame: frame.normalized(),
        })
    }
}

pub fn bundle_identifier(pid: i32) -> Option<String> {
    objc2::rc::autoreleasepool(|_| {
        NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?
            .bundleIdentifier()
            .map(|identifier| identifier.to_string())
    })
}

fn integer<T: TryFrom<i64>>(values: &WindowDictionary, key: &CFString) -> Option<T> {
    let value = values.get(key)?;
    let number = value.downcast_ref::<CFNumber>()?;
    // CFNumber conversion can saturate when narrowed directly to i32.
    let integer = number.as_i64()?;
    if number.is_float_type() && number.as_f64()? != integer as f64 {
        return None;
    }
    T::try_from(integer).ok()
}

fn window_id(values: &WindowDictionary) -> Option<u32> {
    integer(values, unsafe { kCGWindowNumber })
}

fn process_id(values: &WindowDictionary) -> Option<i32> {
    let pid = integer(values, unsafe { kCGWindowOwnerPID })?;
    (pid >= 0).then_some(pid)
}

fn alpha(values: &WindowDictionary) -> Option<f64> {
    values
        .get(unsafe { kCGWindowAlpha })?
        .downcast_ref::<CFNumber>()?
        .as_f64()
}

fn string(values: &WindowDictionary, key: &CFString) -> Option<String> {
    values
        .get(key)?
        .downcast_ref::<CFString>()
        .map(ToString::to_string)
}

fn frame(values: &WindowDictionary) -> Option<Rect> {
    let bounds = values.get(unsafe { kCGWindowBounds })?;
    let bounds = bounds.downcast_ref::<CFDictionary>()?;
    let mut frame = CGRect::default();
    // The output points to a valid CGRect and Core Graphics checks the dictionary.
    if !unsafe { CGRectMakeWithDictionaryRepresentation(Some(bounds), &mut frame) } {
        return None;
    }
    let CGRect { origin, size } = frame;
    [origin.x, origin.y, size.width, size.height]
        .iter()
        .all(|value| value.is_finite())
        .then_some(rect(frame))
}

fn rect(frame: CGRect) -> Rect {
    Rect {
        x: frame.origin.x,
        y: frame.origin.y,
        width: frame.size.width,
        height: frame.size.height,
    }
}

fn cg_rect(frame: Rect) -> CGRect {
    CGRect::new(
        CGPoint::new(frame.x, frame.y),
        CGSize::new(frame.width, frame.height),
    )
}
