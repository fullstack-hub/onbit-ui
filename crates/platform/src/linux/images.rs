use super::{Ptr, g_object_unref};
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

pub(super) unsafe fn create(raster: &Raster, w: i32, h: i32) -> Ptr {
    let (width, height) = raster.dimensions();
    let (width, height) = (width as i32, height as i32);
    let data = raster.rgba();
    let bytes = g_bytes_new(data.as_ptr().cast(), data.len());
    let pixbuf = gdk_pixbuf_new_from_bytes(bytes, 0, 1, 8, width, height, width * 4);
    g_bytes_unref(bytes);
    if pixbuf.is_null() {
        return gtk_image_new_from_pixbuf(pixbuf);
    }
    let scaled = if (width, height) == (w, h) {
        pixbuf
    } else {
        gdk_pixbuf_scale_simple(pixbuf, w, h, 2) // GDK_INTERP_BILINEAR
    };
    let widget = gtk_image_new_from_pixbuf(scaled);
    if scaled != pixbuf && !scaled.is_null() {
        g_object_unref(scaled);
    }
    g_object_unref(pixbuf);
    widget
}
