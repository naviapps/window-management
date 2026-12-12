//! Windows desktop results with explicit unsupported status for other operating systems.
use super::snapshots::WindowFilter;
use super::values::DecodedValue;
use std::ptr::null;
use window_management::{Display, Rect};
#[cfg(windows)]
use window_management_windows::{Error, WindowSnapshot};

#[cfg(windows)]
enum DesktopRequest {
    Placement(window_management::PlacementRequest),
    Move(window_management::MoveRequest),
}

#[cfg(windows)]
impl DesktopRequest {
    fn from_value(kind: u32, value: DecodedValue) -> Option<Self> {
        match kind {
            0 => value.placement_request.read().map(Self::Placement),
            1 if value.movement_request.preserves_relative_position <= 1 => {
                value.movement_request.read().map(Self::Move)
            }
            _ => None,
        }
    }

    fn apply(request: Option<Self>, identity: Identity, fallback: u32) -> Query {
        use window_management_windows as win;
        let identity = identity.into();
        let fallback = fallback != 0;
        let result = match request {
            Some(Self::Placement(request)) => win::place(identity, request, fallback),
            Some(Self::Move(request)) => win::move_to_adjacent_display(identity, request, fallback),
            None => Err(Error::InvalidInput),
        };
        Query::result(result.map(QueryPayload::Window))
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Identity {
    pub handle: u64,
    pub process: u32,
    pub thread: u32,
}
#[cfg(windows)]
impl From<window_management_windows::WindowIdentity> for Identity {
    fn from(value: window_management_windows::WindowIdentity) -> Self {
        Self {
            handle: value.handle,
            process: value.process,
            thread: value.thread,
        }
    }
}
#[cfg(windows)]
impl From<Identity> for window_management_windows::WindowIdentity {
    fn from(value: Identity) -> Self {
        Self {
            handle: value.handle,
            process: value.process,
            thread: value.thread,
        }
    }
}
#[repr(C)]
pub struct IdentityResult {
    pub code: u32,
    pub native_error: u32,
    pub identity: Identity,
}
#[repr(C)]
pub struct WindowView {
    pub identity: Identity,
    pub frame: Rect,
    pub title: *const u8,
    pub title_length: usize,
    pub minimized: u32,
    pub maximized: u32,
}
/// Owned query result. Destroy it exactly once; copy borrowed views before destruction.
pub struct Query {
    code: u32,
    native_error: u32,
    application_filter_pending: bool,
    #[cfg(windows)]
    payload: QueryPayload,
}

#[cfg(windows)]
enum QueryPayload {
    Empty,
    Window(WindowSnapshot),
    Windows(Vec<WindowSnapshot>),
    Displays(Vec<Display>),
}

#[repr(C)]
pub struct QueryView {
    /// Status: 0 success, 1 unsupported OS, 2 invalid input, 3 unavailable,
    /// 4 target identity changed, 5 native failure.
    pub code: u32,
    /// GetLastError value for native failures.
    pub native_error: u32,
    pub count: usize,
    pub displays: *const Display,
    pub display_count: usize,
    /// Nonzero when every returned candidate still needs application-ID filtering.
    pub application_filter_pending: u32,
}
impl Query {
    fn failed(code: u32, native_error: u32) -> Self {
        Self {
            code,
            native_error,
            application_filter_pending: false,
            #[cfg(windows)]
            payload: QueryPayload::Empty,
        }
    }
    #[cfg(windows)]
    fn result(result: Result<QueryPayload, Error>) -> Self {
        match result {
            Ok(payload) => Self {
                code: 0,
                native_error: 0,
                application_filter_pending: false,
                payload,
            },
            Err(error) => {
                let (code, native_error) = error_status(error);
                Self::failed(code, native_error)
            }
        }
    }
    #[cfg(windows)]
    fn windows(&self) -> &[WindowSnapshot] {
        match &self.payload {
            QueryPayload::Window(window) => std::slice::from_ref(window),
            QueryPayload::Windows(windows) => windows,
            _ => &[],
        }
    }

    fn view(&self) -> QueryView {
        #[cfg(windows)]
        let (count, displays): (usize, &[Display]) = match &self.payload {
            QueryPayload::Displays(displays) => (0, displays),
            _ => (self.windows().len(), &[]),
        };
        #[cfg(not(windows))]
        let (count, displays): (usize, &[Display]) = (0, &[]);
        QueryView {
            code: self.code,
            native_error: self.native_error,
            count,
            displays: displays.as_ptr(),
            display_count: displays.len(),
            application_filter_pending: u32::from(self.application_filter_pending),
        }
    }

    fn into_owned(self) -> *mut Self {
        Box::into_raw(Box::new(self))
    }
}
#[cfg(windows)]
fn error_status(error: Error) -> (u32, u32) {
    match error {
        Error::InvalidInput => (2, 0),
        Error::Unavailable => (3, 0),
        Error::TargetChanged => (4, 0),
        Error::Native(code) => (5, code),
    }
}
/// Capture the foreground HWND, process and thread without reading window metadata.
/// Status: 0 success, 1 unsupported OS, 3 unavailable owner, 4 foreground changed.
/// Identity is zeroed on failure. The returned value needs no destruction.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_windows_foreground_identity() -> IdentityResult {
    #[cfg(windows)]
    let result = match window_management_windows::foreground_window_identity() {
        Ok(identity) => IdentityResult {
            code: 0,
            native_error: 0,
            identity: identity.into(),
        },
        Err(error) => {
            let (code, native_error) = error_status(error);
            IdentityResult {
                code,
                native_error,
                identity: Identity::default(),
            }
        }
    };
    #[cfg(not(windows))]
    let result = IdentityResult {
        code: 1,
        native_error: 0,
        identity: Identity::default(),
    };
    result
}
/// Return an owned single-window query. Kinds: 1 foreground, 2 known identity,
/// 3 root window at a physical point. Point queries sample the containing pixel.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_windows_query(
    kind: u32,
    identity: Identity,
    x: f64,
    y: f64,
) -> *mut Query {
    #[cfg(windows)]
    let result = {
        use window_management_windows as win;
        Query::result(match kind {
            1 => win::foreground_window().map(QueryPayload::Window),
            2 => win::window(identity.into()).map(QueryPayload::Window),
            3 => win::window_at(x, y).map(QueryPayload::Window),
            _ => Err(win::Error::InvalidInput),
        })
    };
    #[cfg(not(windows))]
    let result = {
        let _ = (kind, identity, x, y);
        Query::failed(1, 0)
    };
    result.into_owned()
}
/// Search in native z order. Kinds: 0 visible windows, 1 visible non-minimized
/// windows containing a physical point, 2 the first match at a physical point.
/// Invalid points return no matches. Null filters accept all identities.
/// Nonzero defer_application is allowed for kinds 0 and 1. It leaves any
/// application conditions for the caller to resolve after native traversal.
///
/// # Safety
/// The filter must be null or immutable and live during the call. The returned
/// query does not retain the filter and must be destroyed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_windows_search(
    kind: u32,
    x: f64,
    y: f64,
    filter: *const WindowFilter,
    defer_application: u32,
) -> *mut Query {
    #[cfg(windows)]
    let result = {
        use window_management_windows as win;
        let filter = unsafe { filter.as_ref() }.map(|filter| &filter.0);
        let application_pending = defer_application != 0
            && filter.is_some_and(|filter| filter.has_application_conditions());
        let mut query = Query::result(match kind {
            0 | 1 => {
                win::windows_matching((kind == 1).then_some((x, y)), filter, application_pending)
                    .map(QueryPayload::Windows)
            }
            2 if defer_application == 0 => win::hit_test(x, y, filter)
                .map(|hit| hit.map_or(QueryPayload::Empty, QueryPayload::Window)),
            _ => Err(Error::InvalidInput),
        });
        query.application_filter_pending = query.code == 0 && application_pending;
        query
    };
    #[cfg(not(windows))]
    let result = {
        let _ = (kind, x, y, filter, defer_application);
        Query::failed(1, 0)
    };
    result.into_owned()
}
#[unsafe(no_mangle)]
pub extern "C" fn window_management_windows_displays() -> *mut Query {
    #[cfg(windows)]
    let result = Query::result(window_management_windows::displays().map(QueryPayload::Displays));
    #[cfg(not(windows))]
    let result = Query::failed(1, 0);
    result.into_owned()
}
/// Execute a command and return an owned result. Operations: 0 set frame, 1 restore,
/// 2 minimize, 3 maximize, 4 post close request.
/// Native identity is rechecked, but handle reuse is not atomically prevented.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_windows_command(
    identity: Identity,
    operation: u32,
    frame: Rect,
) -> *mut Query {
    #[cfg(windows)]
    let result = {
        use window_management_windows as win;
        let value = identity.into();
        Query::result(match operation {
            0 => win::set_frame(value, frame).map(QueryPayload::Window),
            1..=3 => {
                let state = match operation {
                    1 => win::WindowState::Normal,
                    2 => win::WindowState::Minimized,
                    _ => win::WindowState::Maximized,
                };
                win::set_state(value, state).map(QueryPayload::Window)
            }
            4 => win::request_close(value).map(|()| QueryPayload::Empty),
            _ => Err(win::Error::InvalidInput),
        })
    };
    #[cfg(not(windows))]
    let result = {
        let _ = (identity, operation, frame);
        Query::failed(1, 0)
    };
    result.into_owned()
}
/// Apply a typed request and return an owned result. Kind 0 uses placement_request;
/// kind 1 uses movement_request. Nonzero fallback allows the first ordered display.
/// Native identity is rechecked before setting a frame.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_windows_request_value(
    identity: Identity,
    kind: u32,
    value: DecodedValue,
    fallback: u32,
) -> *mut Query {
    #[cfg(windows)]
    let result = DesktopRequest::apply(DesktopRequest::from_value(kind, value), identity, fallback);
    #[cfg(not(windows))]
    let result = {
        let _ = (identity, kind, value, fallback);
        Query::failed(1, 0)
    };
    result.into_owned()
}
/// # Safety
/// Query must be null or immutable/live. All returned views borrow it until destruction.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_windows_query_view(query: *const Query) -> QueryView {
    unsafe { query.as_ref() }.map_or(
        QueryView {
            code: 2,
            native_error: 0,
            count: 0,
            displays: null(),
            display_count: 0,
            application_filter_pending: 0,
        },
        Query::view,
    )
}
/// # Safety
/// Query must be null or immutable/live. Returned UTF-8 title borrows its query.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_windows_query_window(
    query: *const Query,
    index: usize,
) -> WindowView {
    #[cfg(windows)]
    let window = unsafe { query.as_ref() }
        .and_then(|q| q.windows().get(index))
        .map(|w| WindowView {
            identity: w.identity.into(),
            frame: w.frame,
            title: w.title.as_ptr(),
            title_length: w.title.len(),
            minimized: u32::from(w.minimized),
            maximized: u32::from(w.maximized),
        });
    #[cfg(not(windows))]
    let window = {
        let _ = (query, index);
        None
    };
    window.unwrap_or(WindowView {
        identity: Identity::default(),
        frame: Rect::default(),
        title: null(),
        title_length: 0,
        minimized: 0,
        maximized: 0,
    })
}
/// # Safety
/// Query must be null or exclusively owned and destroyed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_windows_query_destroy(query: *mut Query) {
    if !query.is_null() {
        drop(unsafe { Box::from_raw(query) })
    }
}
