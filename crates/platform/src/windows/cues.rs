//! Focus rings show while the keyboard moves the focus, not after a press of a
//! pointer. Windows keeps that in the interface state of a window, which the
//! keys that move the focus clear again. Text inputs do not follow it.
use super::*;

pub(super) unsafe fn pressed(window: HWND) {
    if SendMessageW(window, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize != 0 {
        return;
    }
    SendMessageW(
        window,
        WM_CHANGEUISTATE,
        UIS_SET as usize | ((UISF_HIDEFOCUS as usize) << 16),
        0,
    );
    // The control that lies under the focus keeps its ring until it paints.
    let focus = GetFocus();
    if !focus.is_null() {
        InvalidateRect(focus, null(), 0);
    }
}
