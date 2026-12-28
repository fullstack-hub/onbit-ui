use super::{Ptr, g_object_unref, gtk_widget_get_accessible};
use onbit_core::media::Raster;
use std::ffi::c_void;

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_bytes_new(data: *const c_void, size: usize) -> Ptr;
    fn g_bytes_unref(bytes: Ptr);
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
    fn gdk_pixbuf_scale_simple(pixbuf: Ptr, width: i32, height: i32, interpolation: i32) -> Ptr;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_image_new_from_surface(surface: Ptr) -> Ptr;
    fn gtk_widget_get_allocated_width(widget: Ptr) -> i32;
    fn gtk_widget_get_allocated_height(widget: Ptr) -> i32;
    #[cfg(feature = "diagnostics")]
    pub(super) fn gtk_image_get_storage_type(image: Ptr) -> i32;
}

#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_role_for_name(name: *const std::ffi::c_char) -> i32;
    fn atk_object_set_role(object: Ptr, role: i32);
}

pub(super) unsafe fn create(raster: &Raster) -> Ptr {
    let widget = image(raster);
    if raster.is_decoration() {
        let accessible = gtk_widget_get_accessible(widget);
        if !accessible.is_null() {
            // ATK's role for an object that screen readers are to ignore.
            atk_object_set_role(accessible, atk_role_for_name(c"redundant object".as_ptr()));
        }
    }
    widget
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_cairo_surface_create_from_pixbuf(pixbuf: Ptr, scale: i32, window: Ptr) -> Ptr;
}

#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_surface_destroy(surface: Ptr);
    fn cairo_image_surface_get_width(surface: Ptr) -> i32;
    fn cairo_image_surface_get_height(surface: Ptr) -> i32;
    fn cairo_scale(cr: Ptr, x: f64, y: f64);
    fn cairo_set_source_surface(cr: Ptr, surface: Ptr, x: f64, y: f64);
    fn cairo_get_source(cr: Ptr) -> Ptr;
    fn cairo_pattern_set_extend(pattern: Ptr, extend: i32);
    fn cairo_paint(cr: Ptr);
}

// Keep the source at its original resolution. The overlay allocates the fitted
// rectangle, so resizing only changes the transform used to paint the image.
unsafe extern "C" fn draw(widget: Ptr, cr: Ptr, source: Ptr) -> i32 {
    let w = gtk_widget_get_allocated_width(widget);
    let h = gtk_widget_get_allocated_height(widget);
    let width = cairo_image_surface_get_width(source);
    let height = cairo_image_surface_get_height(source);
    if width > 0 && height > 0 && w > 0 && h > 0 {
        cairo_scale(cr, w as f64 / width as f64, h as f64 / height as f64);
        cairo_set_source_surface(cr, source, 0., 0.);
        cairo_pattern_set_extend(cairo_get_source(cr), 3); // CAIRO_EXTEND_PAD
        cairo_paint(cr);
    }
    1
}

const SOURCE: &std::ffi::CStr = c"onbit-raster-surface";

unsafe fn image(raster: &Raster) -> Ptr {
    let (w, h) = raster.dimensions();
    let pixbuf = scaled_pixbuf(raster, w as i32, h as i32);
    if pixbuf.is_null() {
        return gtk_image_new_from_surface(std::ptr::null_mut());
    }
    let source = gdk_cairo_surface_create_from_pixbuf(pixbuf, 1, std::ptr::null_mut());
    g_object_unref(pixbuf);
    let widget = gtk_image_new_from_surface(source);
    if !source.is_null() {
        super::g_object_set_data_full(widget, SOURCE.as_ptr(), source, cairo_surface_destroy);
        super::g_signal_connect_data(
            widget,
            c"draw".as_ptr(),
            draw as *const c_void,
            source,
            std::ptr::null_mut(),
            0,
        );
    }
    widget
}

/// Returns an owned pixbuf. The GBytes copy keeps the raster data alive.
pub(super) unsafe fn scaled_pixbuf(raster: &Raster, w: i32, h: i32) -> Ptr {
    let (width, height) = raster.dimensions();
    let (width, height) = (width as i32, height as i32);
    let data = raster.rgba();
    let bytes = g_bytes_new(data.as_ptr().cast(), data.len());
    let pixbuf = gdk_pixbuf_new_from_bytes(bytes, 0, 1, 8, width, height, width * 4);
    g_bytes_unref(bytes);
    if pixbuf.is_null() || (width, height) == (w, h) {
        return pixbuf;
    }
    let scaled = gdk_pixbuf_scale_simple(pixbuf, w, h, 2); // GDK_INTERP_BILINEAR
    g_object_unref(pixbuf);
    scaled
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn resizing_keeps_the_image_widget_and_surface() {
        use super::super::{
            RECT_KEY, g_object_get_data, gtk_init, gtk_widget_destroy, insert_window,
            surface_order::with_host,
        };
        use std::{cell::Cell, ptr::null_mut, rc::Rc};
        super::super::gtk_test(|| unsafe {
            gtk_init(null_mut(), null_mut());
            let size = Rc::new(Cell::new(20));
            let raster = Raster::from_rgb(1, 1, vec![0x123456]).unwrap();
            let model = crate::image_test::Picture(size.clone(), raster);
            let window = insert_window(Box::new(model), false);
            with_host(window, |host| {
                let widget = host.widgets[0];
                let source = g_object_get_data(widget, SOURCE.as_ptr());
                assert!(!source.is_null());
                let created = host.created;
                for n in [80, 16, 120, 20] {
                    size.set(n);
                    host.render();
                    assert_eq!(host.created - created, 0);
                    assert_eq!(host.widgets[0], widget);
                    assert_eq!(g_object_get_data(widget, SOURCE.as_ptr()), source);
                    assert_eq!(
                        *g_object_get_data(widget, RECT_KEY.as_ptr()).cast::<[i32; 4]>(),
                        [n; 4]
                    );
                }
            });
            gtk_widget_destroy(window);
        });
    }

    #[test]
    fn decorations_are_marked_for_screen_readers_to_ignore() {
        #[link(name = "gtk-3")]
        unsafe extern "C" {
            fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
            fn gtk_widget_destroy(widget: Ptr);
            fn g_object_ref_sink(object: Ptr) -> Ptr;
        }
        #[link(name = "atk-1.0")]
        unsafe extern "C" {
            fn atk_object_get_role(object: Ptr) -> i32;
            fn atk_role_get_name(role: i32) -> *const std::ffi::c_char;
        }
        super::super::gtk_test(|| unsafe {
            let none = std::ptr::null_mut();
            assert_ne!(gtk_init_check(none, none), 0, "no display");
            let mut ui = onbit_core::Ui::default();
            ui.dashed_border([0, 0, 40, 20], onbit_core::Fill::Line, 0, 1);
            let onbit_core::Kind::Image(raster) = &ui.items[0].kind else {
                panic!("a dashed border is drawn with images");
            };
            let widget = create(raster);
            g_object_ref_sink(widget);
            let role = atk_object_get_role(gtk_widget_get_accessible(widget));
            let name = CStr::from_ptr(atk_role_get_name(role));
            assert_eq!(name, c"redundant object");
            gtk_widget_destroy(widget);
            g_object_unref(widget);
        });
    }
}
