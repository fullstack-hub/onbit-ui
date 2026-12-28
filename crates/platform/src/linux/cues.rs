//! Focus edges show while the keyboard moves the focus, not after a press of a
//! pointer. GTK keeps that in the window for its outlines. The colors of a look
//! follow it through a class of the window. Text inputs always show their edge.
use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_window_set_focus_visible(window: Ptr, visible: i32);
    fn gtk_window_get_focus_visible(window: Ptr) -> i32;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_keyval(event: Ptr, keyval: *mut u32) -> i32;
    fn gdk_event_get_event_type(event: Ptr) -> i32;
}

/// Set on a window while its focus edges are hidden.
const POINTER: &std::ffi::CStr = c"onbit-pointer";

/// The start of a selector for a focus edge.
pub(super) const KEYBOARD: &str = "window:not(.onbit-pointer) ";

pub(super) unsafe fn watch(window: Ptr) {
    g_signal_connect_data(
        window,
        c"notify::focus-visible".as_ptr(),
        changed as *const std::ffi::c_void,
        null_mut(),
        null_mut(),
        0,
    );
}

unsafe extern "C" fn changed(window: Ptr, _: Ptr, _: Ptr) {
    let context = gtk_widget_get_style_context(window);
    if gtk_window_get_focus_visible(window) != 0 {
        gtk_style_context_remove_class(context, POINTER.as_ptr());
    } else {
        gtk_style_context_add_class(context, POINTER.as_ptr());
    }
}

/// Tab, the arrows, Space, Return and Escape move or use the focus.
fn moves(keyval: u32) -> bool {
    matches!(
        keyval,
        0xff09 | 0xfe20 | 0xff51..=0xff54 | 0x20 | 0xff0d | 0xff8d | 0xff1b
    )
}

/// Before an event of `window` reaches anything.
pub(super) unsafe fn event(window: Ptr, event: Ptr) {
    match gdk_event_get_event_type(event) {
        // GDK_BUTTON_PRESS and GDK_TOUCH_BEGIN
        4 | 37 => gtk_window_set_focus_visible(window, 0),
        // GDK_KEY_PRESS
        8 => {
            let mut keyval = 0;
            if gdk_event_get_keyval(event, &mut keyval) != 0 && moves(keyval) {
                gtk_window_set_focus_visible(window, 1);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_window_new(kind: i32) -> Ptr;
        fn gtk_button_new_with_label(label: *const std::ffi::c_char) -> Ptr;
        fn gtk_container_add(container: Ptr, widget: Ptr);
        fn gtk_widget_destroy(widget: Ptr);
        fn gtk_widget_set_state_flags(widget: Ptr, flags: i32, clear: i32);
        fn gtk_widget_get_state_flags(widget: Ptr) -> u32;
        fn gtk_style_context_get_border_color(context: Ptr, state: u32, color: *mut [f64; 4]);
    }
    #[link(name = "gdk-3")]
    unsafe extern "C" {
        fn gdk_event_new(kind: i32) -> Ptr;
        fn gdk_event_free(event: Ptr);
    }

    #[test]
    fn a_press_hides_the_edge_of_a_focused_button_and_a_key_shows_it() {
        gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            let window = gtk_window_new(0);
            watch(window);
            let button = gtk_button_new_with_label(c"Close".as_ptr());
            gtk_container_add(window, button);
            let css = format!(
                "button {{ border: 1px solid #000000; }} {KEYBOARD}button:focus {{ border-color: #ff0000; }}"
            );
            let provider = css_provider(&css);
            let context = gtk_widget_get_style_context(button);
            gtk_style_context_add_provider(context, provider, 600);
            // GTK_STATE_FLAG_FOCUSED
            gtk_widget_set_state_flags(button, 1 << 5, 0);
            let edge = || {
                let mut color = [0.; 4];
                gtk_style_context_get_border_color(
                    context,
                    gtk_widget_get_state_flags(button),
                    &mut color,
                );
                color[0]
            };
            let send = |kind| {
                let press = gdk_event_new(kind);
                event(window, press);
                gdk_event_free(press);
            };
            assert_eq!(edge(), 1., "focus that no pointer moved shows");
            send(4);
            assert_eq!(edge(), 0.);
            // A key event without a key does not show it either.
            send(8);
            assert_eq!(edge(), 0.);
            gtk_window_set_focus_visible(window, 1);
            assert_eq!(edge(), 1.);
            assert!(moves(0xff09) && moves(0x20) && !moves(u32::from('a')));
            g_object_unref(provider);
            gtk_widget_destroy(window);
        });
    }
}
