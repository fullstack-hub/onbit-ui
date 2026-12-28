//! Removing a scroll area while its overlay bars are in use leaves no GTK
//! timer behind.
use super::*;
use std::{cell::Cell, rc::Rc};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration() -> i32;
    fn gtk_window_set_focus(window: Ptr, widget: Ptr);
    fn gtk_scrolled_window_get_vadjustment(view: Ptr) -> Ptr;
    fn gtk_adjustment_set_value(adjustment: Ptr, value: f64);
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_new(kind: i32) -> Ptr;
    fn gdk_event_put(event: Ptr);
    fn gdk_event_free(event: Ptr);
    fn gdk_event_set_device(event: Ptr, device: Ptr);
    fn gdk_event_set_source_device(event: Ptr, device: Ptr);
    fn gdk_display_get_default() -> Ptr;
    fn gdk_display_get_default_seat(display: Ptr) -> Ptr;
    fn gdk_seat_get_pointer(seat: Ptr) -> Ptr;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_log_set_default_handler(
        handler: unsafe extern "C" fn(*const std::ffi::c_char, i32, *const std::ffi::c_char, Ptr),
        data: Ptr,
    ) -> Ptr;
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_main_context_find_source_by_id(context: Ptr, id: u32) -> Ptr;
    fn g_idle_add_full(
        priority: i32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;
    fn g_source_get_name(source: Ptr) -> *const std::ffi::c_char;
    fn g_source_get_ready_time(source: Ptr) -> i64;
    fn g_get_monotonic_time() -> i64;
}

unsafe extern "C" fn never(_: Ptr) -> i32 {
    0
}

/// The unnamed timers of the main loop, as the one of an overlay scroll bar.
unsafe fn sources(stage: &str) -> usize {
    let end = g_idle_add_full(200, never, null_mut(), None);
    let mut live = Vec::new();
    for id in 1..end {
        let source = g_main_context_find_source_by_id(null_mut(), id);
        if !source.is_null() {
            let name = g_source_get_name(source);
            let name = (!name.is_null()).then(|| std::ffi::CStr::from_ptr(name));
            let ready = g_source_get_ready_time(source);
            let soon = (ready > 0).then(|| (ready - g_get_monotonic_time()) / 1000);
            live.push((id, name, soon));
        }
    }
    eprintln!("{stage}: {live:?}");
    live.iter()
        .filter(|(_, name, soon)| name.is_none() && soon.is_some())
        .count()
}

static COMPLAINTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

unsafe extern "C" fn log(
    _: *const std::ffi::c_char,
    level: i32,
    message: *const std::ffi::c_char,
    _: Ptr,
) {
    let message = std::ffi::CStr::from_ptr(message).to_string_lossy();
    eprintln!("LOG {level} {message}");
    // G_LOG_LEVEL_ERROR, CRITICAL and WARNING.
    if level & 0b11100 != 0 {
        COMPLAINTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

#[repr(C)]
struct Motion {
    kind: i32,
    window: Ptr,
    send_event: i8,
    time: u32,
    x: f64,
    y: f64,
    axes: Ptr,
    state: u32,
    is_hint: i16,
    device: Ptr,
    x_root: f64,
    y_root: f64,
}

#[repr(C)]
struct Scroll {
    kind: i32,
    window: Ptr,
    send_event: i8,
    time: u32,
    x: f64,
    y: f64,
    state: u32,
    direction: i32,
    device: Ptr,
    x_root: f64,
    y_root: f64,
    delta_x: f64,
    delta_y: f64,
}

struct Model(Rc<Cell<bool>>);
impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn title(&self) -> &str {
        "Onbit indicator test"
    }
    fn size(&self) -> (i32, i32) {
        (320, 300)
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        ui.panel([0, 0, 320, 300], Fill::Card, 0);
        if self.0.get() {
            ui.text_area([0, 210, 200, 80], "Notes", "notes");
            let axes = onbit_core::ScrollAxes::Vertical;
            ui.scroll_area([0, 0, 200, 200], "list", axes, [0, 800], |ui, _| {
                for row in 0..20 {
                    let id = Action::none().id(format!("row-{row}"));
                    ui.button([0, row * 40, 120, 40], "Row", id, Button::Normal);
                }
            });
        }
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

unsafe fn put<T>(kind: i32, widget: Ptr, fill: impl FnOnce(&mut T, Ptr)) {
    let raw = gdk_event_new(kind);
    let device = gdk_seat_get_pointer(gdk_display_get_default_seat(gdk_display_get_default()));
    let target = pointer::gtk_widget_get_window(widget);
    fill(&mut *raw.cast::<T>(), g_object_ref(target));
    gdk_event_set_device(raw, device);
    gdk_event_set_source_device(raw, device);
    gdk_event_put(raw);
    gdk_event_free(raw);
}

unsafe fn use_bars(view: Ptr, x: f64) {
    put::<Motion>(3, view, |e, window| {
        e.window = window;
        e.send_event = 1;
        e.x = x;
        e.y = 100.;
    });
    put::<Scroll>(31, view, |e, window| {
        e.window = window;
        e.send_event = 1;
        e.x = x;
        e.y = 100.;
        e.direction = 1;
    });
    gtk_adjustment_set_value(gtk_scrolled_window_get_vadjustment(view), x);
}

#[test]
#[ignore = "shows a window"]
fn a_removed_area_leaves_no_timer_behind() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
        g_log_set_default_handler(log, null_mut());
        pointer::install();
        let shown = Rc::new(Cell::new(true));
        let window = insert_window(Box::new(Model(shown.clone())), true);
        let id = WINDOWS.with(Windows::root).expect("root window");
        let render = || {
            in_window(id, || {
                HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render())
            });
        };
        let area = || {
            in_window(id, || {
                HOST.with(|slot| {
                    let slot = slot.borrow();
                    let host = slot.as_ref().unwrap();
                    (host.areas[0].view, host.widgets[3])
                })
            })
            .unwrap()
        };
        pump(500);
        sources("start");
        for (round, wait) in [0, 20, 150, 400, 700, 2300].into_iter().enumerate() {
            eprintln!("round {round}");
            shown.set(true);
            render();
            pump(200);
            let (view, button) = area();
            gtk_window_set_focus(window, button);
            use_bars(view, 195. - round as f64);
            pump(wait);
            shown.set(false);
            render();
            pump(1500);
            let left = sources(&format!("removed {round}"));
            assert_eq!(left, 0, "timers after round {round}");
        }
        // The window goes while the bars are in use.
        shown.set(true);
        render();
        pump(200);
        use_bars(area().0, 190.);
        pump(100);
        gtk_widget_destroy(window);
        pump(2000);
        assert_eq!(sources("destroyed"), 0, "timers after the window");
        assert_eq!(COMPLAINTS.load(std::sync::atomic::Ordering::SeqCst), 0);
    });
}
