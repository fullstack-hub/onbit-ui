//! The requested shape answers `WM_SETCURSOR` for the window and its controls.
use super::*;
use std::cell::Cell;

const APPLIED: Field<Cell<bool>> = Field::new(|state| &state.cursor);

/// Answers `WM_SETCURSOR`. None leaves the shape to the window under the pointer.
pub(super) unsafe fn set(hwnd: HWND, lp: LPARAM) -> Option<LRESULT> {
    if (lp & 0xffff) as u32 != HTCLIENT {
        return None;
    }
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 || ScreenToClient(hwnd, &mut point) == 0 {
        return None;
    }
    let cursor = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let logical = |value: i32| (f64::from(value) / host.scale).floor() as i32;
        host.ui.cursor_at(logical(point.x), logical(point.y))
    })?;
    let shape = match cursor {
        Cursor::Default => IDC_ARROW,
        Cursor::Pointer => IDC_HAND,
        Cursor::Text => IDC_IBEAM,
        Cursor::ResizeHorizontal => IDC_SIZEWE,
        Cursor::ResizeVertical => IDC_SIZENS,
        Cursor::ResizeNwse => IDC_SIZENWSE,
        Cursor::ResizeNesw => IDC_SIZENESW,
        Cursor::Crosshair => IDC_CROSS,
        // Windows has no system hand shapes for dragging.
        Cursor::Grab => IDC_HAND,
        Cursor::Grabbing => IDC_SIZEALL,
        Cursor::NotAllowed => IDC_NO,
        Cursor::Hidden => null(),
    };
    SetCursor(if shape.is_null() {
        null_mut()
    } else {
        LoadCursorW(null_mut(), shape)
    });
    Some(1)
}

/// Windows asks again only when the pointer moves, so ask after a render.
pub(super) unsafe fn refresh(hwnd: HWND, declared: bool) {
    // One more round after the last region disappears restores the shape.
    if !APPLIED.with(|applied| applied.replace(declared)) && !declared {
        return;
    }
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 {
        return;
    }
    let under = WindowFromPoint(point);
    if under.is_null() || (under != hwnd && IsChild(hwnd, under) == 0) {
        return;
    }
    let mut client = RECT::default();
    if ScreenToClient(hwnd, &mut point) == 0
        || GetClientRect(hwnd, &mut client) == 0
        || PtInRect(&client, point) == 0
    {
        return;
    }
    let lp = (HTCLIENT | (WM_MOUSEMOVE << 16)) as LPARAM;
    PostMessageW(under, WM_SETCURSOR, under as WPARAM, lp);
}
