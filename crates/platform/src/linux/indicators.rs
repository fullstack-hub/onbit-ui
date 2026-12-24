//! GtkOverlay destroys the GDK window of a child before it unrealizes the
//! child. A scrolled window in it, still realized, then fades its overlay scroll
//! bars on a destroyed window: GTK 3 finds the bar hidden on every step and
//! adds another timer each time, keeping only the last one. The others stay and
//! later read the freed scrolled window. Turning the overlay bars off first
//! removes their timers and position handlers while the windows exist.
//!
//! GTK also shows its bars whenever the pointer moves over the content, and keeps
//! them where the system prefers visible bars. A class hides the thumb unless the
//! content moved a moment ago.
use super::*;
use crate::bars::HIDE_MS;
use std::ffi::c_void;

/// On a scroll bar whose content rests.
pub(super) const IDLE: &str = "onbit-idle";
const RUNNING: &CStr = c"onbit-scrolled";
const STEP_MS: u32 = 100;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_scrolled_window_get_type() -> usize;
    fn gtk_scrolled_window_set_overlay_scrolling(view: Ptr, overlay: i32);
    fn gtk_scrolled_window_get_hadjustment(view: Ptr) -> Ptr;
    fn gtk_scrolled_window_get_vadjustment(view: Ptr) -> Ptr;
    fn gtk_scrolled_window_get_hscrollbar(view: Ptr) -> Ptr;
    fn gtk_scrolled_window_get_vscrollbar(view: Ptr) -> Ptr;
    fn gtk_style_context_has_class(context: Ptr, name: Str) -> i32;
    fn gtk_scrollbar_get_type() -> usize;
    fn gtk_get_event_widget(event: Ptr) -> Ptr;
    fn gtk_container_get_type() -> usize;
    fn gtk_container_forall(container: Ptr, callback: unsafe extern "C" fn(Ptr, Ptr), data: Ptr);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_connect_object(
        instance: Ptr,
        signal: Str,
        handler: *const c_void,
        object: Ptr,
        flags: u32,
    ) -> usize;
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_timeout_add_full(
        priority: i32,
        interval: u32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;
}

/// Show the thumbs of a new scrolled window only while its content moves.
pub(super) unsafe fn watch(view: Ptr) {
    let idle = c(IDLE);
    for (bar, adjustment) in [
        (
            gtk_scrolled_window_get_hscrollbar(view),
            gtk_scrolled_window_get_hadjustment(view),
        ),
        (
            gtk_scrolled_window_get_vscrollbar(view),
            gtk_scrolled_window_get_vadjustment(view),
        ),
    ] {
        gtk_style_context_add_class(gtk_widget_get_style_context(bar), idle.as_ptr());
        // The adjustment may outlive the bar.
        g_signal_connect_object(
            adjustment,
            c"value-changed".as_ptr(),
            scrolled as *const c_void,
            bar,
            0,
        );
    }
}

/// Whether an event is on a scroll bar whose thumb shows.
pub(super) unsafe fn takes(event: Ptr) -> bool {
    shows(gtk_get_event_widget(event))
}

unsafe fn shows(widget: Ptr) -> bool {
    !widget.is_null()
        && g_type_check_instance_is_a(widget, gtk_scrollbar_get_type()) != 0
        && gtk_style_context_has_class(gtk_widget_get_style_context(widget), c(IDLE).as_ptr()) == 0
}

/// `RUNNING` counts the steps that are left, plus one while the timer lives.
unsafe extern "C" fn scrolled(_: Ptr, bar: Ptr) {
    let alive = !g_object_get_data(bar, RUNNING.as_ptr()).is_null();
    let steps = HIDE_MS.div_ceil(STEP_MS) as usize + 1;
    g_object_set_data(bar, RUNNING.as_ptr(), steps as Ptr);
    if !alive {
        let idle = c(IDLE);
        gtk_style_context_remove_class(gtk_widget_get_style_context(bar), idle.as_ptr());
        g_object_ref(bar);
        g_timeout_add_full(0, STEP_MS, rest, bar, Some(g_object_unref));
    }
}

unsafe extern "C" fn rest(bar: Ptr) -> i32 {
    let context = gtk_widget_get_style_context(bar);
    // GTK marks a bar with the pointer near it, and one that is dragged.
    let used = [c"hovering", c"dragging"]
        .iter()
        .any(|class| gtk_style_context_has_class(context, class.as_ptr()) != 0);
    let left = g_object_get_data(bar, RUNNING.as_ptr()) as usize;
    if used {
        return 1;
    }
    let left = left.saturating_sub(1);
    let ends = left <= 1;
    let left = if ends { 0 } else { left };
    g_object_set_data(bar, RUNNING.as_ptr(), left as Ptr);
    if ends {
        gtk_style_context_add_class(context, c(IDLE).as_ptr());
    }
    i32::from(!ends)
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

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_adjustment_configure(
            adjustment: Ptr,
            value: f64,
            lower: f64,
            upper: f64,
            step: f64,
            page_step: f64,
            page: f64,
        );
        fn gtk_adjustment_set_value(adjustment: Ptr, value: f64);
    }
    #[link(name = "gobject-2.0")]
    unsafe extern "C" {
        fn g_object_ref_sink(object: Ptr) -> Ptr;
    }

    /// Run by the GTK test that owns the thread.
    pub(crate) unsafe fn thumbs_show_only_while_the_content_moves() {
        let view = g_object_ref_sink(gtk_scrolled_window_new(null_mut(), null_mut()));
        watch(view);
        let bar = gtk_scrolled_window_get_vscrollbar(view);
        let other = gtk_scrolled_window_get_hscrollbar(view);
        let class = c(IDLE);
        let idle = |bar| {
            gtk_style_context_has_class(gtk_widget_get_style_context(bar), class.as_ptr()) != 0
        };
        assert!(idle(bar) && idle(other), "out of sight until used");
        assert!(
            !shows(bar),
            "a hidden thumb leaves the press to the application"
        );
        assert!(!shows(view) && !shows(null_mut()));
        let adjustment = gtk_scrolled_window_get_vadjustment(view);
        gtk_adjustment_configure(adjustment, 0., 0., 400., 10., 90., 100.);
        gtk_adjustment_set_value(adjustment, 50.);
        assert!(!idle(bar));
        assert!(shows(bar), "a visible thumb takes the press");
        assert!(idle(other), "the other direction did not move");
        let steps = HIDE_MS.div_ceil(STEP_MS);
        for _ in 1..steps {
            assert_eq!(rest(bar), 1);
        }
        gtk_adjustment_set_value(adjustment, 60.);
        for _ in 1..steps {
            assert_eq!(rest(bar), 1, "every movement starts the wait again");
        }
        assert!(!idle(bar));
        let hovering = c"hovering".as_ptr();
        gtk_style_context_add_class(gtk_widget_get_style_context(bar), hovering);
        assert_eq!(rest(bar), 1);
        assert_eq!(rest(bar), 1, "stays under the pointer");
        gtk_style_context_remove_class(gtk_widget_get_style_context(bar), hovering);
        assert_eq!(rest(bar), 0);
        assert!(idle(bar));
        gtk_widget_destroy(view);
        g_object_unref(view);
    }
}
