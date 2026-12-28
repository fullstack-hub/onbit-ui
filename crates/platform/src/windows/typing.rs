//! `Application::edit` while the user types. The parent window already hears
//! `EN_CHANGE`; this reads the committed text and keeps the caret.
use super::*;

const EM_GETSEL: u32 = 0x00b0;
const EM_SETSEL: u32 = 0x00b1;
const EM_SCROLLCARET: u32 = 0x00b7;

// A plain EDIT has one reversible operation. After an undo the same message
// redoes it. Remember the direction on that editor only, never its text.
const REDO: windows_sys::core::PCWSTR = w!("Onbit.Edit.CanRedo");

pub(super) unsafe fn forget_redo(hwnd: HWND) {
    RemovePropW(hwnd, REDO);
}

pub(super) unsafe fn can_redo(hwnd: HWND) -> bool {
    !GetPropW(hwnd, REDO).is_null()
}

/// Make the control report every change and the end of a composition.
pub(super) unsafe fn watch(hwnd: HWND, multiline: bool) {
    if multiline {
        // Rich Edit sends no EN_CHANGE unless asked. A plain EDIT ignores this.
        const EM_SETEVENTMASK: u32 = WM_USER + 69;
        const ENM_CHANGE: isize = 1;
        SendMessageW(hwnd, EM_SETEVENTMASK, 0, ENM_CHANGE);
    }
    editing::SetWindowSubclass(hwnd, composition_end, 2, 0);
}

/// The last composed text can be confirmed without changing what is shown.
unsafe extern "system" fn composition_end(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        forget_redo(hwnd);
        editing::RemoveWindowSubclass(hwnd, composition_end, id);
    }
    let undo = matches!(message, WM_UNDO | EM_UNDO) && !rich(hwnd);
    let reversed = undo && can_redo(hwnd);
    let result = editing::DefSubclassProc(hwnd, message, wp, lp);
    // EN_CHANGE runs synchronously and clears the flag on every edit.
    if undo && result != 0 && !reversed && IsWindow(hwnd) != 0 {
        SetPropW(hwnd, REDO, hwnd);
    }
    if message == WM_IME_ENDCOMPOSITION {
        let command = (GetDlgCtrlID(hwnd) as u16 as usize) | ((EN_CHANGE as usize) << 16);
        SendMessageW(GetParent(hwnd), WM_COMMAND, command, hwnd as isize);
    }
    result
}

/// Rich Edit counts a line break as one character, as LF text does.
unsafe fn rich(hwnd: HWND) -> bool {
    let mut name = [0u16; 16];
    let used = GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32);
    String::from_utf16_lossy(&name[..used as usize]).eq_ignore_ascii_case("RICHEDIT50W")
}

/// The text in the units that the selection counts.
unsafe fn units(hwnd: HWND) -> Vec<u16> {
    let n = GetWindowTextLengthW(hwnd) + 1;
    let mut buf = vec![0; n as usize];
    let used = GetWindowTextW(hwnd, buf.as_mut_ptr(), n);
    buf.truncate(used as usize);
    if rich(hwnd) {
        let text = String::from_utf16_lossy(&buf);
        buf = editing::normalized(&text).encode_utf16().collect();
    }
    buf
}

unsafe fn selection(hwnd: HWND) -> (usize, usize) {
    let (mut start, mut end) = (0u32, 0u32);
    SendMessageW(
        hwnd,
        EM_GETSEL,
        std::ptr::from_mut(&mut start) as usize,
        std::ptr::from_mut(&mut end) as isize,
    );
    (start as usize, end as usize)
}

unsafe fn composition(hwnd: HWND) -> Vec<u16> {
    let context = ImmGetContext(hwnd);
    if context.is_null() {
        return Vec::new();
    }
    let bytes = ImmGetCompositionStringW(context, GCS_COMPSTR, null_mut(), 0).max(0);
    let mut value = vec![0u16; bytes as usize / 2];
    if bytes > 0 {
        ImmGetCompositionStringW(
            context,
            GCS_COMPSTR,
            value.as_mut_ptr().cast(),
            bytes as u32,
        );
    }
    ImmReleaseContext(hwnd, context);
    value
}

/// Remove the composed text that the control shows next to the caret.
fn without(mut text: Vec<u16>, composed: &[u16], (start, end): (usize, usize)) -> Vec<u16> {
    let length = composed.len();
    let found = [end.checked_sub(length), Some(start)]
        .into_iter()
        .flatten()
        .find(|&at| length > 0 && text.get(at..at + length) == Some(composed));
    if let Some(at) = found {
        text.drain(at..at + length);
    }
    text
}

