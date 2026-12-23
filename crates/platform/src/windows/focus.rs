//! Focus requests. A window that is not active takes one when it is next
//! activated, so that a request never activates a window.
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;

const APPLY: u32 = WM_APP + 46;
const EM_SETSEL: u32 = 0x00b1;
const EM_SCROLLCARET: u32 = 0x00b7;

pub(super) unsafe fn schedule(hwnd: HWND) {
    PostMessageW(hwnd, APPLY, 0, 0);
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, _: LPARAM) -> Option<LRESULT> {
    match msg {
        APPLY => {
            if GetActiveWindow() == hwnd {
                apply(hwnd);
            }
            Some(0)
        }
        // After the default procedure has focused the window itself.
        WM_ACTIVATE if wp & 0xffff != 0 => {
            schedule(hwnd);
            None
        }
        _ => None,
    }
}

/// The window of the control for the request and what to scroll first.
unsafe fn target(
    host: &Host,
    request: &FocusRequest,
) -> Option<(HWND, usize, crate::focus::Reveal)> {
    let (item, scroll) = crate::focus::resolve(&host.ui, request)?;
    let child = host.children.iter().find(|child| child.index == item)?;
    // The window itself holds the keyboard for a surface.
    let control = if host.ui.takes_keyboard(item) {
        GetAncestor(child.hwnd, GA_ROOT)
    } else {
        child.hwnd
    };
    Some((control, item, scroll))
}

