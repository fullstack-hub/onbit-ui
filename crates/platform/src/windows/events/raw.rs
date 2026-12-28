//! `Ui::raw_keyboard`: the window and its buttons leave the input method, so
//! the keys keep their own virtual key codes. Edit controls keep theirs.
use super::*;
use windows_sys::Win32::UI::Input::Ime::{
    CPS_CANCEL, IACE_DEFAULT, ImmAssociateContextEx, ImmNotifyIME, NI_COMPOSITIONSTR,
};

pub(super) const APPLY: u32 = WM_APP + 48;

/// Run [`sync`] after the render that changed the view.
pub(in super::super) unsafe fn schedule(hwnd: HWND) {
    PostMessageW(hwnd, APPLY, 0, 0);
}

unsafe fn associate(hwnd: HWND, raw: bool) {
    ImmAssociateContextEx(hwnd, null_mut(), if raw { 0 } else { IACE_DEFAULT });
}

/// A focused button would otherwise compose what is typed on it. Children come
/// and go with each render.
pub(in super::super) unsafe fn associate_controls(ui: &Ui, children: &[Child]) {
    if !ui.raw_keyboard && !crate::raw_keyboard::applied() {
        return;
    }
    for child in children {
        let editor = child.field_value.is_some()
            || matches!(ui.items[child.index].kind, Kind::Field(_) | Kind::TextArea);
        if !editor {
            associate(child.hwnd, ui.raw_keyboard);
        }
    }
}

pub(super) unsafe fn sync(hwnd: HWND) {
    let Some(wanted) = HOST.with(|slot| Some(slot.try_borrow().ok()?.as_ref()?.ui.raw_keyboard))
    else {
        return;
    };
    if wanted == crate::raw_keyboard::applied() {
        return;
    }
    if !wanted {
        crate::raw_keyboard::change(false);
        associate(hwnd, false);
        text_input::sync(hwnd);
        return;
    }
    text_input::release(hwnd);
    // Elsewhere, the composition in the shared context belongs to a field.
    let composed = GetFocus() == hwnd && has_composition(hwnd);
    // Recorded first, so what the input method sends below is dropped.
    crate::raw_keyboard::change(true);
    if composed {
        let context = ImmGetContext(hwnd);
        if !context.is_null() {
            ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_CANCEL, 0);
            ImmReleaseContext(hwnd, context);
        }
    }
    associate(hwnd, true);
    INPUT.with(|s| {
        if let Some(input) = s.borrow_mut().as_mut() {
            input.high_surrogate = None;
        }
    });
    if composed {
        emit(hwnd, WindowEvent::ImePreedit(String::new()), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Log {
        typed: RefCell<Vec<String>>,
        raw: std::cell::Cell<bool>,
    }
    struct Model(Rc<Log>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            if let WindowEvent::ImeCommit(text) = event {
                self.0.typed.borrow_mut().push(text);
            }
            false
        }
        fn title(&self) -> &str {
            "Raw keys"
        }
        fn size(&self) -> (i32, i32) {
            (320, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            let add = Action::none().id("add");
            ui.button([16, 16, 80, 32], "Add", add, Button::Normal);
            ui.field([16, 64, 200, 32], "Name", "name", false);
            if self.0.raw.get() {
                ui.raw_keyboard();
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

    unsafe fn has_context(hwnd: HWND) -> bool {
        let context = ImmGetContext(hwnd);
        if context.is_null() {
            return false;
        }
        ImmReleaseContext(hwnd, context);
        true
    }

    #[test]
    fn the_window_and_its_buttons_leave_the_input_method_and_fields_stay() {
        let log = Rc::new(Log::default());
        super::super::super::with_window(Model(log.clone()), false, |hwnd| unsafe {
            pump();
            let field = FindWindowExW(hwnd, null_mut(), WC_EDITW, null());
            let button = FindWindowExW(hwnd, null_mut(), WC_BUTTONW, null());
            assert!(!field.is_null() && !button.is_null());
            let view = |raw| {
                log.raw.set(raw);
                HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
                pump();
            };
            // A machine without input methods has no context to take away.
            let before = has_context(hwnd);
            view(true);
            assert!(!has_context(hwnd) && !has_context(button));
            assert_eq!(has_context(field), before);
            PostMessageW(hwnd, WM_CHAR, usize::from(b'a'), 1);
            pump();
            assert!(log.typed.borrow().is_empty());
            view(false);
            assert_eq!(has_context(hwnd), before);
            assert_eq!(has_context(button), before);
            PostMessageW(hwnd, WM_CHAR, usize::from(b'a'), 1);
            pump();
            assert_eq!(*log.typed.borrow(), ["a"]);
        });
    }
}
