use std::{cell::Cell, marker::PhantomData, ptr::NonNull};

use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement};
use objc2_core_foundation::{CFRetained, CFString};
use window_management::Rect;

use crate::accessibility::{AccessibilityError, copied_attribute, read_element_frame};

/// A retained Accessibility window selected by hit testing.
///
/// Ownership may move between threads. The native reference stays private, and
/// shared access across threads is prohibited.
///
/// ```compile_fail
/// use window_management_macos::CapturedWindow;
/// fn require_sync<T: Sync>() {}
/// require_sync::<CapturedWindow>();
/// ```
pub struct CapturedWindow {
    pub(super) element: CFRetained<AXUIElement>,
    _exclusive: PhantomData<Cell<()>>,
}

// SAFETY: The SDK owns the retained AX reference, never clones or exposes it,
// and allows only one thread to access it at a time. AX references are Core
// Foundation objects whose retained ownership can be transferred and released
// on another thread. AX operations cannot overlap a safe ownership transfer.
unsafe impl Send for CapturedWindow {}

/// Initialize the Accessibility client on the calling thread without prompting.
pub fn prepare_accessibility_capture() {
    if unsafe { AXIsProcessTrusted() } {
        let _ = unsafe { AXUIElement::new_system_wide() };
    }
}

/// Read the captured window's position and positive size in one query.
///
/// Coordinates use the primary display's top-left origin. The captured
/// element's current messaging timeout stays in effect for this query.
pub fn read_window_frame(window: &CapturedWindow) -> Result<Rect, AccessibilityError> {
    read_element_frame(&window.element)
}

