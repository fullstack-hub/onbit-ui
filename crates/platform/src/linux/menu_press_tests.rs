//! A menu opened from a pointer press stays open after the button is released.
use super::*;
use onbit_core::{MenuItem, PointerKind, WindowEvent};
use std::{cell::Cell, rc::Rc};

#[repr(C)]
struct ButtonEvent {
    kind: i32,
    window: Ptr,
    send_event: i8,
    time: u32,
    x: f64,
    y: f64,
    axes: Ptr,
    state: u32,
    button: u32,
    device: Ptr,
    x_root: f64,
    y_root: f64,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration() -> i32;
    fn gtk_grab_get_current() -> Ptr;
    fn gtk_menu_shell_deactivate(menu: Ptr);
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_new(kind: i32) -> Ptr;
    fn gdk_event_put(event: Ptr);
    fn gdk_event_free(event: Ptr);
    fn gdk_event_set_device(event: Ptr, device: Ptr);
    fn gdk_display_get_default() -> Ptr;
    fn gdk_display_get_default_seat(display: Ptr) -> Ptr;
    fn gdk_seat_get_pointer(seat: Ptr) -> Ptr;
    fn gdk_window_get_origin(window: Ptr, x: *mut i32, y: *mut i32) -> i32;
}

struct Model {
    pressed: Rc<Cell<bool>>,
    closed: Rc<Cell<bool>>,
}

impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        if let WindowEvent::Pointer {
            kind: PointerKind::Down(_),
            ..
        } = event
            && !self.pressed.replace(true)
        {
            // Returns when the menu closes.
            crate::services::context_menu(&[MenuItem::new("copy", "Copy")], None);
            self.closed.set(true);
        }
        false
    }
    fn title(&self) -> &str {
        "Onbit menu test"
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
        ui
    }
}

unsafe fn pump(milliseconds: u64) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(milliseconds);
    while std::time::Instant::now() < end {
        while gtk_events_pending() != 0 {
            gtk_main_iteration();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Queue a right button press (4) or release (7) over the window.
unsafe fn button(window: Ptr, kind: i32, time: u32) {
    let target = pointer::gtk_widget_get_window(window);
    let (mut x, mut y) = (0, 0);
    gdk_window_get_origin(target, &mut x, &mut y);
    let raw = gdk_event_new(kind);
    let event = raw.cast::<ButtonEvent>();
    (*event).window = g_object_ref(target);
    (*event).send_event = 1;
    (*event).time = time;
    (*event).x = 100.;
    (*event).y = 100.;
    (*event).x_root = f64::from(x) + 100.;
    (*event).y_root = f64::from(y) + 100.;
    (*event).button = 3;
    (*event).state = if kind == 7 { 1 << 10 } else { 0 };
    let seat = gdk_display_get_default_seat(gdk_display_get_default());
    gdk_event_set_device(raw, gdk_seat_get_pointer(seat));
    gdk_event_put(raw);
    gdk_event_free(raw);
}

struct Probe {
    window: Ptr,
    open: Cell<Option<bool>>,
}

unsafe extern "C" fn release(data: Ptr) -> i32 {
    button((*data.cast::<Probe>()).window, 7, 1080);
    0
}

unsafe extern "C" fn inspect(data: Ptr) -> i32 {
    let grab = gtk_grab_get_current();
    (*data.cast::<Probe>()).open.set(Some(!grab.is_null()));
    if !grab.is_null() {
        gtk_menu_shell_deactivate(grab);
    }
    0
}

#[test]
#[ignore = "shows a window"]
fn a_menu_opened_by_a_press_survives_the_release() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
        pointer::install();
        let pressed = Rc::new(Cell::new(false));
        let closed = Rc::new(Cell::new(false));
        let model = Model {
            pressed: pressed.clone(),
            closed: closed.clone(),
        };
        let window = insert_window(Box::new(model), true);
        pump(800);
        let probe = Probe {
            window,
            open: Cell::new(None),
        };
        let data = std::ptr::from_ref(&probe).cast_mut().cast();
        g_timeout_add(80, release, data);
        g_timeout_add(500, inspect, data);
        button(window, 4, 1000);
        pump(1500);
        assert!(pressed.get(), "the press reached the application");
        assert_eq!(probe.open.get(), Some(true), "open after the release");
        assert!(closed.get());
        gtk_widget_destroy(window);
        pump(200);
    });
}
