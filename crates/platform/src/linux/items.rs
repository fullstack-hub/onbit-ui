//! Vector icons, item opacity and indeterminate progress bars.
use super::*;
use std::ffi::c_void;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_set_opacity(widget: Ptr, opacity: f64);
    fn gtk_widget_get_scale_factor(widget: Ptr) -> i32;
    fn gtk_image_set_from_surface(image: Ptr, surface: Ptr);
    pub(super) fn gtk_progress_bar_pulse(bar: Ptr);
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_cairo_surface_create_from_pixbuf(pixbuf: Ptr, scale: i32, window: Ptr) -> Ptr;
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_surface_destroy(surface: Ptr);
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_bytes_new(data: *const c_void, size: usize) -> Ptr;
    fn g_bytes_unref(bytes: Ptr);
    fn g_source_remove(id: u32) -> i32;
}
#[link(name = "gdk_pixbuf-2.0")]
unsafe extern "C" {
    fn gdk_pixbuf_new_from_bytes(
        bytes: Ptr,
        colorspace: i32,
        has_alpha: i32,
        bits: i32,
        width: i32,
        height: i32,
        rowstride: i32,
    ) -> Ptr;
}

/// Draw an application icon at the window's scale factor. The icon cache asks
/// for a render when the factor changes.
pub(super) unsafe fn vector_icon(image: Ptr, icon: VectorIcon, style: Style, rect: [i32; 4]) {
    icons::forget(image);
    let scale = gtk_widget_get_scale_factor(image).max(1);
    let [_, _, w, h] = rect;
    let Some(raster) = crate::vector::raster(icon, w * scale, h * scale, style.rgb()) else {
        gtk_image_set_from_surface(image, null_mut());
        return;
    };
    let (width, height) = raster.dimensions();
    let (width, height) = (width as i32, height as i32);
    let data = raster.rgba();
    let bytes = g_bytes_new(data.as_ptr().cast(), data.len());
    let pixbuf = gdk_pixbuf_new_from_bytes(bytes, 0, 1, 8, width, height, width * 4);
    g_bytes_unref(bytes);
    if pixbuf.is_null() {
        return;
    }
    let surface = gdk_cairo_surface_create_from_pixbuf(pixbuf, scale, null_mut());
    g_object_unref(pixbuf);
    if !surface.is_null() {
        gtk_image_set_from_surface(image, surface);
        cairo_surface_destroy(surface);
    }
}

pub(super) unsafe fn fade(widget: Ptr, opacity: f64) {
    gtk_widget_set_opacity(widget, opacity);
}

/// Pulse the indeterminate bars of a shown window while motion is allowed. One
/// timer per window exists only then; a bar stands still without it.
pub(super) unsafe fn animate_progress(host: &mut Host) {
    let busy = host
        .ui
        .items
        .iter()
        .any(|item| item.kind == Kind::IndeterminateProgress);
    let run = busy && events::surface_state(host.window).0 && !frames::reduced_motion(host.window);
    if run && host.pulse == 0 {
        host.pulse = g_timeout_add(100, pulse, WINDOWS.with(Windows::current).0 as Ptr);
    } else if !run {
        stop(host);
    }
}

pub(super) unsafe fn stop(host: &mut Host) {
    let id = std::mem::take(&mut host.pulse);
    if id != 0 {
        g_source_remove(id);
    }
}

unsafe extern "C" fn pulse(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            // Busy inside a nested loop: try again at the next step.
            let Ok(slot) = slot.try_borrow() else {
                return 1;
            };
            let Some(host) = slot.as_ref() else { return 0 };
            for (item, &bar) in host.ui.items.iter().zip(&host.widgets) {
                if item.kind == Kind::IndeterminateProgress {
                    gtk_progress_bar_pulse(bar);
                }
            }
            1
        })
    })
    // A window that is gone ends its timer.
    .unwrap_or(0)
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::surface_order::with_host;
    use super::*;
    use onbit_core::VectorPath;

    const ICON: VectorIcon = VectorIcon {
        view_box: [0., 0., 24., 24.],
        paths: &[VectorPath::fill("M4 4h16v16H4z")],
    };

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_widget_get_opacity(widget: Ptr) -> f64;
        fn gtk_widget_show_all(widget: Ptr);
        fn gtk_widget_hide(widget: Ptr);
        fn gtk_widget_destroy(widget: Ptr);
        fn gtk_image_get_storage_type(image: Ptr) -> i32;
        fn gtk_main_iteration_do(blocking: i32) -> i32;
    }

    struct Model;
    impl Application for Model {
        fn title(&self) -> &str {
            "Test"
        }
        fn size(&self) -> (i32, i32) {
            (240, 80)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.icon([0, 0, 24, 24], ICON, Style::Accent);
            ui.opacity(0.5, |ui| ui.indeterminate_progress([0, 40, 200, 16]));
            ui
        }
    }

    unsafe fn pulses(window: Ptr, expected: bool) {
        for _ in 0..200 {
            let mut running = false;
            with_host(window, |h| running = h.pulse != 0);
            if running == expected {
                return;
            }
            gtk_main_iteration_do(0);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("pulse timer running: expected {expected}");
    }

    /// Run by the test that owns the GTK thread.
    pub(in super::super) unsafe fn vector_icon_opacity_and_busy_bar() {
        let window = insert_window(Box::new(Model), false);
        pulses(window, false);
        let mut reduced = false;
        with_host(window, |h| {
            const GTK_IMAGE_SURFACE: i32 = 7;
            assert_eq!(gtk_image_get_storage_type(h.widgets[0]), GTK_IMAGE_SURFACE);
            assert_eq!(gtk_widget_get_opacity(h.widgets[0]), 1.);
            assert!((gtk_widget_get_opacity(h.widgets[1]) - 0.5).abs() < 0.01);
            reduced = frames::reduced_motion(h.window);
        });
        gtk_widget_show_all(window);
        pulses(window, !reduced);
        gtk_widget_hide(window);
        pulses(window, false);
        gtk_widget_destroy(window);
    }
}
