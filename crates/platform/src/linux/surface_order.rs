//! Controls above a native surface must stay visible. The window is offscreen,
//! but GTK needs a display, so run this test inside a desktop session.
use super::*;
use std::cell::Cell;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_offscreen_window_new() -> Ptr;
    fn gtk_offscreen_window_get_surface(window: Ptr) -> Ptr;
    fn gtk_container_remove(container: Ptr, widget: Ptr);
    fn gtk_widget_get_window(widget: Ptr) -> Ptr;
    fn gtk_widget_queue_draw(widget: Ptr);
    fn gtk_widget_translate_coordinates(
        from: Ptr,
        to: Ptr,
        x: i32,
        y: i32,
        left: *mut i32,
        top: *mut i32,
    ) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration_do(blocking: i32) -> i32;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_window_process_updates(window: Ptr, children: i32);
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_usleep(microseconds: std::ffi::c_ulong);
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_image_surface_create(format: i32, width: i32, height: i32) -> Ptr;
    fn cairo_image_surface_get_data(image: Ptr) -> *const u32;
    fn cairo_surface_flush(surface: Ptr);
    fn cairo_surface_destroy(surface: Ptr);
    fn cairo_create(surface: Ptr) -> Ptr;
    fn cairo_destroy(context: Ptr);
    fn cairo_set_source_surface(context: Ptr, surface: Ptr, x: f64, y: f64);
    fn cairo_set_source_rgb(context: Ptr, red: f64, green: f64, blue: f64);
    fn cairo_paint(context: Ptr);
}

pub(super) const SIZE: (i32, i32) = (800, 600);
const MAGENTA: u32 = 0xff00ff;
const GREEN: u32 = 0x00ff00;

thread_local! {
    static PAINT: Cell<u32> = const { Cell::new(MAGENTA) };
    static AREA: Cell<Ptr> = const { Cell::new(null_mut()) };
    static STEP: Cell<Step> = const { Cell::new(Step::Initial) };
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Initial,
    Reordered,
    Hidden,
    Elsewhere,
    Resized,
}

unsafe extern "C" fn draw(_: Ptr, context: Ptr, _: Ptr) -> i32 {
    let color = PAINT.get();
    let part = |shift: u32| f64::from((color >> shift) & 0xff) / 255.;
    unsafe {
        cairo_set_source_rgb(context, part(16), part(8), part(0));
        cairo_paint(context);
    }
    0
}

