//! Keys and focus of declared fields, and presses on focusable surfaces.
use super::*;
use onbit_core::{FieldKey, FieldKeyPress, FocusRequest, Modifiers};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

const APPLY: u32 = WM_APP + 47;

pub(super) unsafe fn schedule(hwnd: HWND) {
    PostMessageW(hwnd, APPLY, 0, 0);
}

/// Make a text control tell its window when the focus comes and goes.
pub(super) unsafe fn watch(hwnd: HWND) {
    editing::SetWindowSubclass(hwnd, focus_changed, 3, 0);
}

unsafe extern "system" fn focus_changed(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        editing::RemoveWindowSubclass(hwnd, focus_changed, id);
    }
    if matches!(message, WM_SETFOCUS | WM_KILLFOCUS) {
        schedule(GetAncestor(hwnd, GA_ROOT));
    }
    editing::DefSubclassProc(hwnd, message, wp, lp)
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32) -> Option<LRESULT> {
    if msg != APPLY {
        return None;
    }
    check(hwnd);
    Some(0)
}

/// The declared field in a control.
fn field_of(host: &Host, control: HWND) -> Option<String> {
    let child = host.children.iter().find(|child| child.hwnd == control)?;
    child.field_value.as_ref()?;
    let key = &host.ui.items[child.index].action;
    host.ui.reports_field_events(key).then(|| key.clone())
}

unsafe fn check(hwnd: HWND) {
    // The focus stays with its control while another window is active.
    let focus = GetFocus();
    if focus.is_null() || GetAncestor(focus, GA_ROOT) != hwnd {
        return;
    }
    HOST.with(|slot| {
        let Ok(mut borrow) = slot.try_borrow_mut() else {
            return schedule(hwnd);
        };
        let Some(host) = borrow.as_mut() else { return };
        let changes = crate::field_events::moved(field_of(host, focus).as_deref());
        if changes.is_empty() {
            return;
        }
        host.commit_fields();
        crate::field_events::report(&mut **host.app.get_mut(), &changes);
        host.render(hwnd);
    });
}

/// True when the application consumed the key. An input method that handles a
/// key delivers it as `VK_PROCESSKEY`, so it has had it first.
pub(super) unsafe fn key(hwnd: HWND, msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let key = match msg.wParam as u16 {
        VK_ESCAPE => FieldKey::Escape,
        VK_RETURN => FieldKey::Enter,
        VK_UP => FieldKey::ArrowUp,
        VK_DOWN => FieldKey::ArrowDown,
        VK_BACK => FieldKey::Backspace,
        _ => return false,
    };
    let focus = GetFocus();
    if focus.is_null() || focus != msg.hwnd || has_composition(focus) {
        return false;
    }
    if key == FieldKey::Backspace && GetWindowTextLengthW(focus) != 0 {
        return false;
    }
    let down = |key: u16| GetKeyState(i32::from(key)) < 0;
    let press = FieldKeyPress {
        key,
        modifiers: Modifiers {
            shift: down(VK_SHIFT),
            control: down(VK_CONTROL),
            alt: down(VK_MENU),
            meta: down(VK_LWIN) || down(VK_RWIN),
        },
    };
    HOST.with(|slot| {
        let Ok(mut borrow) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = borrow.as_mut() else {
            return false;
        };
        let Some(field) = field_of(host, focus) else {
            return false;
        };
        host.commit_fields();
        let handled = host.app.get_mut().field_key(&field, press);
        if handled {
            host.render(hwnd);
        }
        handled
    })
}

