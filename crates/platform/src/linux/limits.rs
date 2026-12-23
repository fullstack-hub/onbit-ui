//! Size limits of the window. A window that cannot be resized takes the size
//! request of its content, so the request follows the size it has.
use super::{menu, *};

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_idle_add_full(
        priority: i32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;
}

#[repr(C)]
#[derive(Default)]
struct Geometry {
    min: [i32; 2],
    max: [i32; 2],
    base: [i32; 2],
    increment: [i32; 2],
    aspect: [f64; 2],
    gravity: i32,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_window_get_size(window: Ptr, width: *mut i32, height: *mut i32);
    fn gtk_window_get_resizable(window: Ptr) -> i32;
    fn gtk_window_resize(window: Ptr, width: i32, height: i32);
    fn gtk_window_set_geometry_hints(
        window: Ptr,
        widget: Ptr,
        geometry: *const Geometry,
        mask: u32,
    );
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_window_get_state(window: Ptr) -> u32;
}

/// GDK_HINT_MIN_SIZE
const MIN_SIZE: u32 = 2;
/// GDK_WINDOW_STATE_MAXIMIZED and GDK_WINDOW_STATE_FULLSCREEN
const LARGE: u32 = 1 << 2 | 1 << 4;

pub(super) unsafe fn schedule() {
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    g_idle_add_full(100, apply_later, id, None);
}

unsafe extern "C" fn apply_later(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        let window = HOST.with(|slot| {
            let slot = slot.try_borrow().ok()?;
            Some(slot.as_ref().map(|host| (host.window, host.scroller)))
        });
        match window {
            Some(Some((window, scroller))) => apply(window, scroller),
            Some(None) => {}
            None => {
                g_timeout_add(16, apply_later, data);
            }
        }
    });
    0
}

unsafe fn size(window: Ptr) -> (i32, i32) {
    let (mut width, mut height) = (0, 0);
    gtk_window_get_size(window, &mut width, &mut height);
    (width, height)
}

/// Make a fixed window resizable for a moment, as for fullscreen.
pub(super) unsafe fn unlock(window: Ptr, scroller: Ptr) {
    if gtk_window_get_resizable(window) == 0 {
        let (width, height) = size(window);
        gtk_widget_set_size_request(scroller, -1, -1);
        gtk_window_set_resizable(window, 1);
        gtk_window_resize(window, width, height);
    }
}

/// Resize a fixed window. False for a resizable one.
pub(super) unsafe fn resize_fixed(window: Ptr, width: i32, height: i32) -> bool {
    let fixed = gtk_window_get_resizable(window) == 0;
    if fixed {
        let scroller = chrome::content_widget(window);
        gtk_widget_set_size_request(scroller, width, height - menu::height(window));
    }
    fixed
}

pub(super) unsafe fn apply(window: Ptr, scroller: Ptr) {
    let Some(limits) = crate::limits::current() else {
        return;
    };
    let surface = pointer::gtk_widget_get_window(window);
    let large = !surface.is_null() && gdk_window_get_state(surface) & LARGE != 0;
    // The menu bar is inside the window, above the content.
    let bar = menu::height(window);
    let min = limits.min_size.map(|(w, h)| (w, h + bar));
    let (width, height) = size(window);
    let grown = min.map_or((width, height), |(w, h)| (width.max(w), height.max(h)));
    if !limits.resizable && !large {
        gtk_window_set_geometry_hints(window, null_mut(), std::ptr::null(), 0);
        gtk_widget_set_size_request(scroller, grown.0, grown.1 - bar);
        gtk_window_set_resizable(window, 0);
        return;
    }
    unlock(window, scroller);
    let geometry = Geometry {
        min: min.map_or([0; 2], |(w, h)| [w, h]),
        ..Default::default()
    };
    let mask = if min.is_some() { MIN_SIZE } else { 0 };
    gtk_window_set_geometry_hints(window, null_mut(), &geometry, mask);
    if !large && grown != (width, height) {
        gtk_window_resize(window, grown.0, grown.1);
    }
}
