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
    routed: std::cell::Cell<bool>,
    reorder: std::cell::Cell<bool>,
    consume_release: std::cell::Cell<bool>,
    scroll: std::cell::Cell<bool>,
    actions: RefCell<Vec<String>>,
    focused: RefCell<Vec<Option<String>>>,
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
        if matches!(event, WindowEvent::Key { .. }) {
            self.0
                .focused
                .borrow_mut()
                .push(crate::services::focused_button_id());
        }
        let WindowEvent::Pointer { x, y, kind, .. } = event else {
            return false;
        };
        self.0.pointer.borrow_mut().push((x, y, kind));
        if self.0.menu.get() {
            menu::tracked();
        }
        if self.0.reorder.get() {
            return kind == PointerKind::Up(0) && self.0.consume_release.get();
        }
        if self.0.routed.get() {
            return false; // the window owns the sequence even if no repaint is requested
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
    fn dispatch(&mut self, action: &Action) {
        self.0.actions.borrow_mut().push(action.key().to_owned());
    }
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        if !self.0.closed.get() {
            if self.0.routed.get() {
                ui.window_press("tab");
            }
            let button = |ui: &mut Ui| {
                ui.button(
                    [16, 16, 80, 32],
                    if self.0.routed.get() { "" } else { "Tab" },
                    Action::none().id("tab"),
                    Button::Normal,
                )
            };
            if self.0.scroll.get() {
                ui.scroll_area(
                    [10, 10, 200, 48],
                    "tiles",
                    ScrollAxes::Vertical,
                    [200, 200],
                    |ui, _| button(ui),
                );
            } else {
                button(&mut ui);
            }
        }
        ui.field([16, 64, 200, 32], "Name", "name", false);
        if self.0.reorder.get() {
            ui.button(
                [120, 16, 80, 32],
                "Next",
                Action::none().id("next"),
                Button::Normal,
            );
            ui.gestures.push(Gesture::Reorder {
                targets: vec!["tab".into(), "next".into()],
                drop: Action::reorder(|_, _, _| {}).id("drop"),
            });
        }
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
fn focused_button_id_is_available_inside_a_key_callback() {
    assert_eq!(crate::services::focused_button_id(), None);
    let log = Rc::new(Log::default());
    log.scroll.set(true);
    with_window(Model(log.clone()), false, |hwnd| unsafe {
        let (button, field) = controls();
        for control in [button, field, hwnd] {
            SetFocus(control);
            assert_eq!(GetFocus(), control);
            emit(
                hwnd,
                WindowEvent::Key {
                    code: "ArrowLeft",
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers {
                        alt: true,
                        ..Default::default()
                    },
                },
                false,
            );
        }
        assert_eq!(*log.focused.borrow(), [Some("tab".to_owned()), None, None]);
    });
}

#[test]
fn reorder_reports_the_button_press_before_the_captured_move_and_release() {
    let log = Rc::new(Log::default());
    log.reorder.set(true);
    with_window(Model(log.clone()), false, |hwnd| unsafe {
        let (button, _) = controls();
        let scale = f64::from(window_dpi(hwnd)) / 96.;
        let send_at = |target, message, x: i32| {
            let mut pt = POINT {
                x: (x as f64 * scale).round() as i32,
                y: (24. * scale).round() as i32,
            };
            let at = (pt.x as f64 / scale, pt.y as f64 / scale);
            ClientToScreen(hwnd, &mut pt);
            let mut local = pt;
            ScreenToClient(target, &mut local);
            process_message(&MSG {
                hwnd: target,
                message,
                pt,
                wParam: usize::from(message != WM_LBUTTONUP),
                lParam: (local.x | local.y << 16) as isize,
                ..Default::default()
            });
            at
        };
        let from = send_at(button, WM_LBUTTONDOWN, 24);
        assert_eq!(GetCapture(), hwnd);
        let to = send_at(hwnd, WM_MOUSEMOVE, 128);
        send_at(hwnd, WM_LBUTTONUP, 128);
        assert_ne!(GetCapture(), hwnd);
        assert_eq!(
            *log.pointer.borrow(),
            [
                (from.0, from.1, PointerKind::Down(0)),
                (to.0, to.1, PointerKind::Move),
                (to.0, to.1, PointerKind::Up(0)),
            ]
        );
        assert_eq!(*log.actions.borrow(), ["drop"]);
        // Consuming the release cancels the drop and must let go of capture.
        log.consume_release.set(true);
        let (button, _) = controls();
        send_at(button, WM_LBUTTONDOWN, 24);
        send_at(hwnd, WM_MOUSEMOVE, 128);
        send_at(hwnd, WM_LBUTTONUP, 128);
        assert_ne!(GetCapture(), hwnd);
        assert_eq!(*log.actions.borrow(), ["drop"]);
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

#[test]
fn window_press_captures_at_down_even_when_the_scrolled_button_disappears() {
    for scroll in [false, true] {
        let log = Rc::new(Log::default());
        log.routed.set(true);
        log.scroll.set(scroll);
        with_window(Model(log.clone()), false, |hwnd| unsafe {
            let (button, _) = controls();
            let mut at = POINT { x: 5, y: 5 };
            MapWindowPoints(button, hwnd, &mut at, 1);
            let scale = f64::from(window_dpi(hwnd)) / 96.;
            // Native activation (including accessibility) still uses the action.
            let actions = || {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, hwnd, WM_APP, WM_APP, PM_REMOVE) != 0 {
                    process_message(&msg);
                }
                std::mem::take(&mut *log.actions.borrow_mut())
            };
            SendMessageW(button, BM_CLICK, 0, 0);
            assert_eq!(actions(), ["tab"]);
            SetFocus(button);
            for key in [VK_SPACE, VK_RETURN] {
                for message in [WM_KEYDOWN, WM_KEYUP] {
                    process_message(&MSG {
                        hwnd: button,
                        message,
                        wParam: key as usize,
                        ..Default::default()
                    });
                }
                assert_eq!(actions(), ["tab"], "key {key}");
            }
            assert!(log.pointer.borrow().is_empty());
            send(button, WM_LBUTTONDOWN);
            assert_eq!(GetCapture(), hwnd);
            assert_eq!(
                *log.pointer.borrow(),
                [(
                    at.x as f64 / scale,
                    at.y as f64 / scale,
                    PointerKind::Down(0)
                )]
            );
            log.closed.set(true);
            HOST.with(|host| host.borrow_mut().as_mut().unwrap().render(hwnd));
            assert_eq!(IsWindow(button), 0);
            assert_eq!(GetCapture(), hwnd);
            send(hwnd, WM_MOUSEMOVE);
            send(hwnd, WM_LBUTTONUP);
            assert_ne!(GetCapture(), hwnd);
            let kinds: Vec<_> = log.pointer.borrow().iter().map(|e| e.2).collect();
            assert_eq!(
                kinds,
                [PointerKind::Down(0), PointerKind::Move, PointerKind::Up(0)]
            );
            assert!(actions().is_empty());
        });
    }
}