/// A press that lands on a focusable surface moves the focus to the window,
/// before the application hears of the press. The surface itself is
/// transparent to the pointer.
pub(super) unsafe fn press(hwnd: HWND, msg: &MSG) {
    if !matches!(
        msg.message,
        WM_LBUTTONDOWN
            | WM_LBUTTONDBLCLK
            | WM_RBUTTONDOWN
            | WM_RBUTTONDBLCLK
            | WM_MBUTTONDOWN
            | WM_MBUTTONDBLCLK
    ) || (msg.hwnd != hwnd && !scroll::is_area(msg.hwnd))
    {
        return;
    }
    let mut point = msg.pt;
    ScreenToClient(hwnd, &mut point);
    let name = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let x = (f64::from(point.x) / host.scale).floor() as i32;
        let y = (f64::from(point.y) / host.scale).floor() as i32;
        host.ui.focusable_surface_at(x, y).map(str::to_owned)
    });
    if let Some(name) = name {
        crate::focus::push(FocusRequest::new(name));
        focus::apply(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Data {
        events: RefCell<Vec<String>>,
        requests: RefCell<Vec<FocusRequest>>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Field events"
        }
        fn size(&self) -> (i32, i32) {
            (320, 240)
        }
        fn value(&self, _: &str) -> &str {
            "text"
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn take_focus_request(&mut self) -> Option<FocusRequest> {
            self.0.requests.borrow_mut().pop()
        }
        fn field_key(&mut self, field: &str, press: FieldKeyPress) -> bool {
            let line = format!("{field} {:?}", press.key);
            self.0.events.borrow_mut().push(line);
            press.key != FieldKey::ArrowUp
        }
        fn field_focus_changed(&mut self, field: &str, focused: bool) {
            let line = format!("{field} {focused}");
            self.0.events.borrow_mut().push(line);
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.field([0, 0, 200, 30], "Find", "find", false);
            ui.field([0, 40, 200, 30], "Name", "name", false);
            ui.native_surface([0, 80, 200, 100], "terminal");
            ui.field_events("find");
            ui.focusable_surface("terminal");
            ui
        }
    }

    unsafe fn pump() {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            process_message(&msg);
        }
    }

    unsafe fn child(index: usize) -> HWND {
        HOST.with(|slot| {
            let slot = slot.borrow();
            let children = &slot.as_ref().unwrap().children;
            children.iter().find(|c| c.index == index).unwrap().hwnd
        })
    }

    unsafe fn down(control: HWND, key: u16) {
        process_message(&MSG {
            hwnd: control,
            message: WM_KEYDOWN,
            wParam: key as usize,
            ..Default::default()
        });
        pump();
    }

    #[test]
    fn keys_focus_and_surfaces_reach_the_application() {
        let data = Rc::new(Data::default());
        with_window(Model(data.clone()), false, |hwnd| unsafe {
            HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            pump();
            let events = || data.events.take();
            let (find, name) = (child(0), child(1));
            SetFocus(find);
            pump();
            assert_eq!(events(), ["find true"]);
            down(find, VK_ESCAPE);
            down(find, VK_RETURN);
            down(find, VK_UP);
            down(find, VK_DOWN);
            assert_eq!(
                events(),
                [
                    "find Escape",
                    "find Enter",
                    "find ArrowUp",
                    "find ArrowDown"
                ]
            );
            SetFocus(name);
            pump();
            assert_eq!(events(), ["find false"]);
            down(name, VK_ESCAPE);
            assert!(events().is_empty());

            SetFocus(find);
            pump();
            events();
            let mut point = POINT { x: 20, y: 0 };
            let scale = HOST.with(|slot| slot.borrow().as_ref().unwrap().scale);
            point.y = (120. * scale) as i32;
            ClientToScreen(hwnd, &mut point);
            process_message(&MSG {
                hwnd,
                message: WM_LBUTTONDOWN,
                pt: point,
                ..Default::default()
            });
            pump();
            assert_eq!(GetFocus(), hwnd);
            assert_eq!(events(), ["find false"]);

            SetFocus(name);
            data.requests
                .borrow_mut()
                .push(FocusRequest::new("terminal"));
            HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            focus::apply(hwnd);
            pump();
            assert_eq!(GetFocus(), hwnd);
        });
    }
}
