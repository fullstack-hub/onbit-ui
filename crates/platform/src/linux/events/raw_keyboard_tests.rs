//! A raw screen beside a text field. The input method is the one GTK loads for
//! the display, its simple context composes dead keys without a server.
use super::*;
use std::{cell::Cell, rc::Rc};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration() -> i32;
    fn gtk_widget_event(widget: Ptr, event: Ptr) -> i32;
    fn gtk_entry_get_text(entry: Ptr) -> Str;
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

// Key value and X key code.
const A: (u32, u16) = (0x61, 38);
const E: (u32, u16) = (0x65, 26);
const DEAD_ACUTE: (u32, u16) = (0xfe51, 48);
const BACKSPACE: (u32, u16) = (0xff08, 22);
const ENTER: (u32, u16) = (0xff0d, 36);
const LEFT: (u32, u16) = (0xff51, 113);

#[derive(Default)]
struct Log {
    events: RefCell<Vec<WindowEvent>>,
    raw: Cell<bool>,
}
struct Model(Rc<Log>);
impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        use WindowEvent::{ImeCommit, ImePreedit, Key};
        if matches!(
            event,
            ImeCommit(_) | ImePreedit(_) | Key { pressed: true, .. }
        ) {
            self.0.events.borrow_mut().push(event);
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
        ui.field([0, 0, 200, 32], "Name", "name", false);
        if self.0.raw.get() {
            ui.raw_keyboard();
        }
        ui
    }
}

unsafe fn pump() {
    for _ in 0..20 {
        while gtk_events_pending() != 0 {
            gtk_main_iteration();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

struct Screen<'a> {
    window: Ptr,
    id: WindowId,
    log: &'a Log,
}
impl Screen<'_> {
    /// Press a key. Without the application's focus GTK gets it next, as from
    /// its main loop. The events that reached the application.
    unsafe fn press(&self, (keyval, code): (u32, u16)) -> Vec<WindowEvent> {
        self.log.events.borrow_mut().clear();
        in_window(self.id, || {
            let event = gdk_event_new(8);
            let key = &mut *event.cast::<Key>();
            key.window = g_object_ref(gtk_widget_get_window(self.window));
            key.keyval = keyval;
            key.hardware_keycode = code;
            if !route(event) && !gtk_window_get_focus(self.window).is_null() {
                gtk_widget_event(self.window, event);
            }
            gdk_event_free(event);
        })
        .expect("scope");
        self.log.events.take()
    }

    unsafe fn view(&self, raw: bool) -> Vec<WindowEvent> {
        self.log.events.borrow_mut().clear();
        self.log.raw.set(raw);
        in_window(self.id, || {
            HOST.with(|slot| slot.borrow_mut().as_mut().expect("host").render())
        })
        .expect("scope");
        pump();
        self.log.events.take()
    }

    unsafe fn activate(&self, active: bool) {
        let data = self.id.0 as Ptr;
        if active {
            focus_in(self.window, null_mut(), data);
        } else {
            focus_out(self.window, null_mut(), data);
        }
    }
}

fn pressed(events: &[WindowEvent], code: &str) -> bool {
    matches!(events, [WindowEvent::Key { code: found, .. }] if *found == code)
}

fn committed(events: &[WindowEvent], text: &str) -> bool {
    events
        .iter()
        .any(|event| matches!(event, WindowEvent::ImeCommit(value) if value == text))
}

#[test]
fn raw_keys_skip_the_input_method_except_in_a_text_field() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
        let log = Rc::new(Log::default());
        let window = insert_window(Box::new(Model(log.clone())), false);
        gtk_widget_show_all(window);
        pump();
        let id = WINDOWS
            .with(|windows| windows.id_for_native(window as usize))
            .expect("window");
        let screen = Screen {
            window,
            id,
            log: &log,
        };
        screen.activate(true);
        gtk_window_set_focus(window, null_mut());

        // Without raw keys the input method types and composes.
        assert!(committed(&screen.press(A), "a"));
        let composing = screen.press(DEAD_ACUTE);
        assert!(
            composing
                .iter()
                .any(|event| matches!(event, WindowEvent::ImePreedit(value) if !value.is_empty()))
        );

        assert_eq!(screen.view(true), [WindowEvent::ImePreedit(String::new())]);
        for (key, code) in [
            (E, "KeyE"),
            (A, "KeyA"),
            (BACKSPACE, "Backspace"),
            (ENTER, "Enter"),
            (LEFT, "ArrowLeft"),
        ] {
            let events = screen.press(key);
            assert!(pressed(&events, code), "{code}: {events:?}");
        }
        assert_eq!(screen.press(DEAD_ACUTE).len(), 1);
        assert_eq!(screen.press(E).len(), 1);

        // Another window in front and back.
        screen.activate(false);
        screen.activate(true);
        assert!(pressed(&screen.press(A), "KeyA"));

        // The field has its own input method, which still composes.
        let field = in_window(id, || {
            HOST.with(|slot| slot.borrow().as_ref().expect("host").widgets[0])
        })
        .expect("scope");
        pointer::gtk_widget_grab_focus(field);
        for key in [DEAD_ACUTE, E] {
            assert!(screen.press(key).is_empty());
        }
        assert_eq!(CStr::from_ptr(gtk_entry_get_text(field)).to_str(), Ok("é"));
        gtk_window_set_focus(window, null_mut());
        assert!(pressed(&screen.press(A), "KeyA"));

        assert_eq!(screen.view(false), []);
        assert!(committed(&screen.press(A), "a"));
        gtk_widget_destroy(window);
    });
}
