//! The menu key and Shift+F10 on a focused button, a field and raw keys.
use super::*;
use std::{cell::Cell, rc::Rc};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration() -> i32;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_new(kind: i32) -> Ptr;
    fn gdk_event_free(event: Ptr);
}

#[repr(C)]
struct Key {
    kind: i32,
    window: Ptr,
    send_event: i8,
    time: u32,
    state: u32,
    keyval: u32,
    length: i32,
    string: Ptr,
    hardware_keycode: u16,
}

// Key value, X key code and modifier state.
const MENU: (u32, u16, u32) = (0xff67, 135, 0);
const SHIFT_F10: (u32, u16, u32) = (0xffc7, 76, 1);
const F10: (u32, u16, u32) = (0xffc7, 76, 0);

#[derive(Default)]
struct Log {
    events: RefCell<Vec<WindowEvent>>,
    raw: Cell<bool>,
    /// The application has something for the secondary button.
    menu: Cell<bool>,
}
struct Model(Rc<Log>);
impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn observes_focused_button_keys(&self) -> bool {
        true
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

/// Route one key event. Whether it stayed out of GTK.
unsafe fn send(
    window: Ptr,
    id: WindowId,
    kind: i32,
    (keyval, code, state): (u32, u16, u32),
) -> bool {
    in_window(id, || {
        let event = gdk_event_new(kind);
        let key = &mut *event.cast::<Key>();
        key.window = g_object_ref(gtk_widget_get_window(window));
        key.keyval = keyval;
        key.hardware_keycode = code;
        key.state = state;
        let used = route(event);
        gdk_event_free(event);
        used
    })
    .expect("scope")
}

/// Press, repeat and release a key. Which of them were used, and the events that
/// reached the application.
unsafe fn press(
    window: Ptr,
    id: WindowId,
    log: &Log,
    key: (u32, u16, u32),
) -> ([bool; 3], Vec<WindowEvent>) {
    log.events.borrow_mut().clear();
    let used = [8, 8, 9].map(|kind| send(window, id, kind, key));
    (used, log.events.take())
}

fn right_click(events: &[WindowEvent]) -> bool {
    // Inside the button.
    let inside = |x: f64, y: f64| (16. ..96.).contains(&x) && (16. ..48.).contains(&y);
    matches!(
        events,
        [
            WindowEvent::Pointer { x, y, kind: PointerKind::Down(2), .. },
            WindowEvent::Pointer { kind: PointerKind::Up(2), .. },
        ] if inside(*x, *y)
    )
}

#[test]
fn the_menu_key_on_a_button_is_a_right_click_inside_it() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
        let log = Rc::new(Log::default());
        let window = insert_window(Box::new(Model(log.clone())), false);
        gtk_widget_show_all(window);
        while gtk_events_pending() != 0 {
            gtk_main_iteration();
        }
        let id = WINDOWS
            .with(|windows| windows.id_for_native(window as usize))
            .expect("window");
        let widget = |index: usize| {
            in_window(id, || {
                HOST.with(|slot| slot.borrow().as_ref().expect("host").widgets[index])
            })
            .expect("scope")
        };
        pointer::gtk_widget_grab_focus(widget(0));
        // Nothing for the secondary button: the key is not used.
        let (used, events) = press(window, id, &log, MENU);
        assert_eq!(used, [false; 3]);
        assert!(right_click(&events[..2]), "{events:?}");

        log.menu.set(true);
        for key in [MENU, SHIFT_F10] {
            let (used, events) = press(window, id, &log, key);
            assert_eq!(used, [true; 3]);
            assert!(right_click(&events), "{events:?}");
        }
        assert_eq!(press(window, id, &log, F10), ([false; 3], Vec::new()));

        // A field keeps the system's menu.
        pointer::gtk_widget_grab_focus(widget(1));
        assert_eq!(press(window, id, &log, MENU), ([false; 3], Vec::new()));

        // Raw keys are never a right click.
        log.raw.set(true);
        in_window(id, || {
            HOST.with(|slot| slot.borrow_mut().as_mut().expect("host").render())
        })
        .expect("scope");
        pointer::gtk_widget_grab_focus(widget(0));
        assert_eq!(press(window, id, &log, SHIFT_F10), ([false; 3], Vec::new()));
        // On the window itself they reach the application as keys.
        gtk_window_set_focus(window, null_mut());
        for key in [MENU, SHIFT_F10] {
            let (_, events) = press(window, id, &log, key);
            assert!(
                events.len() == 3
                    && events
                        .iter()
                        .all(|event| matches!(event, WindowEvent::Key { .. })),
                "{events:?}"
            );
        }
        gtk_widget_destroy(window);
    });
}
