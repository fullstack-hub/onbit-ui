//! The requested shape is set on the GDK window under the pointer, whose own
//! shape returns when the pointer leaves the region.
use super::pointer::{gtk_widget_get_window, gtk_widget_translate_coordinates};
use super::*;
use std::cell::Cell;

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_display_get_default() -> Ptr;
    fn gdk_display_get_default_seat(display: Ptr) -> Ptr;
    fn gdk_seat_get_pointer(seat: Ptr) -> Ptr;
    fn gdk_device_get_window_at_position(device: Ptr, x: *mut i32, y: *mut i32) -> Ptr;
    fn gdk_window_get_device_position(
        window: Ptr,
        device: Ptr,
        x: *mut i32,
        y: *mut i32,
        mask: *mut u32,
    ) -> Ptr;
    fn gdk_window_get_toplevel(window: Ptr) -> Ptr;
    fn gdk_window_get_cursor(window: Ptr) -> Ptr;
    fn gdk_window_set_cursor(window: Ptr, cursor: Ptr);
    fn gdk_window_is_destroyed(window: Ptr) -> i32;
    fn gdk_cursor_new_from_name(display: Ptr, name: *const c_char) -> Ptr;
    fn gdk_window_get_scale_factor(window: Ptr) -> i32;
    fn gdk_cairo_surface_create_from_pixbuf(pixbuf: Ptr, scale: i32, window: Ptr) -> Ptr;
    fn gdk_cursor_new_from_surface(display: Ptr, surface: Ptr, x: f64, y: f64) -> Ptr;
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_surface_destroy(surface: Ptr);
}

#[derive(Clone, Copy)]
struct Override {
    window: Ptr,
    previous: Ptr,
    toplevel: Ptr,
}

thread_local! {
    // One pointer, so one overridden window.
    static OVERRIDE: Cell<Option<Override>> = const { Cell::new(None) };
    static CUSTOM: RefCell<Option<(CursorImage,i32,Ptr)>> = const {RefCell::new(None)};
}

fn name(cursor: Cursor) -> &'static CStr {
    match cursor {
        Cursor::Default => c"default",
        Cursor::Pointer => c"pointer",
        Cursor::Text => c"text",
        Cursor::VerticalText => c"vertical-text",
        Cursor::Move => c"move",
        Cursor::Copy => c"copy",
        Cursor::Alias => c"alias",
        Cursor::ContextMenu => c"context-menu",
        Cursor::Help => c"help",
        Cursor::Wait => c"wait",
        Cursor::Progress => c"progress",
        Cursor::NoDrop => c"no-drop",
        Cursor::ResizeUp => c"n-resize",
        Cursor::ResizeDown => c"s-resize",
        Cursor::ResizeLeft => c"w-resize",
        Cursor::ResizeRight => c"e-resize",
        Cursor::ResizeHorizontal => c"ew-resize",
        Cursor::ResizeVertical => c"ns-resize",
        Cursor::ResizeNwse => c"nwse-resize",
        Cursor::ResizeNesw => c"nesw-resize",
        Cursor::Crosshair => c"crosshair",
        Cursor::Grab => c"grab",
        Cursor::Grabbing => c"grabbing",
        Cursor::NotAllowed => c"not-allowed",
        Cursor::Hidden => c"none",
    }
}

