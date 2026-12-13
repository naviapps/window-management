use super::{
    RectResult,
    snapshots::WindowFilter,
    values::{Json, MoveRequestValue, PlacementRequestValue},
};
use std::ffi::c_void;

#[cfg(target_os = "macos")]
unsafe fn borrowed_window<'a>(
    window: *const c_void,
) -> Option<&'a window_management_macos::AXUIElement> {
    unsafe { window.cast::<objc2_core_foundation::CFType>().as_ref() }
        .and_then(objc2_core_foundation::CFType::downcast_ref)
}

#[repr(C)]
pub struct MacOSCapturedWindow {
    /// An owned (+1) AXUIElement, or null on a miss.
    pub window: *const c_void,
    pub process_identifier: i32,
}

/// Capture the Accessibility window at a point in primary-display top-left
/// coordinates. The caller owns any deadline. The per-element
/// messaging timeout is expressed in seconds. A zero excluded_pid excludes no
/// process. A hit owns one Core Foundation reference. Release it with CFRelease.
/// A miss returns a null window and zero PID. The operation does not prompt.
///
/// # Safety
/// Callback functions and context must remain valid throughout the call. They
/// run synchronously on the caller's thread. Callbacks return zero to reject.
/// A null callback accepts unconditionally. Cancellation cannot interrupt an
/// in-progress Accessibility call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_capture_window(
    x: f64,
    y: f64,
    excluded_pid: i32,
    messaging_timeout: f32,
    context: *const c_void,
    should_continue: Option<unsafe extern "C" fn(*const c_void) -> u32>,
    accepts_owner: Option<unsafe extern "C" fn(*const c_void, i32) -> u32>,
) -> MacOSCapturedWindow {
    #[cfg(not(target_os = "macos"))]
    let _ = (
        x,
        y,
        excluded_pid,
        messaging_timeout,
        context,
        should_continue,
        accepts_owner,
    );
    #[cfg(target_os = "macos")]
    {
        use objc2_core_foundation::CFRetained;
        use window_management_macos::capture_accessibility_window;

        if let Some((window, process_identifier)) = capture_accessibility_window(
            (x, y),
            excluded_pid,
            messaging_timeout,
            || should_continue.is_none_or(|callback| unsafe { callback(context) } != 0),
            |pid| accepts_owner.is_none_or(|callback| unsafe { callback(context, pid) } != 0),
        ) {
            return MacOSCapturedWindow {
                window: CFRetained::into_raw(window).as_ptr().cast(),
                process_identifier,
            };
        }
    }
    MacOSCapturedWindow {
        window: std::ptr::null(),
        process_identifier: 0,
    }
}

#[allow(dead_code)] // Keep the full status set in the portable header.
#[repr(C)]
pub enum MacOSPlacementStatus {
    Success = 0,
    InvalidArgument = 1,
    AccessibilityPermissionDenied = 2,
    WindowUnavailable = 3,
    DisplayNotFound = 4,
    FrameNotWritable = 5,
    UnsupportedPlatform = 6,
}

#[cfg(target_os = "macos")]
fn display_fallback(fallback: u32) -> window_management_macos::DisplayFallback {
    if fallback == 0 {
        window_management_macos::DisplayFallback::None
    } else {
        window_management_macos::DisplayFallback::FirstDisplay
    }
}

#[cfg(target_os = "macos")]
fn placement_status(
    result: Result<(), window_management_macos::WindowPlacementError>,
) -> MacOSPlacementStatus {
    use window_management_macos::{AccessibilityError, WindowPlacementError};

    match result {
        Ok(()) => MacOSPlacementStatus::Success,
        Err(
            WindowPlacementError::ReadFrame(AccessibilityError::AccessibilityNotTrusted)
            | WindowPlacementError::SetFrame(AccessibilityError::AccessibilityNotTrusted),
        ) => MacOSPlacementStatus::AccessibilityPermissionDenied,
        Err(
            WindowPlacementError::ReadFrame(_)
            | WindowPlacementError::SetFrame(
                AccessibilityError::ApplicationUnavailable | AccessibilityError::WindowUnavailable,
            ),
        ) => MacOSPlacementStatus::WindowUnavailable,
        Err(WindowPlacementError::DisplayNotFound(_)) => MacOSPlacementStatus::DisplayNotFound,
        Err(WindowPlacementError::SetFrame(_)) => MacOSPlacementStatus::FrameNotWritable,
    }
}

/// Place the window focused when the request begins. Requires the macOS main
/// thread, and a nonzero fallback allows the first ordered display.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_macos_place_focused_window(
    request: PlacementRequestValue,
    fallback: u32,
) -> MacOSPlacementStatus {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (request, fallback);
        MacOSPlacementStatus::UnsupportedPlatform
    }
    #[cfg(target_os = "macos")]
    {
        use window_management_macos::{MainThreadMarker, place_focused_window};

        let (Some(main), Some(request)) = (MainThreadMarker::new(), request.read()) else {
            return MacOSPlacementStatus::InvalidArgument;
        };
        placement_status(place_focused_window(
            main,
            request,
            display_fallback(fallback),
        ))
    }
}

