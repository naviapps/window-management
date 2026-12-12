//! Language projections. Normalization and request shapes remain in the shared core.
use window_management::{
    CycleDirection, Display, DisplayArea, DisplayTarget, MoveRequest, Placement, PlacementRequest,
    Rect,
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PlacementValue {
    pub kind: u32,
    pub columns: i64,
    pub rows: i64,
    pub column: i64,
    pub row: i64,
    pub column_span: i64,
    pub row_span: i64,
    pub width_ratio: f64,
    pub height_ratio: f64,
}
impl PlacementValue {
    pub(super) fn read(self) -> Option<Placement> {
        Some(match self.kind {
            0 => Placement::Fill {},
            1 => Placement::Grid {
                columns: self.columns,
                rows: self.rows,
                column: self.column,
                row: self.row,
                column_span: self.column_span,
                row_span: self.row_span,
            },
            2 => Placement::Centered {
                width_ratio: self.width_ratio,
                height_ratio: self.height_ratio,
            },
            _ => return None,
        })
    }
    fn from(value: Placement) -> Self {
        match value {
            Placement::Fill {} => Self::default(),
            Placement::Grid {
                columns,
                rows,
                column,
                row,
                column_span,
                row_span,
            } => Self {
                kind: 1,
                columns,
                rows,
                column,
                row,
                column_span,
                row_span,
                ..Self::default()
            },
            Placement::Centered {
                width_ratio,
                height_ratio,
            } => Self {
                kind: 2,
                width_ratio,
                height_ratio,
                ..Self::default()
            },
        }
    }
}
#[repr(C)]
pub struct PlacementResult {
    pub code: u32,
    pub value: PlacementValue,
}
/// Normalize a typed placement using the same kind codes as geometry.
/// Result codes: 0 success, 1 invalid kind.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_placement_normalize(value: PlacementValue) -> PlacementResult {
    match value.read() {
        Some(v) => PlacementResult {
            code: 0,
            value: PlacementValue::from(v.normalized()),
        },
        None => PlacementResult {
            code: 1,
            value: PlacementValue::default(),
        },
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SelectionValue {
    pub kind: u32,
    pub x: f64,
    pub y: f64,
    pub identifier: u64,
    pub index: i64,
}
impl SelectionValue {
    pub(super) fn read(self) -> Option<DisplayTarget> {
        Some(match self.kind {
            0 => DisplayTarget::Main {},
            1 => DisplayTarget::ContainingWindow {},
            2 => DisplayTarget::Point {
                x: self.x,
                y: self.y,
            },
            3 => DisplayTarget::DisplayIdentifier {
                display_identifier: self.identifier,
            },
            4 => DisplayTarget::OrderedIndex {
                ordered_index: self.index,
            },
            _ => return None,
        })
    }
    fn from(value: DisplayTarget) -> Self {
        match value {
            DisplayTarget::Main {} => Self::default(),
            DisplayTarget::ContainingWindow {} => Self {
                kind: 1,
                ..Self::default()
            },
            DisplayTarget::Point { x, y } => Self {
                kind: 2,
                x,
                y,
                ..Self::default()
            },
            DisplayTarget::DisplayIdentifier { display_identifier } => Self {
                kind: 3,
                identifier: display_identifier,
                ..Self::default()
            },
            DisplayTarget::OrderedIndex { ordered_index } => Self {
                kind: 4,
                index: ordered_index,
                ..Self::default()
            },
        }
    }
}
#[repr(C)]
pub struct SelectionResult {
    pub code: u32,
    pub value: SelectionValue,
}
/// Normalize a typed display target using the same kind codes as display selection.
/// Result codes: 0 success, 1 invalid kind.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_display_target_normalize(
    value: SelectionValue,
) -> SelectionResult {
    match value.read() {
        Some(v) => SelectionResult {
            code: 0,
            value: SelectionValue::from(v.normalized()),
        },
        None => SelectionResult {
            code: 1,
            value: SelectionValue::default(),
        },
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn window_management_inset_normalize(value: f64) -> f64 {
    window_management::normalized_inset(value)
}

#[repr(C)]
#[derive(Default)]
pub struct PlacementRequestValue {
    pub placement: PlacementValue,
    pub display: SelectionValue,
    /// Display area: 0 visible, 1 full.
    pub area: u32,
    pub inset: f64,
}
impl PlacementRequestValue {
    pub(super) fn read(self) -> Option<PlacementRequest> {
        Some(PlacementRequest {
            placement: self.placement.read()?,
            display: self.display.read()?,
            area: match self.area {
                0 => DisplayArea::Visible,
                1 => DisplayArea::Full,
                _ => return None,
            },
            inset: self.inset,
        })
    }

    fn from(value: PlacementRequest) -> Self {
        Self {
            placement: PlacementValue::from(value.placement),
            display: SelectionValue::from(value.display),
            area: u32::from(value.area == DisplayArea::Full),
            inset: value.inset,
        }
    }
}
#[repr(C)]
#[derive(Default)]
pub struct MoveRequestValue {
    /// Display direction: 0 next, 1 previous.
    pub direction: u32,
    pub preserves_relative_position: u32,
}
impl MoveRequestValue {
    pub(super) fn read(self) -> Option<MoveRequest> {
        Some(MoveRequest {
            direction: match self.direction {
                0 => CycleDirection::Next,
                1 => CycleDirection::Previous,
                _ => return None,
            },
            preserves_relative_position: self.preserves_relative_position != 0,
        })
    }

    fn from(value: MoveRequest) -> Self {
        Self {
            direction: u32::from(value.direction == CycleDirection::Previous),
            preserves_relative_position: u32::from(value.preserves_relative_position),
        }
    }
}
/// Resolve placement. Result codes: 0 resolved, 1 invalid request or buffer,
/// 2 display not found.
///
/// # Safety
/// Nonempty displays must be readable and aligned for count values. Displays are
/// borrowed during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_placement_resolve(
    request: PlacementRequestValue,
    window: Rect,
    displays: *const Display,
    count: usize,
    fallback: u32,
) -> super::RectResult {
    let Some((r, s)) = request
        .read()
        .zip(unsafe { super::borrowed_slice(displays, count) })
    else {
        return super::RectResult {
            code: 1,
            frame: Rect::default(),
        };
    };
    window_management::placement_frame(r, window, s, fallback != 0).map_or(
        super::RectResult {
            code: 2,
            frame: Rect::default(),
        },
        |frame| super::RectResult { code: 0, frame },
    )
}
/// Resolve movement. Result codes: 0 resolved, 1 invalid request or buffer,
/// 2 display not found.
///
/// # Safety
/// Nonempty displays must be readable and aligned for count values. Displays are
/// borrowed during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_movement_resolve(
    request: MoveRequestValue,
    window: Rect,
    displays: *const Display,
    count: usize,
    fallback: u32,
) -> super::RectResult {
    let plan =
        unsafe { window_management_movement_plan(request, window, displays, count, fallback) };
    super::RectResult {
        code: plan.code,
        frame: plan.frame,
    }
}

#[repr(C)]
pub struct MovementPlanResult {
    pub code: u32,
    pub requires_frame_write: u32,
    pub frame: Rect,
}

/// Resolve movement with the same result codes as window_management_movement_resolve.
/// On success, requires_frame_write compares against the normalized input window.
///
/// # Safety
/// Nonempty displays must be readable and aligned for count values. Displays are
/// borrowed during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_movement_plan(
    request: MoveRequestValue,
    window: Rect,
    displays: *const Display,
    count: usize,
    fallback: u32,
) -> MovementPlanResult {
    let Some((r, s)) = request
        .read()
        .zip(unsafe { super::borrowed_slice(displays, count) })
    else {
        return MovementPlanResult {
            code: 1,
            requires_frame_write: 0,
            frame: Rect::default(),
        };
    };
    window_management::movement_plan(r, window, s, fallback != 0).map_or_else(
        || MovementPlanResult {
            code: 2,
            requires_frame_write: 0,
            frame: Rect::default(),
        },
        |plan| MovementPlanResult {
            code: 0,
            requires_frame_write: u32::from(plan.frame_to_write(window.normalized()).is_some()),
            frame: plan.frame,
        },
    )
}

