use std::{ffi::c_void, ptr};

use super::super::snapshots::WindowFilter;
use window_management::Rect;

pub struct MacOSWindowSnapshots(
    #[cfg(target_os = "macos")] Vec<window_management_macos::WindowSnapshot>,
);

#[allow(dead_code)] // Keep the full status set in the portable header.
#[repr(C)]
pub enum MacOSWindowListStatus {
    Success = 0,
    InvalidArgument = 1,
    SourceUnavailable = 2,
}

#[repr(C)]
pub struct MacOSWindowListResult {
    pub status: MacOSWindowListStatus,
    pub count: usize,
    pub snapshots: *mut MacOSWindowSnapshots,
}

impl MacOSWindowListResult {
    fn empty(status: MacOSWindowListStatus) -> Self {
        Self {
            status,
            count: 0,
            snapshots: ptr::null_mut(),
        }
    }
}

/// A length-delimited UTF-8 view. A null pointer means absent metadata.
#[repr(C)]
pub struct MacOSWindowSnapshotText {
    pub data: *const u8,
    pub length: usize,
}

#[cfg(target_os = "macos")]
impl From<Option<&str>> for MacOSWindowSnapshotText {
    fn from(value: Option<&str>) -> Self {
        match value {
            Some(text) => Self {
                data: text.as_ptr(),
                length: text.len(),
            },
            None => Self {
                data: ptr::null(),
                length: 0,
            },
        }
    }
}

#[repr(C)]
pub struct MacOSWindowSnapshotView {
    pub window_identifier: u32,
    pub owner_process_identifier: i32,
    pub owner_name: MacOSWindowSnapshotText,
    pub owner_bundle_identifier: MacOSWindowSnapshotText,
    pub title: MacOSWindowSnapshotText,
    pub frame: Rect,
}

#[repr(C)]
pub struct MacOSWindowListRequest {
    /// 0 all matches, 1 first match, 2 hit test, 3 exact window.
    pub selection: u32,
    pub options: u32,
    pub relative_window_identifier: u32,
    pub target_window_identifier: u32,
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
pub struct MacOSWindowSelection {
    /// 0 all matches, 1 first match, 2 hit test, 3 exact window.
    pub selection: u32,
    pub target_window_identifier: u32,
    pub x: f64,
    pub y: f64,
}

/// Query windows in the same front-to-back order as the native source.
/// Success with count zero means no matches. A nonnull snapshot owner must be
/// destroyed with window_management_macos_window_snapshots_destroy.
///
/// # Safety
/// The optional filter must be live and immutable. Nonempty levels must be readable
/// for level_count elements. An optional source is a CFArray of immutable Core
/// Foundation dictionaries with CFString keys and live Core Foundation values.
/// The callback and its context are borrowed only during this call. The owner
/// resolver returns a retained (+1) CFString or null. The point transform must not
/// retain its scalar pointers. Neither callback may mutate input objects.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_copy_window_list(
    request: MacOSWindowListRequest,
    filter: *const WindowFilter,
    levels: *const i32,
    level_count: usize,
    source: *const c_void,
    context: *const c_void,
    owner: Option<unsafe extern "C" fn(*const c_void, i32) -> *const c_void>,
    point: Option<unsafe extern "C" fn(*const c_void, *mut f64, *mut f64)>,
) -> MacOSWindowListResult {
    let selection = MacOSWindowSelection {
        selection: request.selection,
        target_window_identifier: request.target_window_identifier,
        x: request.x,
        y: request.y,
    };
    unsafe {
        copy_window_list(
            (
                selection,
                Some((request.options, request.relative_window_identifier)),
            ),
            filter,
            (levels, level_count),
            source,
            context,
            owner,
            point,
        )
    }
}