/// The text of the control without what is still composing, with LF breaks
/// for a text area.
pub(super) unsafe fn committed(hwnd: HWND, multiline: bool) -> String {
    let text = without(units(hwnd), &composition(hwnd), selection(hwnd));
    let text = String::from_utf16_lossy(&text);
    if multiline {
        editing::normalized(&text)
    } else {
        text
    }
}

/// Show the application's value and keep the caret with its text. False while
/// a composition owns the control.
pub(super) unsafe fn replace(hwnd: HWND, multiline: bool, value: &str) -> bool {
    if has_composition(hwnd) {
        return false;
    }
    let old = units(hwnd);
    let (start, end) = selection(hwnd);
    if multiline {
        editing::set_multiline(hwnd, value);
    } else {
        SetWindowTextW(hwnd, wide(value).as_ptr());
    }
    let new = units(hwnd);
    let start = crate::typing::caret(&old, &new, start);
    let end = crate::typing::caret(&old, &new, end);
    SendMessageW(hwnd, EM_SETSEL, start, end as isize);
    SendMessageW(hwnd, EM_SCROLLCARET, 0, 0);
    true
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::without;
    use crate::typing::fixture::{Data, Model};

    #[test]
    fn composed_text_next_to_the_caret_is_left_out() {
        let strip = |text: &str, composed: &str, selection| {
            let units = |value: &str| value.encode_utf16().collect::<Vec<_>>();
            String::from_utf16_lossy(&without(units(text), &units(composed), selection))
        };
        assert_eq!(strip("한ㄱ", "ㄱ", (2, 2)), "한");
        assert_eq!(strip("한ㄱ끝", "ㄱ", (1, 2)), "한끝");
        assert_eq!(strip("한ㄱ끝", "ㄱ", (1, 1)), "한끝");
        assert_eq!(strip("한", "", (1, 1)), "한");
        assert_eq!(strip("abc", "ㄱ", (3, 3)), "abc");
    }

    unsafe fn pump() {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            process_message(&msg);
        }
    }

    unsafe fn child(key: &str) -> HWND {
        HOST.with(|slot| {
            let slot = slot.borrow();
            let host = slot.as_ref().unwrap();
            let child = host
                .children
                .iter()
                .find(|child| host.ui.items[child.index].action == key);
            child.unwrap().hwnd
        })
    }

    /// Replace the selection from `at`, as typing does.
    unsafe fn insert(key: &str, value: &str, at: usize) {
        const EM_SETSEL: u32 = 0x00b1;
        const EM_REPLACESEL: u32 = 0x00c2;
        let hwnd = child(key);
        SendMessageW(hwnd, EM_SETSEL, at, at as isize);
        SendMessageW(hwnd, EM_REPLACESEL, 1, wide(value).as_ptr() as isize);
        pump();
    }

    unsafe fn text(key: &str) -> String {
        super::committed(child(key), key == "notes")
    }

    #[test]
    fn chosen_fields_report_while_typing() {
        let data = std::rc::Rc::new(Data::default());
        let model = Model {
            data: data.clone(),
            ..Default::default()
        };
        with_window(model, false, |hwnd| unsafe {
            HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            pump();
            let edits = || data.edits.take();
            let pair = |key: &str, value: &str| (key.to_owned(), value.to_owned());
            let caret = |key| super::selection(child(key));

            insert("plain", "kept", 0);
            assert!(edits().is_empty());

            insert("upper", "ab", 0);
            assert_eq!(edits(), [pair("upper", "ab")]);
            assert_eq!(text("upper"), "AB");
            assert_eq!(caret("upper"), (2, 2));
            insert("upper", "x", 1);
            assert_eq!(text("upper"), "AXB");
            assert_eq!(caret("upper"), (2, 2));
            edits();
            assert_eq!(text("plain"), "kept");

            insert("code", "123", 0);
            assert_eq!(edits(), [pair("code", "123")]);
            insert("code", "45", 3);
            assert_eq!(edits().first(), Some(&pair("code", "12345")));
            assert_eq!(text("code"), "1234");

            insert("notes", "a\r\nb", 0);
            assert_eq!(edits().first(), Some(&pair("notes", "a\nb")));
            assert_eq!(text("notes"), "A\nB");
        });
    }
}
