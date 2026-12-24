//! A window that observes events and draws its own input gets the keyboard.
use super::*;
use std::{cell::Cell, rc::Rc};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration() -> i32;
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_widget_get_window(widget: Ptr) -> Ptr;
    fn gtk_widget_child_focus(widget: Ptr, direction: i32) -> i32;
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

struct Model {
    keys: Rc<Cell<u32>>,
    button: bool,
    observes: Rc<Cell<bool>>,
}
impl Application for Model {
    fn observes_window_events(&self) -> bool {
        self.observes.get()
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        if matches!(event, WindowEvent::Key { .. }) {
            self.keys.set(self.keys.get() + 1);
        }
        true
    }
    fn title(&self) -> &str {
        "Editor"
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
        ui.panel([0, 0, 320, 200], Fill::Card, 0);
        if self.button {
            ui.button(
                [0, 0, 100, 32],
                "Save",
                Action::none().id("save"),
                Button::Normal,
            );
        }
        ui
    }
}

/// The widget with the focus, and the keys that reached the application.
/// `late` starts to observe events only after the window has opened.
unsafe fn open(button: bool, late: bool) -> (bool, u32) {
    let keys = Rc::new(Cell::new(0));
    let observes = Rc::new(Cell::new(!late));
    let model = Model {
        keys: keys.clone(),
        button,
        observes: observes.clone(),
    };
    let window = insert_window(Box::new(model), false);
    focus::show(window, gtk_widget_show_all);
    for _ in 0..20 {
        while gtk_events_pending() != 0 {
            gtk_main_iteration();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    observes.set(true);
    if late {
        // What a press on a row of a list does.
        gtk_window_set_focus(window, null_mut());
    }
    let focus = gtk_window_get_focus(window);
    let on_control = in_window(
        WINDOWS
            .with(|windows| windows.id_for_native(window as usize))
            .expect("window"),
        || {
            let on_control = HOST.with(|slot| {
                let slot = slot.borrow();
                slot.as_ref().expect("host").widgets.contains(&focus)
            });
            let event = gdk_event_new(8);
            let key = &mut *event.cast::<Key>();
            key.window = g_object_ref(gtk_widget_get_window(window));
            key.hardware_keycode = 38;
            events::route(event);
            gdk_event_free(event);
            on_control
        },
    )
    .expect("scope");
    assert_eq!(on_control, !focus.is_null());
    gtk_widget_destroy(window);
    (on_control, keys.get())
}

#[test]
fn keys_reach_a_window_that_appears_with_or_without_controls() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
        assert_eq!(open(false, false), (false, 1));
        assert_eq!(open(true, false), (false, 1));
        assert_eq!(open(false, true), (false, 1));
    });
}

struct Form;
impl Application for Form {
    fn title(&self) -> &str {
        "Form"
    }
    fn size(&self) -> (i32, i32) {
        (400, 200)
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 400, 200],
            "page",
            ScrollAxes::Vertical,
            [0, 600],
            |ui, _| {
                ui.segments(SegmentLook::default(), |ui| {
                    ui.radio_group([20, 10, 160, 32], &[("a", "A"), ("b", "B")], "open", "b");
                });
                for (index, on) in [false, true, false].into_iter().enumerate() {
                    let y = 60 + 60 * index as i32;
                    let id = Action::none().id(format!("switch{index}"));
                    ui.switch([320, y, 54, 26], "Sync", id, on);
                }
                ui.button(
                    [20, 260, 100, 32],
                    "Save",
                    Action::none().id("save"),
                    Button::Normal,
                );
            },
        );
        ui
    }
}

#[test]
fn tab_follows_the_order_of_the_items() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
        let window = insert_window(Box::new(Form), true);
        for _ in 0..20 {
            while gtk_events_pending() != 0 {
                gtk_main_iteration();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut stops = Vec::new();
        for _ in 0..5 {
            gtk_widget_child_focus(window, 0);
            while gtk_events_pending() != 0 {
                gtk_main_iteration();
            }
            let focus = gtk_window_get_focus(window);
            let id = WINDOWS.with(|w| w.id_for_native(window as usize)).unwrap();
            let action = in_window(id, || {
                HOST.with(|slot| {
                    let slot = slot.borrow();
                    let host = slot.as_ref().expect("host");
                    let at = host.widgets.iter().position(|&w| w == focus);
                    at.map(|i| host.ui.items[i].action.clone())
                })
            });
            stops.push(action.flatten());
        }
        gtk_widget_destroy(window);
        // One stop in the radio group, at its chosen button.
        let wanted = ["open:b", "switch0", "switch1", "switch2", "save"];
        assert_eq!(stops, wanted.map(|key| Some(key.to_owned())));
    });
}
