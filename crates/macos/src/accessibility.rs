use std::{fmt, ptr::NonNull};

use objc2::MainThreadMarker;
use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFRetained, CFString, CFType, CGPoint, CGRect, CGSize, ConcreteType};
use objc2_core_graphics::CGRectStandardize;
use window_management::Rect;

use crate::{cg_rect, rect};

const POSITION: &str = "AXPosition";
const SIZE: &str = "AXSize";

/// Why a native Accessibility window could not be acquired, read, or changed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessibilityError {
    AccessibilityNotTrusted,
    ApplicationUnavailable,
    WindowUnavailable,
    InvalidAccessibilityValue,
    Native(AXError),
}

impl fmt::Display for AccessibilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AccessibilityNotTrusted => f.write_str("Accessibility access is unavailable"),
            Self::ApplicationUnavailable => f.write_str("The focused application is unavailable"),
            Self::WindowUnavailable => f.write_str("The focused window is unavailable"),
            Self::InvalidAccessibilityValue => {
                f.write_str("Accessibility returned an invalid value")
            }
            Self::Native(error) => write!(f, "Accessibility returned error {}", error.0),
        }
    }
}

impl std::error::Error for AccessibilityError {}

pub(super) trait FrameWindow {
    fn read_frame(&self) -> Result<Rect, AccessibilityError>;
    fn write_frame(&self, frame: Rect, resize: bool) -> Result<(), AccessibilityError>;
}

struct FocusedWindow(CFRetained<AXUIElement>);

pub(super) fn focused_window(
    _main: MainThreadMarker,
) -> Result<impl FrameWindow, AccessibilityError> {
    // This query never requests permissions or shows a prompt.
    if !unsafe { AXIsProcessTrusted() } {
        return Err(AccessibilityError::AccessibilityNotTrusted);
    }
    // The binding adopts the owned reference returned by the system.
    let system = unsafe { AXUIElement::new_system_wide() };
    let app = element_attribute(&system, "AXFocusedApplication")?
        .ok_or(AccessibilityError::ApplicationUnavailable)?;
    let window =
        element_attribute(&app, "AXFocusedWindow")?.ok_or(AccessibilityError::WindowUnavailable)?;
    Ok(FocusedWindow(window))
}

fn element_attribute(
    parent: &AXUIElement,
    name: &'static str,
) -> Result<Option<CFRetained<AXUIElement>>, AccessibilityError> {
    match copied_attribute(parent, name) {
        Err(AccessibilityError::Native(AXError::AttributeUnsupported | AXError::NoValue)) => {
            Ok(None)
        }
        result => result,
    }
}

fn copied_attribute<T: ConcreteType>(
    element: &AXUIElement,
    name: &'static str,
) -> Result<Option<CFRetained<T>>, AccessibilityError> {
    let mut value: *const CFType = std::ptr::null();
    let attribute = CFString::from_static_str(name);
    // The element, attribute, and output pointer remain valid for this call.
    let status = unsafe { element.copy_attribute_value(&attribute, NonNull::from(&mut value)) };
    if status != AXError::Success {
        return Err(AccessibilityError::Native(status));
    }
    NonNull::new(value.cast_mut())
        .map(|value| {
            // A successful Copy transfers one owned reference, if present.
            let retained = unsafe { CFRetained::from_raw(value) };
            retained
                .downcast()
                .map_err(|_| AccessibilityError::InvalidAccessibilityValue)
        })
        .transpose()
}

impl FrameWindow for FocusedWindow {
    fn read_frame(&self) -> Result<Rect, AccessibilityError> {
        let position = copied_attribute::<AXValue>(&self.0, POSITION)?
            .ok_or(AccessibilityError::InvalidAccessibilityValue)?;
        let origin = point(&position)?;
        let size = copied_attribute::<AXValue>(&self.0, SIZE)?
            .ok_or(AccessibilityError::InvalidAccessibilityValue)?;
        Ok(rect(CGRect::new(origin, dimensions(&size)?)))
    }

    fn write_frame(&self, frame: Rect, resize: bool) -> Result<(), AccessibilityError> {
        write_frame(
            frame,
            resize,
            || {
                let mut settable = 1;
                let size = CFString::from_static_str(SIZE);
                // The pointer remains writable for this call.
                let status = unsafe {
                    self.0
                        .is_attribute_settable(&size, NonNull::from(&mut settable))
                };
                status_result(status).map(|()| settable != 0)
            },
            |name, value| {
                let name = CFString::from_static_str(name);
                // The attribute and value remain valid for this call.
                let status = unsafe { self.0.set_attribute_value(&name, value) };
                status_result(status)
            },
        )
    }
}

