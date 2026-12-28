use super::*;
use std::{cell::RefCell, rc::Rc};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;

#[derive(Default)]
struct Log {
    events: RefCell<Vec<WindowEvent>>,
    raw: std::cell::Cell<bool>,
    /// The application has something for the secondary button.
    menu: std::cell::Cell<bool>,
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
        if !matches!(event, WindowEvent::Pointer { .. } | WindowEvent::Key { .. }) {
            return false;
        }
        let pointer = matches!(event, WindowEvent::Pointer { .. });
        self.0.events.borrow_mut().push(event);
        pointer && self.0.menu.get()
    }
    fn title(&self) -> &str {
        "Menu key"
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
        let tab = Action::none().id("tab");
        ui.button([16, 16, 80, 32], "Tab", tab, Button::Normal);
        ui.field([16, 64, 200, 32], "Name", "name", false);
        if self.0.raw.get() {
            ui.raw_keyboard();
        }
        ui
    }
}

/// Send a key to the focused control, with Shift as given. Whether it was used.
unsafe fn send(hwnd: HWND, target: HWND, message: u32, key: u16, shift: bool) -> bool {
    let message = MSG {
        hwnd: target,
        message,
        wParam: usize::from(key),
        ..Default::default()
    };
    let modifiers = Modifiers {
        shift,
        ..Default::default()
    };
    menu_key(hwnd, &message, modifiers)
}

#[test]
fn the_menu_key_on_a_button_is_a_right_click_inside_it() {
    let log = Rc::new(Log::default());
    super::super::with_window(Model(log.clone()), false, |hwnd| unsafe {
        let (button, field) = HOST.with_borrow(|host| {
            let host = host.as_ref().unwrap();
            (host.children[0].hwnd, host.children[1].hwnd)
        });
        SetFocus(button);
        assert_eq!(GetFocus(), button);
        // Nothing for the secondary button: the key stays a key.
        assert!(!send(hwnd, button, WM_KEYDOWN, VK_APPS, false));
        log.menu.set(true);
        for (down, up, key, shift) in [
            (WM_KEYDOWN, WM_KEYUP, VK_APPS, false),
            (WM_SYSKEYDOWN, WM_SYSKEYUP, VK_F10, true),
        ] {
            log.events.borrow_mut().clear();
            assert!(send(hwnd, button, down, key, shift));
            assert!(send(hwnd, button, up, key, shift));
            let events = log.events.take();
            let inside = |x: f64, y: f64| (16. ..96.).contains(&x) && (16. ..48.).contains(&y);
            assert!(
                matches!(
                    events[..],
                    [
                        WindowEvent::Pointer { x, y, kind: PointerKind::Down(2), .. },
                        WindowEvent::Pointer { kind: PointerKind::Up(2), .. },
                    ] if inside(x, y)
                ),
                "{events:?}"
            );
        }
        // F10 alone is not a request, and a field keeps the system's menu.
        assert!(!send(hwnd, button, WM_SYSKEYDOWN, VK_F10, false));
        SetFocus(field);
        assert!(!send(hwnd, field, WM_KEYDOWN, VK_APPS, false));
        // Raw keys go to the application as keys.
        log.raw.set(true);
        HOST.with(|host| host.borrow_mut().as_mut().unwrap().render(hwnd));
        let button = HOST.with_borrow(|host| host.as_ref().unwrap().children[0].hwnd);
        SetFocus(button);
        log.events.borrow_mut().clear();
        assert!(!send(hwnd, button, WM_KEYDOWN, VK_APPS, false));
        assert!(log.events.borrow().is_empty());
    });
}