/// Query the default native list for this selection. An optional source supplies
/// an existing list instead. The result has the same ownership as the explicit query.
///
/// # Safety
/// The filter, levels, source, context and callbacks follow the same requirements
/// as in window_management_macos_copy_window_list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_copy_default_window_list(
    selection: MacOSWindowSelection,
    filter: *const WindowFilter,
    levels: *const i32,
    level_count: usize,
    source: *const c_void,
    context: *const c_void,
    owner: Option<unsafe extern "C" fn(*const c_void, i32) -> *const c_void>,
    point: Option<unsafe extern "C" fn(*const c_void, *mut f64, *mut f64)>,
) -> MacOSWindowListResult {
    unsafe {
        copy_window_list(
            (selection, None),
            filter,
            (levels, level_count),
            source,
            context,
            owner,
            point,
        )
    }
}

unsafe fn copy_window_list(
    (selection, options): (MacOSWindowSelection, Option<(u32, u32)>),
    filter: *const WindowFilter,
    (levels, level_count): (*const i32, usize),
    source: *const c_void,
    context: *const c_void,
    owner: Option<unsafe extern "C" fn(*const c_void, i32) -> *const c_void>,
    point: Option<unsafe extern "C" fn(*const c_void, *mut f64, *mut f64)>,
) -> MacOSWindowListResult {
    #[cfg(not(target_os = "macos"))]
    let _ = (
        selection,
        options,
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

        let selection = match selection.selection {
            0 => Selection::All,
            1 => Selection::First,
            2 => Selection::AtPoint {
                x: selection.x,
                y: selection.y,
            },
            3 => Selection::Window(selection.target_window_identifier),
            _ => return MacOSWindowListResult::empty(MacOSWindowListStatus::InvalidArgument),
        };
        let Some(levels) = (unsafe { super::super::borrowed_slice(levels, level_count) }) else {
            return MacOSWindowListResult::empty(MacOSWindowListStatus::InvalidArgument);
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
        let source = unsafe { source.cast::<objc2_core_foundation::CFArray>().as_ref() };
        let result = match (source, options) {
            (Some(array), _) => Some(unsafe { query.project(array, owner, transform) }),
            (None, Some((options, relative))) => {
                query.read_with(options, relative, owner, transform)
            }
            (None, None) => query.read_default_with(owner, transform),
        };
        if let Some(snapshots) = result {
            if snapshots.is_empty() {
                return MacOSWindowListResult::empty(MacOSWindowListStatus::Success);
            }
            return MacOSWindowListResult {
                status: MacOSWindowListStatus::Success,
                count: snapshots.len(),
                snapshots: Box::into_raw(Box::new(MacOSWindowSnapshots(snapshots))),
            };
        }
    }
    MacOSWindowListResult::empty(MacOSWindowListStatus::SourceUnavailable)
}

/// Fill one view and return 1 on success, or return 0 without changing the
/// output. Strings remain readable until the snapshot owner is destroyed.
///
/// # Safety
/// A nonnull owner must be live. A nonnull view must be writable and must not
/// overlap the owner's storage. Copy any borrowed text before destroying the
/// owner. Concurrent reads are allowed until destruction.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_window_snapshot_at(
    snapshots: *const MacOSWindowSnapshots,
    index: usize,
    view: *mut MacOSWindowSnapshotView,
) -> u32 {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (snapshots, index, view);
        0
    }
    #[cfg(target_os = "macos")]
    {
        if !super::super::sized_buffer(view.cast_const(), 1) {
            return 0;
        }
        let Some(snapshot) = unsafe { snapshots.as_ref() }.and_then(|owner| owner.0.get(index))
        else {
            return 0;
        };
        unsafe {
            view.write(MacOSWindowSnapshotView {
                window_identifier: snapshot.window_identifier,
                owner_process_identifier: snapshot.owner_process_identifier,
                owner_name: snapshot.owner_name.as_deref().into(),
                owner_bundle_identifier: snapshot.owner_bundle_identifier.as_deref().into(),
                title: snapshot.title.as_deref().into(),
                frame: snapshot.frame,
            });
        }
        1
    }
}

/// # Safety
/// The owner must be null or exclusively owned, with no outstanding reads.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_macos_window_snapshots_destroy(
    snapshots: *mut MacOSWindowSnapshots,
) {
    if !snapshots.is_null() {
        drop(unsafe { Box::from_raw(snapshots) });
    }
}
