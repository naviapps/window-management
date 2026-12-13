use super::{
    RectResult,
    snapshots::WindowFilter,
    values::{Json, PlacementRequestValue},
};
use std::ffi::c_void;

#[cfg(target_os = "macos")]
unsafe fn borrowed_window<'a>(
    window: *const c_void,
) -> Option<&'a window_management_macos::AXUIElement> {
    unsafe { window.cast::<objc2_core_foundation::CFType>().as_ref() }
        .and_then(objc2_core_foundation::CFType::downcast_ref)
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
        use window_management_macos::{
            AccessibilityError, DisplayFallback, MainThreadMarker, WindowPlacementError,
            place_window,
        };

        let (Some(main), Some(request)) = (MainThreadMarker::new(), request.read()) else {
            return MacOSPlacementStatus::InvalidArgument;
        };
        let Some(window) = (unsafe { borrowed_window(window) }) else {
            return MacOSPlacementStatus::InvalidArgument;
        };
        let fallback = if fallback == 0 {
            DisplayFallback::None
        } else {
            DisplayFallback::FirstDisplay
        };
        match place_window(main, window, request, fallback) {
            Ok(()) => MacOSPlacementStatus::Success,
            Err(WindowPlacementError::ReadFrame(AccessibilityError::AccessibilityNotTrusted)) => {
                MacOSPlacementStatus::AccessibilityPermissionDenied
            }
            Err(WindowPlacementError::ReadFrame(_)) => MacOSPlacementStatus::WindowUnavailable,
            Err(WindowPlacementError::DisplayNotFound(_)) => MacOSPlacementStatus::DisplayNotFound,
            Err(WindowPlacementError::SetFrame(_)) => MacOSPlacementStatus::FrameNotWritable,
        }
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