/// Immutable owned JSON or UTF-8 diagnostic text. Views borrow this owner.
pub struct Json {
    code: u32,
    bytes: Vec<u8>,
}
#[repr(C)]
pub struct JsonView {
    /// Result codes: 0 canonical JSON, 1 UTF-8 diagnostic text.
    pub code: u32,
    pub data: *const u8,
    pub length: usize,
}
impl Json {
    pub(super) fn from(result: Result<Vec<u8>, serde_json::Error>) -> Self {
        match result {
            Ok(bytes) => Self { code: 0, bytes },
            Err(error) => Self::error(error),
        }
    }
    fn error(error: serde_json::Error) -> Self {
        Self {
            code: 1,
            bytes: error.to_string().into_bytes(),
        }
    }
    pub(super) fn invalid() -> Self {
        Self {
            code: 1,
            bytes: b"Invalid window JSON input or kind.".to_vec(),
        }
    }
    fn owned(value: Option<Result<Vec<u8>, serde_json::Error>>) -> *mut Self {
        let result = value.map_or_else(Self::invalid, Self::from);
        Box::into_raw(Box::new(result))
    }
}

/// Serialize a native placement using the same normalized schema and owned result
/// contract as window_management_value_json.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_placement_json(value: PlacementValue) -> *mut Json {
    Json::owned(value.read().map(|v| serde_json::to_vec(&v.normalized())))
}
/// Serialize a native display target using the same owned result contract.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_display_target_json(value: SelectionValue) -> *mut Json {
    Json::owned(value.read().map(|v| serde_json::to_vec(&v.normalized())))
}
/// Serialize a native placement request using the same owned result contract.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_placement_request_json(
    value: PlacementRequestValue,
) -> *mut Json {
    Json::owned(value.read().map(|v| serde_json::to_vec(&v.normalized())))
}
/// Serialize a native movement request using the same owned result contract.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_move_request_json(value: MoveRequestValue) -> *mut Json {
    Json::owned(value.read().map(|v| serde_json::to_vec(&v)))
}
/// Canonicalize JSON and return an owned result. Kinds: 0 placement, 1 display target,
/// 2 placement request, 3 move request. Result views borrow their owner until destruction.
///
/// # Safety
/// Input must be readable for length bytes and is borrowed during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_value_json(
    kind: u32,
    data: *const u8,
    length: usize,
) -> *mut Json {
    unsafe { window_management_value_decode(kind, data, length, std::ptr::null_mut()) }
}

