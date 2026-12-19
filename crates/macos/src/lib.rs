//! Native macOS window queries and control.
#![cfg(target_os = "macos")]

mod accessibility;
mod capture;
mod placement;

pub use accessibility::{AccessibilityError, FocusedWindowCommand, perform_focused_window_command};
pub use capture::{
    CapturedWindow, capture_accessibility_window, prepare_accessibility_capture, read_window_frame,
};
pub use objc2::MainThreadMarker;
pub use objc2_application_services::AXError;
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
use window_management::{Rect, SnapshotFilter};

type WindowDictionary = CFDictionary<CFString, CFType>;

/// Which result to select from the native list, independently of the list's options.
#[derive(Clone, Copy)]
pub enum Selection {
    All,
    First,
    AtPoint { x: f64, y: f64 },
    Window(u32),
}

impl Selection {
    fn default_list_options(self) -> (CGWindowListOption, u32) {
        match self {
            Self::Window(id) => (
                CGWindowListOption::OptionIncludingWindow
                    | CGWindowListOption::ExcludeDesktopElements,
                id,
            ),
            _ => (
                CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
                0,
            ),
        }
    }
}

/// A copied window snapshot. Strings are absent when the system omits the metadata.
#[derive(Debug)]
pub struct WindowSnapshot {
    pub window_identifier: u32,
    pub owner_process_identifier: i32,
    pub owner_name: Option<String>,
    pub owner_bundle_identifier: Option<String>,
    pub title: Option<String>,
    pub frame: Rect,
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
    /// None indicates the window server is unavailable. An empty list means no matches.
    pub fn read(&self) -> Option<Vec<WindowSnapshot>> {
        self.read_default_with(bundle_identifier, |x, y| (x, y))
    }

    /// Read the default system list using synchronous host callbacks.
    pub fn read_default_with(
        &self,
        owner: impl Fn(i32) -> Option<String>,
        transform_point: impl FnOnce(f64, f64) -> (f64, f64),
    ) -> Option<Vec<WindowSnapshot>> {
        let (options, relative) = self.selection.default_list_options();
        self.read_with(options.bits(), relative, owner, transform_point)
    }

    /// Override the system list options and synchronous host callbacks.
    pub fn read_with(
        &self,
        options: u32,
        relative_window: u32,
        owner: impl Fn(i32) -> Option<String>,
        transform_point: impl FnOnce(f64, f64) -> (f64, f64),
    ) -> Option<Vec<WindowSnapshot>> {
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
    ) -> Vec<WindowSnapshot> {
        let mut query = *self;
        if let Selection::AtPoint { x, y } = query.selection {
            let (x, y) = transform_point(x, y);
            query.selection = Selection::AtPoint { x, y };
        }
        // CGWindowListCopyWindowInfo returns an array of Core Foundation dictionaries.
        let rows = unsafe { array.cast_unchecked::<CFType>() };
        let matches = rows.iter().filter_map(|value| {
            let entry = value.downcast::<CFDictionary>().ok()?;
            let values = unsafe { entry.cast_unchecked::<CFString, CFType>() };
            query.snapshot(values, &owner)
        });
        if matches!(self.selection, Selection::All) {
            matches.collect()
        } else {
            matches.take(1).collect()
        }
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
        let filter = self.filter;
        if !filter.includes_native_candidate(id.into(), pid.into(), true) {
            return None;
        }
        let bundle_id = owner(pid);
        if !filter.matches_application_identifier(bundle_id.as_deref()) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_selection_uses_the_expected_default_window_list() {
        let on_screen =
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        for selection in [
            Selection::All,
            Selection::First,
            Selection::AtPoint { x: 4.0, y: 5.0 },
        ] {
            let (options, relative) = selection.default_list_options();
            assert_eq!(options.bits(), on_screen.bits());
            assert_eq!(relative, 0);
        }

        let including_window =
            CGWindowListOption::OptionIncludingWindow | CGWindowListOption::ExcludeDesktopElements;
        let (options, relative) = Selection::Window(42).default_list_options();
        assert_eq!(options.bits(), including_window.bits());
        assert_eq!(relative, 42);
    }
}