unsafe fn set_image(window: Ptr, display: Ptr, image: &CursorImage) -> bool {
    let scale = gdk_window_get_scale_factor(window).max(1);
    let current = gdk_window_get_cursor(window);
    if CUSTOM.with(|cache| {
        cache.borrow().as_ref().is_some_and(|(last, dpi, pointer)| {
            *dpi == scale && *pointer == current && last == image
        })
    }) {
        return true;
    }
    let Some(([w, h], _)) = image.scaled(f64::from(scale)) else {
        return false;
    };
    let pixbuf = images::scaled_pixbuf(image.raster(), w as i32, h as i32);
    if pixbuf.is_null() {
        return false;
    }
    let surface = gdk_cairo_surface_create_from_pixbuf(pixbuf, scale, window);
    g_object_unref(pixbuf);
    if surface.is_null() {
        return false;
    }
    let [x, y] = image.hotspot().map(f64::from);
    let pointer = gdk_cursor_new_from_surface(display, surface, x, y);
    cairo_surface_destroy(surface);
    if pointer.is_null() {
        return false;
    }
    gdk_window_set_cursor(window, pointer);
    // The window holds the cursor. The cache only compares its address.
    CUSTOM.with(|cache| cache.replace(Some((image.clone(), scale, pointer))));
    g_object_unref(pointer);
    true
}

unsafe fn restore() {
    CUSTOM.with(|cache| cache.take());
    if let Some(old) = OVERRIDE.take() {
        if gdk_window_is_destroyed(old.window) == 0 {
            gdk_window_set_cursor(old.window, old.previous);
        }
        if !old.previous.is_null() {
            g_object_unref(old.previous);
        }
        g_object_unref(old.window);
    }
}

/// Follows the pointer after it moves and after the view changes.
pub(super) unsafe fn refresh(window: Ptr, overlay: Ptr, ui: &Ui, size: (i32, i32)) {
    if ui.cursors.is_empty() && OVERRIDE.get().is_none() {
        return;
    }
    let toplevel = gtk_widget_get_window(window);
    let display = gdk_display_get_default();
    if toplevel.is_null() || overlay.is_null() || display.is_null() {
        return;
    }
    let pointer = gdk_seat_get_pointer(gdk_display_get_default_seat(display));
    if pointer.is_null() {
        return;
    }
    let under = gdk_device_get_window_at_position(pointer, null_mut(), null_mut());
    let here = !under.is_null() && gdk_window_get_toplevel(under) == toplevel;
    let wanted = here
        .then(|| {
            let (mut x, mut y) = (0, 0);
            gdk_window_get_device_position(toplevel, pointer, &mut x, &mut y, null_mut());
            let (mut left, mut top) = (0, 0);
            if gtk_widget_translate_coordinates(overlay, window, 0, 0, &mut left, &mut top) == 0 {
                return None;
            }
            let (x, y) = (x - left, y - top);
            (x >= 0 && x < size.0 && y >= 0 && y < size.1)
                .then(|| ui.cursor_with_image_at(x, y))
                .flatten()
        })
        .flatten();
    let Some((wanted, bitmap)) = wanted else {
        // Another window's override is not ours to remove.
        if OVERRIDE.get().is_some_and(|old| old.toplevel == toplevel) {
            restore();
        }
        return;
    };
    if OVERRIDE.get().is_some_and(|old| old.window != under) {
        restore();
    }
    if OVERRIDE.get().is_none() {
        let previous = gdk_window_get_cursor(under);
        if !previous.is_null() {
            g_object_ref(previous);
        }
        g_object_ref(under);
        OVERRIDE.set(Some(Override {
            window: under,
            previous,
            toplevel,
        }));
    }
    if bitmap.is_some_and(|image| set_image(under, display, image)) {
        return;
    }
    let cursor = gdk_cursor_new_from_name(display, name(wanted).as_ptr());
    if cursor.is_null()
        && crate::cursor_shapes::alternative(wanted)
            .is_some_and(|image| set_image(under, display, image))
    {
        return;
    }
    CUSTOM.with(|cache| cache.take());
    gdk_window_set_cursor(under, cursor);
    if !cursor.is_null() {
        g_object_unref(cursor);
    }
}

/// While the window closes.
pub(super) unsafe fn close(window: Ptr) {
    let toplevel = gtk_widget_get_window(window);
    if OVERRIDE
        .get()
        .is_some_and(|old| old.toplevel == toplevel || gdk_window_is_destroyed(old.window) != 0)
    {
        restore();
    }
}