/// Move the window focused when the request begins to the adjacent ordered
/// display. Requires the macOS main thread. Nonzero fallback permits the first
/// display when the current display cannot be resolved.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_macos_move_focused_window(
    request: MoveRequestValue,
    fallback: u32,
) -> MacOSPlacementStatus {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (request, fallback);
        MacOSPlacementStatus::UnsupportedPlatform
    }
    #[cfg(target_os = "macos")]
    {
        use window_management_macos::{MainThreadMarker, move_focused_window};

        let (Some(main), Some(request)) = (MainThreadMarker::new(), request.read()) else {
            return MacOSPlacementStatus::InvalidArgument;
        };
        placement_status(move_focused_window(
            main,
            request,
            display_fallback(fallback),
        ))
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_CLOSE: u32 = 0;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_MINIMIZE: u32 = 1;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_TOGGLE_FULL_SCREEN: u32 = 2;

#[allow(dead_code)] // Keep the full status set in the portable header.
#[repr(C)]
pub enum MacOSFocusedWindowCommandStatus {
    Success = 0,
    InvalidArgument = 1,
    AccessibilityPermissionDenied = 2,
    WindowUnavailable = 3,
    UnsupportedOperation = 4,
    CommandFailed = 5,
    UnsupportedPlatform = 6,
}

/// Request a close, minimize or full-screen toggle on the window focused at
/// entry. Requires the macOS main thread. A successful request may complete
/// asynchronously, and the target app controls any save prompt.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_macos_perform_focused_window_command(
    command: u32,
) -> MacOSFocusedWindowCommandStatus {
    use MacOSFocusedWindowCommandStatus as Status;

    #[cfg(not(target_os = "macos"))]
    {
        let _ = command;
        Status::UnsupportedPlatform
    }
    #[cfg(target_os = "macos")]
    {
        use window_management_macos::{
            AXError, AccessibilityError, FocusedWindowCommand, MainThreadMarker,
            perform_focused_window_command,
        };

        let Some(main) = MainThreadMarker::new() else {
            return Status::InvalidArgument;
        };
        let command = match command {
            WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_CLOSE => FocusedWindowCommand::Close,
            WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_MINIMIZE => FocusedWindowCommand::Minimize,
            WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_TOGGLE_FULL_SCREEN => {
                FocusedWindowCommand::ToggleFullScreen
            }
            _ => return Status::InvalidArgument,
        };
        match perform_focused_window_command(main, command) {
            Ok(()) => Status::Success,
            Err(AccessibilityError::AccessibilityNotTrusted) => {
                Status::AccessibilityPermissionDenied
            }
            Err(
                AccessibilityError::ApplicationUnavailable
                | AccessibilityError::WindowUnavailable
                | AccessibilityError::Native(AXError::InvalidUIElement),
            ) => Status::WindowUnavailable,
            Err(
                AccessibilityError::UnsupportedOperation
                | AccessibilityError::Native(
                    AXError::ActionUnsupported | AXError::AttributeUnsupported,
                ),
            ) => Status::UnsupportedOperation,
            Err(_) => Status::CommandFailed,
        }
    }
}

/// Place the captured AX window on the macOS main thread. A nonzero fallback
/// value allows the first ordered display if the requested display is missing.
/// The window is borrowed synchronously and its Accessibility messaging
/// timeout is set to 0.2 seconds. No replacement window is resolved.
///
/// # Safety
/// On macOS, a nonnull window must point to a live Core Foundation object
/// retained by the caller until this call returns. Other platforms do not
/// access the pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_place_window(
    request: PlacementRequestValue,
    window: *const c_void,
    fallback: u32,
) -> MacOSPlacementStatus {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (request, window, fallback);
        MacOSPlacementStatus::UnsupportedPlatform
    }
    #[cfg(target_os = "macos")]
    {
        use window_management_macos::{MainThreadMarker, place_window};

        let (Some(main), Some(request)) = (MainThreadMarker::new(), request.read()) else {
            return MacOSPlacementStatus::InvalidArgument;
        };
        let Some(window) = (unsafe { borrowed_window(window) }) else {
            return MacOSPlacementStatus::InvalidArgument;
        };
        placement_status(place_window(
            main,
            window,
            request,
            display_fallback(fallback),
        ))
    }
}