/// Retain the Accessibility window covering a point and report its owner PID.
/// `point` uses the top-left of the primary display as origin. The calling thread
/// does the lookup synchronously without prompting for Accessibility permission.
///
/// `should_continue` is consulted between AX operations. It cannot interrupt an
/// in-progress IPC call. `accepts_owner` runs once after identifying the hit's
/// owner and before inspecting its role or frame. `messaging_timeout` in seconds
/// is set on the hit and any distinct top-level element. A zero `excluded_pid`
/// excludes no process.
pub fn capture_accessibility_window(
    point: (f64, f64),
    excluded_pid: i32,
    messaging_timeout: f32,
    mut should_continue: impl FnMut() -> bool,
    accepts_owner: impl FnOnce(i32) -> bool,
) -> Option<(CapturedWindow, i32)> {
    let (x, y) = (point.0 as f32, point.1 as f32);
    if !x.is_finite()
        || !y.is_finite()
        || !messaging_timeout.is_finite()
        || messaging_timeout <= 0.0
        || !unsafe { AXIsProcessTrusted() }
        || !should_continue()
    {
        return None;
    }

    let system = unsafe { AXUIElement::new_system_wide() };
    let mut hit = std::ptr::null();
    let result = unsafe { system.copy_element_at_position(x, y, NonNull::from(&mut hit)) };
    if result != AXError::Success {
        return None;
    }
    // A successful Copy transfers one reference to the caller.
    let hit = unsafe { CFRetained::from_raw(NonNull::new(hit.cast_mut())?) };
    if !should_continue() {
        return None;
    }
    let (element, pid) = capture_hit(
        hit,
        point,
        excluded_pid,
        messaging_timeout,
        should_continue,
        accepts_owner,
    )?;
    Some((
        CapturedWindow {
            element,
            _exclusive: PhantomData,
        },
        pid,
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Window,
    SheetOrDrawer,
    Other,
}

trait HitElement: Sized {
    fn owner_pid(&self) -> Option<i32>;
    fn role_with_timeout(&self, seconds: f32) -> Option<Role>;
    fn top_level(&self) -> Option<Self>;
    fn frame(&self) -> Option<Rect>;
}

impl HitElement for CFRetained<AXUIElement> {
    fn owner_pid(&self) -> Option<i32> {
        let mut pid = 0;
        let status = unsafe { self.pid(NonNull::from(&mut pid)) };
        (status == AXError::Success).then_some(pid)
    }

    fn role_with_timeout(&self, seconds: f32) -> Option<Role> {
        if unsafe { self.set_messaging_timeout(seconds) } != AXError::Success {
            return None;
        }
        let role = copied_attribute::<CFString>(self, "AXRole").ok()??;
        Some(if *role == *CFString::from_static_str("AXWindow") {
            Role::Window
        } else if *role == *CFString::from_static_str("AXSheet")
            || *role == *CFString::from_static_str("AXDrawer")
        {
            Role::SheetOrDrawer
        } else {
            Role::Other
        })
    }

    fn top_level(&self) -> Option<Self> {
        copied_attribute(self, "AXTopLevelUIElement").ok()?
    }

    fn frame(&self) -> Option<Rect> {
        read_element_frame(self).ok()
    }
}

fn capture_hit<E: HitElement>(
    hit: E,
    (x, y): (f64, f64),
    excluded_pid: i32,
    messaging_timeout: f32,
    mut should_continue: impl FnMut() -> bool,
    accepts_owner: impl FnOnce(i32) -> bool,
) -> Option<(E, i32)> {
    let pid = hit
        .owner_pid()
        .filter(|pid| *pid > 0 && *pid != excluded_pid)?;
    if !accepts_owner(pid) || !should_continue() {
        return None;
    }
    let window = match hit.role_with_timeout(messaging_timeout)? {
        Role::Window => hit,
        Role::SheetOrDrawer => return None,
        Role::Other if should_continue() => {
            let window = hit.top_level()?;
            if !should_continue() || window.role_with_timeout(messaging_timeout)? != Role::Window {
                return None;
            }
            window
        }
        Role::Other => return None,
    };
    if !should_continue()
        || window.owner_pid()? != pid
        || !should_continue()
        || !window.frame()?.contains(x, y)
    {
        return None;
    }
    should_continue().then_some((window, pid))
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINT: (f64, f64) = (-40.0, -20.0);
    const TIMEOUT: f32 = 0.016;

    #[test]
    fn retained_reference_keeps_its_identity_when_moved_to_another_thread() {
        let current_pid = i32::try_from(std::process::id()).unwrap();
        // Use an application element to exercise ownership transfer without
        // requiring permission to query or change a live window.
        let (captured, address) = std::thread::spawn(move || {
            let element = unsafe { AXUIElement::new_application(current_pid) };
            let address = CFRetained::as_ptr(&element).as_ptr() as usize;
            let captured = CapturedWindow {
                element,
                _exclusive: PhantomData,
            };
            (captured, address)
        })
        .join()
        .unwrap();
        assert_eq!(
            CFRetained::as_ptr(&captured.element).as_ptr() as usize,
            address
        );
        assert_eq!(captured.element.owner_pid(), Some(current_pid));
    }

    struct Element {
        role: Role,
        pid: i32,
        top: Option<Box<Element>>,
        frame: Rect,
    }

    impl Element {
        fn new(role: Role, pid: i32) -> Self {
            Self {
                role,
                pid,
                top: None,
                frame: Rect {
                    x: -80.0,
                    y: -30.0,
                    width: 120.0,
                    height: 50.0,
                },
            }
        }

        fn child_of(window: Element) -> Self {
            Self {
                top: Some(Box::new(window)),
                ..Self::new(Role::Other, 17)
            }
        }
    }

    impl HitElement for Element {
        fn owner_pid(&self) -> Option<i32> {
            Some(self.pid)
        }

        fn role_with_timeout(&self, seconds: f32) -> Option<Role> {
            assert_eq!(seconds, TIMEOUT);
            Some(self.role)
        }

        fn top_level(&self) -> Option<Self> {
            assert!(self.role == Role::Other);
            let top = self.top.as_ref()?;
            Some(Self {
                frame: top.frame,
                ..Self::new(top.role, top.pid)
            })
        }

        fn frame(&self) -> Option<Rect> {
            assert!(self.role == Role::Window);
            Some(self.frame)
        }
    }

    #[test]
    fn nonfinite_capture_point_returns_before_invoking_callbacks() {
        let result = capture_accessibility_window(
            (f64::NAN, POINT.1),
            0,
            TIMEOUT,
            || panic!("invalid input must not call the continuation"),
            |_| panic!("invalid input must not query an owner"),
        );
        assert!(result.is_none());
    }

    #[test]
    fn captures_a_direct_or_enclosing_window_only_for_an_accepted_owner() {
        let direct = Element::new(Role::Window, 17);
        let child = Element::child_of(Element::new(Role::Window, 17));
        for hit in [direct, child] {
            let (window, pid) =
                capture_hit(hit, POINT, 20, TIMEOUT, || true, |pid| pid == 17).unwrap();
            assert!(window.role == Role::Window);
            assert_eq!(pid, 17);
        }
        for (pid, excluded) in [(0, 20), (-1, 20), (17, 17)] {
            assert!(
                capture_hit(
                    Element::new(Role::Window, pid),
                    POINT,
                    excluded,
                    TIMEOUT,
                    || true,
                    |_| panic!("rejected owner")
                )
                .is_none()
            );
        }
        assert!(
            capture_hit(
                Element::new(Role::Window, 17),
                POINT,
                0,
                TIMEOUT,
                || panic!("owner rejected the hit"),
                |_| false
            )
            .is_none()
        );
    }

    #[test]
    fn never_uses_sheets_drawers_other_processes_or_frames_that_miss_the_point() {
        let sheet = Element {
            role: Role::SheetOrDrawer,
            ..Element::child_of(Element::new(Role::Window, 17))
        };
        for hit in [
            sheet,
            Element::child_of(Element::new(Role::Window, 20)),
            Element::child_of(Element::new(Role::Other, 17)),
            Element::new(Role::Other, 17),
        ] {
            assert!(capture_hit(hit, POINT, 0, TIMEOUT, || true, |_| true).is_none());
        }
        let hit = Element::new(Role::Window, 17);
        let upper_edge = (hit.frame.x + hit.frame.width, POINT.1);
        assert!(capture_hit(hit, upper_edge, 0, TIMEOUT, || true, |_| true).is_none());
    }

    #[test]
    fn expired_queries_discard_the_result_at_each_checkpoint() {
        for checkpoint in 1..=6 {
            let checks = Cell::new(0);
            let result = capture_hit(
                Element::child_of(Element::new(Role::Window, 17)),
                POINT,
                0,
                TIMEOUT,
                || {
                    checks.set(checks.get() + 1);
                    checks.get() < checkpoint
                },
                |_| true,
            );
            assert!(result.is_none());
            assert_eq!(checks.get(), checkpoint);
        }
    }
}