/// Typed fields of a decoded window value. Unused fields are zeroed.
#[repr(C)]
#[derive(Default)]
pub struct DecodedValue {
    /// Kinds 0 and 1 use only `placement` and `display`, respectively. Kind 2 uses the entire request.
    pub placement_request: PlacementRequestValue,
    /// Movement request for kind 3.
    pub movement_request: MoveRequestValue,
}

#[derive(Clone, Copy)]
enum CanonicalWindowValue {
    Placement(Placement),
    Display(DisplayTarget),
    PlacementRequest(PlacementRequest),
    MoveRequest(MoveRequest),
}

impl CanonicalWindowValue {
    fn decode(kind: u32, bytes: &[u8]) -> Result<Self, Json> {
        match kind {
            0 => serde_json::from_slice::<Placement>(bytes)
                .map(|value| Self::Placement(value.normalized())),
            1 => serde_json::from_slice::<DisplayTarget>(bytes)
                .map(|value| Self::Display(value.normalized())),
            2 => serde_json::from_slice::<PlacementRequest>(bytes)
                .map(|value| Self::PlacementRequest(value.normalized())),
            3 => serde_json::from_slice(bytes).map(Self::MoveRequest),
            _ => return Err(Json::invalid()),
        }
        .map_err(Json::error)
    }