/// Apply the pending request. The host must be free.
pub(super) unsafe fn apply(hwnd: HWND) {
    let Some(request) = HOST.with(|slot| slot.try_borrow().ok().map(|_| crate::focus::take()))
    else {
        return schedule(hwnd);
    };
    let Some(request) = request else { return };
    let find = |request: &FocusRequest| {
        HOST.with(|slot| {
            let slot = slot.try_borrow().ok()?;
            target(slot.as_ref()?, request)
        })
    };
    let Some((control, ..)) = find(&request) else {
        return;
    };
    let focus = GetFocus();
    let composing = !focus.is_null() && has_composition(focus);
    // Keep the composition and the selection of the control that has both.
    if focus == control && (composing || !request.select_all) {
        return;
    }
    // The result of a composition reaches its editor or the application while
    // the host is free.
    if composing {
        let context = ImmGetContext(focus);
        if !context.is_null() {
            ImmNotifyIME(context, NI_COMPOSITIONSTR, CPS_COMPLETE, 0);
            ImmReleaseContext(focus, context);
        }
    }
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            host.commit_fields();
            if composing {
                host.render(hwnd);
            }
        }
    });
    if let Some((_, _, Some((area, offset)))) = find(&request) {
        scroll::scroll(hwnd, |_| Some((area, offset)));
    }
    let Some((control, item, _)) = find(&request) else {
        return;
    };
    if GetFocus() != control {
        SetFocus(control);
    }
    HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else { return };
        let Some(host) = slot.as_ref() else { return };
        if matches!(host.ui.items[item].kind, Kind::Field(_) | Kind::TextArea) {
            let end = GetWindowTextLengthW(control) as usize;
            let start = if request.select_all { 0 } else { end };
            SendMessageW(control, EM_SETSEL, start, end as isize);
            SendMessageW(control, EM_SCROLLCARET, 0, 0);
        }
        host.invalidate_choices(hwnd);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Data {
        requests: RefCell<Vec<FocusRequest>>,
        actions: RefCell<Vec<String>>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn take_focus_request(&mut self) -> Option<FocusRequest> {
            self.0.requests.borrow_mut().pop()
        }
        fn title(&self) -> &str {
            "Focus"
        }
        fn size(&self) -> (i32, i32) {
            (320, 240)
        }
        fn value(&self, _: &str) -> &str {
            "1234"
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, action: &Action) {
            self.0.actions.borrow_mut().push(action.key().into());
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.field([0, 0, 200, 30], "Key", "key", false);
            ui.items.push(Item {
                rect: [0, 40, 200, 30],
                text: "Yearly".into(),
                action: "yearly".into(),
                handler: Action::none().id("yearly"),
                centered: false,
                kind: Kind::Radio {
                    group: "plan".into(),
                    on: false,
                },
            });
            ui.scroll_area(
                [0, 80, 200, 100],
                "list",
                ScrollAxes::Vertical,
                [200, 400],
                |ui, _| {
                    let far = Action::none().id("far");
                    ui.button([0, 380, 200, 30], "Far", far, Button::Row);
                },
            );
            ui
        }
    }

    unsafe fn request(hwnd: HWND, data: &Data, request: FocusRequest) {
        data.requests.borrow_mut().push(request);
        HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
        apply(hwnd);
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

    struct Choices(Rc<RefCell<Vec<String>>>);
    impl Application for Choices {
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Choices"
        }
        fn size(&self) -> (i32, i32) {
            (320, 240)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, action: &Action) {
            self.0.borrow_mut().push(action.key().into());
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            let choices = [("a", "A"), ("b", "B"), ("c", "C")];
            ui.radio_group([0, 0, 300, 24], &choices, "theme", "b");
            ui.radio_group([0, 40, 300, 24], &choices, "open", "");
            let save = Action::none().id("save");
            ui.button([0, 80, 80, 30], "Save", save, Button::Plain);
            ui
        }
    }

    #[test]
    fn tab_passes_radio_groups_without_choosing() {
        let chosen = Rc::new(RefCell::new(Vec::new()));
        with_window(Choices(chosen.clone()), false, |_| unsafe {
            let press = |key: u16| {
                let msg = MSG {
                    hwnd: GetFocus(),
                    message: WM_KEYDOWN,
                    wParam: key as usize,
                    ..Default::default()
                };
                process_message(&msg);
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    process_message(&msg);
                }
            };
            SetFocus(child("save"));
            for stop in ["theme:b", "open:a", "save", "theme:b"] {
                press(VK_TAB);
                assert_eq!(GetFocus(), child(stop), "{stop}");
            }
            assert!(chosen.borrow().is_empty(), "{:?}", chosen.borrow());
            // An assistive tool focuses any button.
            SetFocus(child("open:c"));
            assert_eq!(SendMessageW(child("open:c"), BM_GETCHECK, 0, 0), 0);
            press(VK_TAB);
            assert_eq!(GetFocus(), child("save"));
            assert!(chosen.borrow().is_empty());
            // The arrow keys choose, once.
            SetFocus(child("theme:b"));
            press(VK_RIGHT);
            assert_eq!(GetFocus(), child("theme:c"));
            assert_eq!(*chosen.borrow(), ["theme:c"]);
        });
    }

    #[test]
    fn requests_move_the_focus_select_text_and_reveal() {
        const EM_GETSEL: u32 = 0x00b0;
        let data = Rc::new(Data::default());
        with_window(Model(data.clone()), false, |hwnd| unsafe {
            HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            let selection = |key| {
                let value = SendMessageW(child(key), EM_GETSEL, 0, 0);
                (value & 0xffff, value >> 16)
            };
            request(hwnd, &data, FocusRequest::new("key"));
            assert_eq!(GetFocus(), child("key"));
            assert_eq!(selection("key"), (4, 4));
            request(hwnd, &data, FocusRequest::new("key").select_all());
            assert_eq!(selection("key"), (0, 4));
            request(hwnd, &data, FocusRequest::new("yearly"));
            assert_eq!(GetFocus(), child("yearly"));
            assert!(data.actions.borrow().is_empty());
            request(hwnd, &data, FocusRequest::new("missing"));
            assert_eq!(GetFocus(), child("yearly"));
            request(hwnd, &data, FocusRequest::new("far"));
            assert_eq!(GetFocus(), child("far"));
            let offset = HOST.with(|s| s.borrow().as_ref().unwrap().ui.scrolls[0].offset[1]);
            assert!(offset > 0.);
        });
    }
}
