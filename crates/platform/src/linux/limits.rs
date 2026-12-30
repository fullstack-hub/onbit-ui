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

/// GDK_HINT_MAX_SIZE, GDK_HINT_BASE_SIZE and GDK_HINT_ASPECT
const MAX_SIZE: u32 = 1 << 2;
const BASE_SIZE: u32 = 1 << 3;
const ASPECT: u32 = 1 << 4;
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

pub(super) unsafe fn large(window: Ptr) -> bool {
    let surface = pointer::gtk_widget_get_window(window);
    !surface.is_null() && gdk_window_get_state(surface) & LARGE != 0
}

pub(super) unsafe fn apply(window: Ptr, scroller: Ptr) {
    let Some(limits) = crate::limits::current() else {
        return;
    };
    let large = large(window);
    // The menu bar is inside the window, above the content.
    let bar = menu::height(window);
    let (min_w, min_h) = limits.min_size.unwrap_or((-1, -1));
    if !limits.resizable && !large {
        let (width, height) = size(window);
        gtk_window_set_geometry_hints(window, null_mut(), std::ptr::null(), 0);
        gtk_widget_set_size_request(scroller, width.max(min_w), (height - bar).max(min_h));
        gtk_window_set_resizable(window, 0);
        return;
    }
    unlock(window, scroller);
    // GDK_HINT_MIN_SIZE includes client-side decorations. Give GTK the
    // content minimum instead, so the menu and shadow are counted once.
    // During restore gtk_window_get_size still sees the previous insets.
    gtk_widget_set_size_request(scroller, min_w, min_h);
    let mut geometry = Geometry::default();
    let mut mask = 0;
    if !large
        && let Some(aspect) = crate::limits::aspect()
        && let Some(ratio) = aspect.ratio()
    {
        geometry.base = [
            aspect.extra.0.max(0),
            aspect.extra.1.max(0).saturating_add(bar),
        ];
        geometry.aspect = [ratio, ratio];
        mask |= BASE_SIZE | ASPECT;
        if aspect.maximum.is_some() {
            let [w, h] = limits.constrain(aspect, [i32::MAX; 2], 1., true);
            geometry.max = [w, h.saturating_add(bar)];
            mask |= MAX_SIZE;
        }
    }
    gtk_window_set_geometry_hints(window, null_mut(), &geometry, mask);
}
