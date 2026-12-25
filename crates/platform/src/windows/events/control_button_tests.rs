use super::*;
use std::{cell::RefCell, rc::Rc};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture;

#[derive(Default)]
struct Log {
    pointer: RefCell<Vec<(f64, f64, PointerKind)>>,
    /// Behave as an application that shows a menu on the press.
    menu: std::cell::Cell<bool>,
    /// The press closed the tab, so the next view has no button.
    closed: std::cell::Cell<bool>,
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
        let WindowEvent::Pointer { x, y, kind, .. } = event else {
            return false;
        };
        self.0.pointer.borrow_mut().push((x, y, kind));
        if self.0.menu.get() {
            menu::tracked();
        }
        if kind == PointerKind::Down(1) {
            self.0.closed.set(true);
        }
        true
    }
    fn title(&self) -> &str {
        "Control buttons"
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
        if !self.0.closed.get() {
            ui.button(
                [16, 16, 80, 32],
                "Tab",
                Action::none().id("tab"),
                Button::Normal,
            );
        }
        ui.field([16, 64, 200, 32], "Name", "name", false);
        ui
    }
}

unsafe fn controls() -> (HWND, HWND) {
    HOST.with_borrow(|host| {
        let host = host.as_ref().unwrap();
        (host.children[0].hwnd, host.children[1].hwnd)
    })
}

unsafe fn send(target: HWND, message: u32) {
    // Five pixels into the control.
    let lparam = 5 | 5 << 16;
    super::super::process_message(&MSG {
        hwnd: target,
        message,
        lParam: lparam,
        ..Default::default()
    });
}

#[test]
fn a_button_passes_the_secondary_button_to_the_application() {
    let log = Rc::new(Log::default());
    with_window(Model(log.clone()), false, |hwnd| unsafe {
        let (button, field) = controls();
        let scale = f64::from(window_dpi(hwnd)) / 96.;
        let mut at = POINT { x: 5, y: 5 };
        MapWindowPoints(button, hwnd, &mut at, 1);
        let at = (f64::from(at.x) / scale, f64::from(at.y) / scale);
        send(button, WM_RBUTTONDOWN);
        send(button, WM_RBUTTONUP);
        assert_eq!(
            *log.pointer.borrow(),
            [
                (at.0, at.1, PointerKind::Down(2)),
                (at.0, at.1, PointerKind::Up(2)),
            ]
        );
        // A text editor keeps it for the system's menu.
        log.pointer.borrow_mut().clear();
        assert!(!button_on_control(
            hwnd,
            &MSG {
                hwnd: field,
                message: WM_RBUTTONDOWN,
                ..Default::default()
            }
        ));
        // The primary button stays with the control.
        send(button, WM_LBUTTONUP);
        assert!(log.pointer.borrow().is_empty());
    });
}

#[test]
fn a_menu_shown_on_a_press_leaves_no_capture() {
    let log = Rc::new(Log::default());
    with_window(Model(log.clone()), false, |hwnd| unsafe {
        let (button, _) = controls();
        send(button, WM_RBUTTONDOWN);
        assert_eq!(GetCapture(), hwnd);
        send(button, WM_RBUTTONUP);
        log.menu.set(true);
        send(button, WM_RBUTTONDOWN);
        assert_ne!(GetCapture(), hwnd);
    });
}

#[test]
fn a_button_passes_the_middle_button_and_may_go_on_the_press() {
    let log = Rc::new(Log::default());
    with_window(Model(log.clone()), false, |hwnd| unsafe {
        let (button, field) = controls();
        for message in [WM_MBUTTONDOWN, WM_MBUTTONUP] {
            assert!(!button_on_control(
                hwnd,
                &MSG {
                    hwnd: field,
                    message,
                    ..Default::default()
                }
            ));
        }
        send(button, WM_MBUTTONDOWN);
        assert_eq!(GetCapture(), hwnd);
        HOST.with(|host| host.borrow_mut().as_mut().unwrap().render(hwnd));
        assert_eq!(IsWindow(button), 0);
        // The capture brings the release to the window.
        send(hwnd, WM_MBUTTONUP);
        assert_ne!(GetCapture(), hwnd);
        let kinds: Vec<_> = log.pointer.borrow().iter().map(|event| event.2).collect();
        assert_eq!(kinds, [PointerKind::Down(1), PointerKind::Up(1)]);
    });
}

#[test]
fn a_press_that_leaves_a_button_is_a_drag_of_the_application() {
    let log = Rc::new(Log::default());
    with_window(Model(log.clone()), false, |hwnd| unsafe {
        let (button, _) = controls();
        let scale = f64::from(window_dpi(hwnd)) / 96.;
        let at = |x: i32, y: i32| {
            let mut point = POINT { x, y };
            MapWindowPoints(button, hwnd, &mut point, 1);
            (f64::from(point.x) / scale, f64::from(point.y) / scale)
        };
        let drag = |message, x: i32, y: i32| {
            super::super::process_message(&MSG {
                hwnd: button,
                message,
                wParam: 1,
                lParam: (x | y << 16) as isize,
                ..Default::default()
            })
        };
        // A move inside the button stays with it.
        drag(WM_LBUTTONDOWN, 5, 5);
        drag(WM_MOUSEMOVE, 9, 5);
        assert!(log.pointer.borrow().is_empty());
        drag(WM_MOUSEMOVE, 5, 120);
        assert_eq!(GetCapture(), hwnd);
        let (from, to) = (at(5, 5), at(5, 120));
        assert_eq!(
            *log.pointer.borrow(),
            [
                (from.0, from.1, PointerKind::Down(0)),
                (to.0, to.1, PointerKind::Move),
            ]
        );
    });
}
