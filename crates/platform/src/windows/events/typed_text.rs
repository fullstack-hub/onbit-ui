//! Characters that an application receives for its own window.
//!
//! Win32 dialog navigation takes a character sent to the window itself for a
//! mnemonic, so it would never reach the window.
use super::*;

/// Whether `msg` is a character for an application that reads window input.
/// Such a message skips dialog navigation. As with keys in `input`, the window
/// itself has to be its target, not a control or a scroll area.
pub(in super::super) fn types_into_window(hwnd: HWND, msg: &MSG) -> bool {
    msg.message == WM_CHAR && msg.hwnd == hwnd && INPUT.with(|s| s.borrow().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    type Seen = Rc<RefCell<Vec<String>>>;
    struct Model {
        seen: Seen,
        controls: bool,
    }
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            if let WindowEvent::ImeCommit(text) = event {
                self.seen.borrow_mut().push(text);
            }
            false
        }
        fn title(&self) -> &str {
            "Typed text"
        }
        fn size(&self) -> (i32, i32) {
            (480, 320)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            if self.controls {
                let add = Action::none().id("add");
                ui.button([16, 16, 80, 32], "Add", add, Button::Normal);
                ui.field([16, 64, 200, 32], "Name", "name", false);
            }
            ui
        }
    }

    unsafe fn pump() {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            super::super::super::process_message(&msg);
        }
    }

    unsafe fn press(target: HWND, key: u16) {
        PostMessageW(target, WM_KEYDOWN, usize::from(key), 1);
        PostMessageW(target, WM_KEYUP, usize::from(key), 0xc000_0001_u32 as isize);
        pump();
    }

    fn typed(controls: bool) {
        let seen = Seen::default();
        let model = Model {
            seen: seen.clone(),
            controls,
        };
        super::super::super::with_window(model, false, |hwnd| unsafe {
            pump();
            for key in *b"AM1 " {
                press(hwnd, key.into());
            }
            // Unicode input arrives as `VK_PACKET`, which translation turns into
            // one character for each UTF-16 unit. A posted packet key carries no
            // character, so post what translation gives.
            for unit in "xy한😀".encode_utf16() {
                PostMessageW(hwnd, WM_CHAR, usize::from(unit), 1);
            }
            pump();
            // Control characters stay keys.
            for key in [VK_RETURN, VK_TAB, VK_ESCAPE] {
                press(hwnd, key);
            }
            assert_eq!(*seen.borrow(), ["a", "m", "1", " ", "x", "y", "한", "😀"]);
        });
    }

    #[test]
    fn typed_characters_arrive_once_without_controls() {
        typed(false);
    }

    #[test]
    fn typed_characters_arrive_once_beside_controls() {
        typed(true);
    }

    #[test]
    fn a_text_field_keeps_its_characters() {
        let seen = Seen::default();
        let model = Model {
            seen: seen.clone(),
            controls: true,
        };
        super::super::super::with_window(model, false, |hwnd| unsafe {
            pump();
            let field = FindWindowExW(hwnd, null_mut(), WC_EDITW, null());
            assert!(!field.is_null());
            press(field, b'A'.into());
            assert_eq!(GetWindowTextLengthW(field), 1);
            assert!(seen.borrow().is_empty());
        });
    }
}
