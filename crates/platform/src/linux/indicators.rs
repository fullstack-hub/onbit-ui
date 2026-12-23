//! GtkOverlay destroys the GDK window of a child before it unrealizes the
//! child. A scrolled window in it, still realized, then fades its overlay scroll
//! bars on a destroyed window: GTK 3 finds the bar hidden on every step and
//! adds another timer each time, keeping only the last one. The others stay and
//! later read the freed scrolled window. Turning the overlay bars off first
//! removes their timers and position handlers while the windows exist.
use super::*;
use std::ffi::c_void;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_scrolled_window_get_type() -> usize;
    fn gtk_scrolled_window_set_overlay_scrolling(view: Ptr, overlay: i32);
    fn gtk_container_get_type() -> usize;
    fn gtk_container_forall(container: Ptr, callback: unsafe extern "C" fn(Ptr, Ptr), data: Ptr);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
}

unsafe extern "C" fn visit(widget: Ptr, _: *mut c_void) {
    disarm(widget);
}

/// Call while `widget` and the widgets in it are still realized.
pub(super) unsafe fn disarm(widget: Ptr) {
    if g_type_check_instance_is_a(widget, gtk_scrolled_window_get_type()) != 0 {
        gtk_scrolled_window_set_overlay_scrolling(widget, 0);
    }
    if g_type_check_instance_is_a(widget, gtk_container_get_type()) != 0 {
        gtk_container_forall(widget, visit, null_mut());
    }
}

/// Destroy a widget that may hold scrolled windows.
pub(super) unsafe fn destroy(widget: Ptr) {
    disarm(widget);
    gtk_widget_destroy(widget);
}