struct Model;
impl Application for Model {
    fn native_surface(&mut self, _: &str, handle: NativeHandle, event: SurfaceEvent) {
        let NativeHandle::Gtk(area) = handle else {
            panic!("GTK handle")
        };
        match event {
            SurfaceEvent::Created => unsafe {
                AREA.set(area.as_ptr());
                g_signal_connect_data(
                    area.as_ptr(),
                    c"draw".as_ptr(),
                    draw as *const c_void,
                    null_mut(),
                    null_mut(),
                    0,
                );
            },
            SurfaceEvent::Removed => AREA.set(null_mut()),
            _ => {}
        }
    }
    fn title(&self) -> &str {
        "Surface order"
    }
    fn size(&self) -> (i32, i32) {
        SIZE
    }
    fn render(&self) -> Ui {
        let step = STEP.get();
        let mut ui = Ui::default();
        match step {
            Step::Elsewhere => {}
            Step::Hidden => ui.native_surface([0, 0, 0, 0], "screen"),
            Step::Resized => ui.native_surface([0, 0, 780, 580], "screen"),
            _ => ui.native_surface([0, 0, SIZE.0, SIZE.1], "screen"),
        }
        let first = ui.items.len();
        ui.panel([20, 20, 120, 60], Fill::Blue, 8);
        ui.text([160, 20, 160, 32], "Above", Style::Heading);
        ui.icon([340, 20, 24, 24], "house", Style::Accent);
        ui.button(
            [400, 20, 96, 32],
            "Like",
            Action::none().id("like"),
            Button::Primary,
        );
        let _ = ui.field([520, 20, 160, 32], "Search", "query", false);
        ui.check(
            [20, 100, 120, 32],
            "Check",
            Action::none().id("check"),
            true,
        );
        ui.switch(
            [160, 100, 60, 32],
            "Switch",
            Action::none().id("switch"),
            true,
        );
        ui.slider([240, 100, 200, 32], &[0, 50, 100], "slider", 50);
        ui.progress([460, 110, 160, 12], 0.5);
        ui.text_area([20, 160, 200, 80], "Notes", "notes");
        ui.calendar(
            [240, 160, 280, 220],
            "Date",
            "date",
            onbit_core::forms::Date::new(2026, 12, 23).unwrap(),
        );
        if step == Step::Reordered {
            ui.items[first..].reverse();
        }
        ui
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
}

pub(super) unsafe fn with_host<T>(window: Ptr, run: impl FnOnce(&mut Host) -> T) -> T {
    WINDOWS.with(|windows| {
        let id = windows.id_for_native(window as usize).expect("window");
        windows
            .scope(id, || {
                HOST.with(|slot| run(slot.borrow_mut().as_mut().expect("host")))
            })
            .expect("window scope")
    })
}

/// Move the mounted tree into a window that never reaches the screen.
pub(super) unsafe fn open_offscreen(window: Ptr) -> Ptr {
    let offscreen = gtk_offscreen_window_new();
    let content = gtk_bin_get_child(window);
    g_object_ref(content);
    gtk_container_remove(window, content);
    gtk_container_add(offscreen, content);
    g_object_unref(content);
    gtk_widget_show_all(offscreen);
    offscreen
}

/// What the overlay shows after GTK has finished layout and painting.
pub(super) unsafe fn paint(window: Ptr, offscreen: Ptr, stage: &str) -> impl Fn(i32, i32) -> u32 {
    for _ in 0..40 {
        while gtk_events_pending() != 0 {
            gtk_main_iteration_do(0);
        }
        g_usleep(5_000);
    }
    gdk_window_process_updates(gtk_widget_get_window(offscreen), 1);
    let image = cairo_image_surface_create(1, SIZE.0, SIZE.1);
    let context = cairo_create(image);
    let shown = gtk_offscreen_window_get_surface(offscreen);
    assert!(!shown.is_null(), "{stage}: offscreen surface");
    cairo_set_source_surface(context, shown, 0., 0.);
    cairo_paint(context);
    cairo_destroy(context);
    cairo_surface_flush(image);
    let data = cairo_image_surface_get_data(image);
    let pixels = std::slice::from_raw_parts(data, (SIZE.0 * SIZE.1) as usize).to_vec();
    cairo_surface_destroy(image);
    let overlay = with_host(window, |h| h.overlay);
    let (mut left, mut top) = (0, 0);
    assert_ne!(
        gtk_widget_translate_coordinates(overlay, offscreen, 0, 0, &mut left, &mut top),
        0,
        "{stage}: overlay position"
    );
    move |x: i32, y: i32| pixels[((y + top) * SIZE.0 + x + left) as usize] & 0xffffff
}

/// Every control differs from the surface somewhere, and the surface shows its
/// current color where no control is.
unsafe fn check(window: Ptr, offscreen: Ptr, stage: &str) {
    let pixel = paint(window, offscreen, stage);
    let items = with_host(window, |h| {
        h.ui.items
            .iter()
            .map(|item| (item.rect, surface::name(item).is_some(), item.kind.clone()))
            .collect::<Vec<_>>()
    });
    if items.iter().any(|(rect, area, _)| *area && rect[2] > 0) {
        assert_eq!(pixel(700, 500), PAINT.get(), "{stage}: surface paint");
    }
    let hidden: Vec<_> = items
        .iter()
        .filter(|(_, area, _)| !area)
        .filter(|([x, y, w, h], _, _)| {
            (*y..y + h).all(|y| (*x..x + w).all(|x| pixel(x, y) == PAINT.get()))
        })
        .map(|(_, _, kind)| format!("{kind:?}"))
        .collect();
    assert!(hidden.is_empty(), "{stage}: covered controls {hidden:?}");
}

#[test]
fn controls_stay_above_a_native_surface() {
    gtk_test(|| {
        unsafe {
            assert_ne!(
                gtk_init_check(null_mut(), null_mut()),
                0,
                "no display: run this test inside a desktop session"
            );
            let window = insert_window(Box::new(Model), false);
            let offscreen = open_offscreen(window);
            check(window, offscreen, "first view");

            // The application repaints its area without a render.
            PAINT.set(GREEN);
            gtk_widget_queue_draw(AREA.get());
            check(window, offscreen, "area redraw");

            for (step, stage) in [
                (Step::Reordered, "new order"),
                (Step::Hidden, "hidden surface"),
                (Step::Initial, "shown again"),
                (Step::Elsewhere, "other screen"),
                (Step::Initial, "back again"),
                (Step::Resized, "new size"),
            ] {
                STEP.set(step);
                with_host(window, |h| h.render());
                check(window, offscreen, stage);
            }
            gtk_widget_destroy(offscreen);
            gtk_widget_destroy(window);
            // GTK stays on the thread that initialized it.
            scroll::tests::areas_scroll_in_place();
            super::looks::tests::looks_reach_the_widgets();
            super::items::tests::vector_icon_opacity_and_busy_bar();
            super::rows::tests::long_lists_mount_the_rows_in_view();
            super::focus::tests::focus_tooltips_and_limits_reach_the_widgets();
            super::states::tests::states_reach_the_widgets();
            super::indicators::tests::thumbs_show_only_while_the_content_moves();
            super::reconcile::tests::editors_stay_while_their_place_changes();
            super::screen_gaps::tests::gaps_reach_the_widgets();
        }
    });
}