fn status_result(status: AXError) -> Result<(), AccessibilityError> {
    if status == AXError::Success {
        Ok(())
    } else {
        Err(AccessibilityError::Native(status))
    }
}

fn point(value: &AXValue) -> Result<CGPoint, AccessibilityError> {
    let mut point = CGPoint::ZERO;
    // CGPoint has the requested type's output layout.
    if unsafe { value.value(AXValueType::CGPoint, NonNull::from(&mut point).cast()) }
        && point.x.is_finite()
        && point.y.is_finite()
    {
        Ok(point)
    } else {
        Err(AccessibilityError::InvalidAccessibilityValue)
    }
}

fn dimensions(value: &AXValue) -> Result<CGSize, AccessibilityError> {
    let mut size = CGSize::ZERO;
    // CGSize has the requested type's output layout.
    if unsafe { value.value(AXValueType::CGSize, NonNull::from(&mut size).cast()) }
        && size.width.is_finite()
        && size.height.is_finite()
    {
        Ok(size)
    } else {
        Err(AccessibilityError::InvalidAccessibilityValue)
    }
}

fn write_frame(
    frame: Rect,
    resize: bool,
    size_is_settable: impl FnOnce() -> Result<bool, AccessibilityError>,
    mut set: impl FnMut(&'static str, &AXValue) -> Result<(), AccessibilityError>,
) -> Result<(), AccessibilityError> {
    let frame = CGRectStandardize(cg_rect(frame));
    if !frame.origin.x.is_finite() || !frame.origin.y.is_finite() {
        return Err(AccessibilityError::InvalidAccessibilityValue);
    }
    // AXValueCreate copies the CGPoint using its matching type.
    let position =
        unsafe { AXValue::new(AXValueType::CGPoint, NonNull::from(&frame.origin).cast()) }
            .ok_or(AccessibilityError::InvalidAccessibilityValue)?;
    let size = if resize {
        if !frame.size.width.is_finite() || !frame.size.height.is_finite() {
            return Err(AccessibilityError::InvalidAccessibilityValue);
        }
        // AXValueCreate copies the CGSize using its matching type.
        let value = unsafe { AXValue::new(AXValueType::CGSize, NonNull::from(&frame.size).cast()) }
            .ok_or(AccessibilityError::InvalidAccessibilityValue)?;
        // A failed capability query is inconclusive. Only a known read-only size blocks the move.
        if size_is_settable() == Ok(false) {
            return Err(AccessibilityError::Native(AXError::AttributeUnsupported));
        }
        Some(value)
    } else {
        None
    };
    set(POSITION, &position)?;
    if let Some(size) = size {
        set(SIZE, &size)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Rect = Rect {
        x: 11.0,
        y: 22.0,
        width: -10.0,
        height: -20.0,
    };

    #[test]
    fn read_only_size_blocks_both_writes() {
        assert_eq!(
            write_frame(FRAME, true, || Ok(false), |_, _| panic!("no write")),
            Err(AccessibilityError::Native(AXError::AttributeUnsupported))
        );
    }

    #[test]
    fn unavailable_preflight_allows_standardized_position_then_size_writes() {
        let mut attributes = vec![];
        let result = write_frame(
            FRAME,
            true,
            || Err(AccessibilityError::Native(AXError::CannotComplete)),
            |name, value| {
                attributes.push(name);
                if name == POSITION {
                    assert_eq!(point(value), Ok(CGPoint::new(1.0, 2.0)));
                    assert_eq!(
                        dimensions(value),
                        Err(AccessibilityError::InvalidAccessibilityValue)
                    );
                } else {
                    assert_eq!(dimensions(value), Ok(CGSize::new(10.0, 20.0)));
                }
                Ok(())
            },
        );
        assert_eq!(result, Ok(()));
        assert_eq!(attributes, [POSITION, SIZE]);
    }

    #[test]
    fn position_only_never_preflights_size_and_a_failed_position_stops_writes() {
        let error = AccessibilityError::Native(AXError::CannotComplete);
        let mut attributes = vec![];
        assert_eq!(
            write_frame(
                FRAME,
                false,
                || panic!("no size preflight"),
                |name, _| {
                    attributes.push(name);
                    Ok(())
                }
            ),
            Ok(())
        );
        assert_eq!(attributes, [POSITION]);
        attributes.clear();
        assert_eq!(
            write_frame(
                FRAME,
                true,
                || Ok(true),
                |name, _| {
                    attributes.push(name);
                    Err(error)
                }
            ),
            Err(error)
        );
        assert_eq!(attributes, [POSITION]);
    }
}
