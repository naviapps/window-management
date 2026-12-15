//! C ABI; input slices borrow caller storage only for the duration of a call.
use window_management::Rect;

pub const WINDOW_MANAGEMENT_ABI_VERSION: u32 = 17u32;

fn sized_buffer<T>(pointer: *const T, count: usize) -> bool {
    !pointer.is_null()
        && pointer.is_aligned()
        && count <= isize::MAX as usize / std::mem::size_of::<T>()
        && pointer
            .addr()
            .checked_add(count * std::mem::size_of::<T>())
            .is_some()
}
/// The caller keeps any nonempty buffer readable and aligned during the borrow.
unsafe fn borrowed_slice<'a, T>(pointer: *const T, count: usize) -> Option<&'a [T]> {
    if count == 0 {
        Some(&[])
    } else if sized_buffer(pointer, count) {
        Some(unsafe { std::slice::from_raw_parts(pointer, count) })
    } else {
        None
    }
}

unsafe fn json_input<'a>(pointer: *const u8, length: usize) -> Option<&'a [u8]> {
    if length == 0 {
        return None;
    }
    unsafe { borrowed_slice(pointer, length) }
}
#[repr(C)]
pub struct RectResult {
    pub code: u32,
    pub frame: Rect,
}
#[unsafe(no_mangle)]
pub extern "C" fn window_management_abi_version() -> u32 {
    WINDOW_MANAGEMENT_ABI_VERSION
}
#[unsafe(no_mangle)]
pub extern "C" fn window_management_rect_normalize(rect: Rect) -> Rect {
    rect.normalized()
}
/// Normalize bounds and reject non-finite points. Minimum edges are included,
/// and maximum edges are excluded.
#[unsafe(no_mangle)]
pub extern "C" fn window_management_rect_contains(rect: Rect, x: f64, y: f64) -> u32 {
    u32::from(rect.contains(x, y))
}

mod macos;
mod snapshots;
mod values;

#[cfg(test)]
mod tests {
    use super::*;
    use window_management::Display;

    #[test]
    fn placement_rejects_invalid_requests_and_display_buffers() {
        let invalid = values::PlacementRequestValue {
            placement: values::PlacementValue {
                kind: 99,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            unsafe {
                values::window_management_placement_resolve(
                    invalid,
                    Rect::default(),
                    std::ptr::null(),
                    0,
                    0,
                )
            }
            .code,
            1
        );

        let display = Display {
            frame: Rect::default(),
            visible_frame: Rect::default(),
            identifier: 0,
            has_identifier: 0,
            is_main: 1,
        };
        let pointer = std::ptr::from_ref(&display);
        let misaligned = pointer.cast::<u8>().wrapping_add(1).cast();
        for (displays, count) in [
            (pointer, usize::MAX),
            (misaligned, 1),
            (std::ptr::null(), 1),
        ] {
            assert_eq!(
                unsafe {
                    values::window_management_placement_resolve(
                        values::PlacementRequestValue::default(),
                        Rect::default(),
                        displays,
                        count,
                        0,
                    )
                }
                .code,
                1
            );
        }
    }
}