/// Read the captured window's finite, positive-sized frame in Accessibility
/// coordinates. This read can run on the caller's thread and leaves the element's
/// messaging timeout unchanged. Code 1 indicates an unavailable or unsupported
/// frame and returns a zero rectangle.
///
/// # Safety
/// On macOS, a nonnull window must point to a live Core Foundation object
/// retained by the caller until this call returns. Other platforms do not
/// access the pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_captured_window_frame(
    window: *const c_void,
) -> RectResult {
    #[cfg(not(target_os = "macos"))]
    let frame = {
        let _ = window;
        None
    };
    #[cfg(target_os = "macos")]
    let frame = unsafe { borrowed_window(window) }
        .and_then(|window| window_management_macos::read_window_frame(window).ok());
    RectResult {
        code: u32::from(frame.is_none()),
        frame: frame.unwrap_or_default(),
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn captured_frame_rejects_other_core_foundation_objects() {
    let string = objc2_core_foundation::CFString::from_str("not a window");
    let pointer = std::ptr::from_ref(&*string).cast();
    let result = unsafe { window_management_macos_captured_window_frame(pointer) };
    assert_eq!(result.code, 1);
    assert_eq!(result.frame, window_management::Rect::default());
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn focused_effects_reject_background_threads() {
    std::thread::spawn(|| {
        assert!(matches!(
            window_management_macos_place_focused_window(PlacementRequestValue::default(), 0),
            MacOSPlacementStatus::InvalidArgument
        ));
        assert!(matches!(
            window_management_macos_move_focused_window(MoveRequestValue::default(), 0),
            MacOSPlacementStatus::InvalidArgument
        ));
        for command in [
            WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_CLOSE,
            WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_MINIMIZE,
            WINDOW_MANAGEMENT_MACOS_FOCUSED_WINDOW_TOGGLE_FULL_SCREEN,
        ] {
            assert!(matches!(
                window_management_macos_perform_focused_window_command(command),
                MacOSFocusedWindowCommandStatus::InvalidArgument
            ));
        }
    })
    .join()
    .unwrap();
}

#[repr(C)]
pub struct MacOSWindowListRequest {
    /// 0 all matches, 1 first match, 2 hit test, 3 exact window, 4 exact window owner.
    pub selection: u32,
    pub options: u32,
    pub relative_window_identifier: u32,
    pub target_window_identifier: u32,
    pub x: f64,
    pub y: f64,
}

/// Returns owned JSON containing window snapshots (or an optional process ID for
/// owner queries). A null result indicates an unavailable source or unsupported OS.
/// Destroy the result with window_management_json_destroy.
///
/// # Safety
/// The optional filter must be live and immutable. Nonempty levels must be readable
/// for level_count elements. An optional source is a CFArray of immutable Core
/// Foundation dictionaries with CFString keys and live Core Foundation values. The callback and its context are
/// borrowed only during this call. The owner resolver returns a retained (+1)
/// CFString or null. The point transform must not retain its scalar pointers.
/// Neither callback may mutate input objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_window_list(
    request: MacOSWindowListRequest,
    filter: *const WindowFilter,
    levels: *const i32,
    level_count: usize,
    source: *const c_void,
    context: *const c_void,
    owner: Option<unsafe extern "C" fn(*const c_void, i32) -> *const c_void>,
    point: Option<unsafe extern "C" fn(*const c_void, *mut f64, *mut f64)>,
) -> *mut Json {
    #[cfg(not(target_os = "macos"))]
    let _ = (
        request,
        filter,
        levels,
        level_count,
        source,
        context,
        owner,
        point,
    );
    #[cfg(target_os = "macos")]
    {
        use std::ptr::NonNull;
        use window_management::SnapshotFilter;
        use window_management_macos::{Query, Selection, bundle_identifier};

        let selection = match request.selection {
            0 => Selection::All,
            1 => Selection::First,
            2 => Selection::AtPoint {
                x: request.x,
                y: request.y,
            },
            3 => Selection::Window(request.target_window_identifier),
            4 => Selection::Owner(request.target_window_identifier),
            _ => return Box::into_raw(Box::new(Json::invalid())),
        };
        let Some(levels) = (unsafe { super::borrowed_slice(levels, level_count) }) else {
            return Box::into_raw(Box::new(Json::invalid()));
        };
        let levels = levels.to_vec();
        let matching_all = SnapshotFilter::default();
        let filter = unsafe { filter.as_ref() }.map_or(&matching_all, |value| &value.0);
        let query = Query {
            selection,
            filter,
            levels: &levels,
        };
        let owner = |pid| match owner {
            None => bundle_identifier(pid),
            Some(callback) => {
                let raw = unsafe { callback(context, pid) };
                let pointer = NonNull::new(raw.cast_mut().cast())?;
                let result = unsafe {
                    objc2_core_foundation::CFRetained::<objc2_core_foundation::CFString>::from_raw(
                        pointer,
                    )
                };
                Some(result.to_string())
            }
        };
        let transform = |mut x, mut y| {
            if let Some(point) = point {
                unsafe { point(context, &mut x, &mut y) };
            }
            (x, y)
        };
        let result = match unsafe { source.cast::<objc2_core_foundation::CFArray>().as_ref() } {
            Some(array) => Some(unsafe { query.project(array, owner, transform) }),
            None => query.read_with(
                request.options,
                request.relative_window_identifier,
                owner,
                transform,
            ),
        };
        if let Some(result) = result {
            return Box::into_raw(Box::new(Json::from(serde_json::to_vec(&result))));
        }
    }
    std::ptr::null_mut()
}