    fn project(self) -> DecodedValue {
        let mut projection = DecodedValue::default();
        match self {
            Self::Placement(value) => {
                projection.placement_request.placement = PlacementValue::from(value)
            }
            Self::Display(value) => {
                projection.placement_request.display = SelectionValue::from(value)
            }
            Self::PlacementRequest(value) => {
                projection.placement_request = PlacementRequestValue::from(value)
            }
            Self::MoveRequest(value) => projection.movement_request = MoveRequestValue::from(value),
        }
        projection
    }

    fn json(self) -> Json {
        Json::from(match self {
            Self::Placement(value) => serde_json::to_vec(&value),
            Self::Display(value) => serde_json::to_vec(&value),
            Self::PlacementRequest(value) => serde_json::to_vec(&value),
            Self::MoveRequest(value) => serde_json::to_vec(&value),
        })
    }
}

/// Decode with the same kinds, normalization and owned JSON result as window_management_value_json.
/// On success, a nonnull projection receives the normalized typed fields. On failure it is untouched.
///
/// # Safety
/// Input must be readable for length bytes. A nonnull projection must be aligned and writable
/// for one value and must not overlap the input. Neither buffer is retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_value_decode(
    kind: u32,
    data: *const u8,
    length: usize,
    projection: *mut DecodedValue,
) -> *mut Json {
    if !projection.is_aligned() {
        return Json::owned(None);
    }
    let Some(bytes) = (unsafe { super::json_input(data, length) }) else {
        return Json::owned(None);
    };
    let value = match CanonicalWindowValue::decode(kind, bytes) {
        Ok(value) => value,
        Err(error) => return Box::into_raw(Box::new(error)),
    };
    let json = value.json();
    if json.code == 0 && !projection.is_null() {
        unsafe { projection.write(value.project()) };
    }
    Box::into_raw(Box::new(json))
}

/// Decode with the same kinds and normalization as window_management_value_decode.
/// A null return means the projection was written. A nonnull return owns diagnostic
/// text and leaves the projection unchanged. Destroy diagnostics with window_management_json_destroy.
///
/// # Safety
/// Input must be readable for length bytes. The projection must be nonnull, aligned
/// and writable for one value and must not overlap the input. Neither buffer is retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_value_project(
    kind: u32,
    data: *const u8,
    length: usize,
    projection: *mut DecodedValue,
) -> *mut Json {
    if !super::sized_buffer(projection, 1) {
        return Json::owned(None);
    }
    let Some(bytes) = (unsafe { super::json_input(data, length) }) else {
        return Json::owned(None);
    };
    match CanonicalWindowValue::decode(kind, bytes) {
        Ok(value) => {
            unsafe { projection.write(value.project()) };
            std::ptr::null_mut()
        }
        Err(error) => Box::into_raw(Box::new(error)),
    }
}
/// # Safety
/// Owner must be null or live. Copy bytes before destroying the owner.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_json_view(owner: *const Json) -> JsonView {
    unsafe { owner.as_ref() }.map_or(
        JsonView {
            code: 1,
            data: std::ptr::null(),
            length: 0,
        },
        |v| JsonView {
            code: v.code,
            data: v.bytes.as_ptr(),
            length: v.bytes.len(),
        },
    )
}
/// # Safety
/// Owner must be null or exclusively owned, with all borrowed views finished.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn window_management_json_destroy(owner: *mut Json) {
    if !owner.is_null() {
        drop(unsafe { Box::from_raw(owner) });
    }
}
