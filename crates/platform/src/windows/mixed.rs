//! Check boxes that are partly on, with the three state style of the native
//! button, which also reports the mixed state to assistive technology.
use super::*;

/// Also after reuse, since a button keeps the state of an earlier render. The
/// third state exists only while it shows, or a click would cycle into it.
pub(super) unsafe fn sync(hwnd: HWND, mixed: bool, on: bool) {
    let style = GetWindowLongW(hwnd, GWL_STYLE);
    let wanted = if mixed {
        BS_AUTO3STATE
    } else {
        BS_AUTOCHECKBOX
    };
    let mut changed = false;
    if style & BS_TYPEMASK != wanted {
        let buttons = (style & 0xffff) & !BS_TYPEMASK | wanted;
        SendMessageW(hwnd, BM_SETSTYLE, buttons as usize, 1);
        changed = true;
    }
    let state = if mixed {
        BST_INDETERMINATE as usize
    } else {
        usize::from(on)
    };
    if SendMessageW(hwnd, BM_GETCHECK, 0, 0) != state as isize {
        SendMessageW(hwnd, BM_SETCHECK, state, 0);
        changed = true;
    }
    if changed {
        InvalidateRect(hwnd, null(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mixed_box_uses_the_third_state_and_leaves_it() {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("All").as_ptr(),
                BS_AUTOCHECKBOX as u32,
                0,
                0,
                80,
                30,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            let state = || SendMessageW(hwnd, BM_GETCHECK, 0, 0);
            sync(hwnd, true, true);
            assert_eq!(state(), BST_INDETERMINATE as isize);
            assert_eq!(GetWindowLongW(hwnd, GWL_STYLE) & BS_TYPEMASK, BS_AUTO3STATE);
            sync(hwnd, false, true);
            assert_eq!(state(), 1);
            assert_eq!(
                GetWindowLongW(hwnd, GWL_STYLE) & BS_TYPEMASK,
                BS_AUTOCHECKBOX
            );
            DestroyWindow(hwnd);
        }
    }
}
