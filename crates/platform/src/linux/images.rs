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
    fn gtk_image_new_from_pixbuf(pixbuf: Ptr) -> Ptr;
    #[cfg(feature = "diagnostics")]
    pub(super) fn gtk_image_get_storage_type(image: Ptr) -> i32;
}

#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_role_for_name(name: *const std::ffi::c_char) -> i32;
    fn atk_object_set_role(object: Ptr, role: i32);
}

pub(super) unsafe fn create(raster: &Raster, w: i32, h: i32) -> Ptr {
    let widget = image(raster, w, h);
    if raster.is_decoration() {
        let accessible = gtk_widget_get_accessible(widget);
        if !accessible.is_null() {
            // ATK's role for an object that screen readers are to ignore.
            atk_object_set_role(accessible, atk_role_for_name(c"redundant object".as_ptr()));
        }
    }
    widget
}

unsafe fn image(raster: &Raster, w: i32, h: i32) -> Ptr {
    let pixbuf = scaled_pixbuf(raster, w, h);
    let widget = gtk_image_new_from_pixbuf(pixbuf);
    if !pixbuf.is_null() {
        g_object_unref(pixbuf);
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
            let widget = create(raster, 40, 1);
            g_object_ref_sink(widget);
            let role = atk_object_get_role(gtk_widget_get_accessible(widget));
            let name = CStr::from_ptr(atk_role_get_name(role));
            assert_eq!(name, c"redundant object");
            gtk_widget_destroy(widget);
            g_object_unref(widget);
        });
    }
}
