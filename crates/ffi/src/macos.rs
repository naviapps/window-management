use super::{snapshots::WindowFilter, values::Json};
use std::ffi::c_void;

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
