//! Borderless popups and application content in the title bar. An extended
//! title bar uses GTK client side decorations: an empty title bar keeps the
//! resize borders, and header bars over the content hold only window buttons.
use super::{menu, popup_drag, *};
use crate::content;
use crate::frame::{self, FRAME};
use onbit_core::TitleBarInsets;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_window_set_decorated(window: Ptr, flag: i32);
    fn gtk_window_set_skip_taskbar_hint(window: Ptr, flag: i32);
    fn gtk_window_set_skip_pager_hint(window: Ptr, flag: i32);
    fn gtk_window_set_type_hint(window: Ptr, hint: i32);
    fn gtk_window_set_transient_for(window: Ptr, parent: Ptr);
    fn gtk_window_set_destroy_with_parent(window: Ptr, flag: i32);
    fn gtk_window_set_keep_above(window: Ptr, flag: i32);
    fn gtk_window_set_accept_focus(window: Ptr, flag: i32);
    fn gtk_window_set_focus_on_map(window: Ptr, flag: i32);
    fn gtk_window_set_titlebar(window: Ptr, titlebar: Ptr);
    fn gtk_window_set_gravity(window: Ptr, gravity: i32);
    fn gtk_window_move(window: Ptr, x: i32, y: i32);
    fn gtk_window_resize(window: Ptr, width: i32, height: i32);
    fn gtk_window_close(window: Ptr);
    fn gtk_window_maximize(window: Ptr);
    fn gtk_window_unmaximize(window: Ptr);
    fn gtk_window_is_maximized(window: Ptr) -> i32;
    fn gtk_window_iconify(window: Ptr);
    fn gtk_window_has_toplevel_focus(window: Ptr) -> i32;
    fn gtk_window_begin_move_drag(window: Ptr, button: i32, x: i32, y: i32, time: u32);
    fn gtk_widget_set_visual(widget: Ptr, visual: Ptr);
    fn gtk_widget_set_app_paintable(widget: Ptr, flag: i32);
    fn gtk_widget_realize(widget: Ptr);
    fn gtk_widget_get_visible(widget: Ptr) -> i32;
    fn gtk_widget_set_halign(widget: Ptr, align: i32);
    fn gtk_widget_set_valign(widget: Ptr, align: i32);
    fn gtk_widget_get_preferred_width(widget: Ptr, minimum: *mut i32, natural: *mut i32);
    fn gtk_widget_input_shape_combine_region(widget: Ptr, region: Ptr);
    fn gtk_box_new(orientation: i32, spacing: i32) -> Ptr;
    fn gtk_header_bar_new() -> Ptr;
    fn gtk_header_bar_set_show_close_button(bar: Ptr, flag: i32);
    fn gtk_header_bar_set_decoration_layout(bar: Ptr, layout: Str);
    fn gtk_header_bar_set_custom_title(bar: Ptr, widget: Ptr);
    fn gtk_header_bar_set_has_subtitle(bar: Ptr, flag: i32);
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_display_get_default() -> Ptr;
    fn gdk_screen_get_rgba_visual(screen: Ptr) -> Ptr;
    fn gdk_screen_get_monitor_at_point(screen: Ptr, x: i32, y: i32) -> i32;
    fn gdk_screen_get_monitor_workarea(screen: Ptr, index: i32, rect: *mut [i32; 4]);
    fn gdk_window_get_origin(window: Ptr, x: *mut i32, y: *mut i32) -> i32;
    fn gdk_window_get_toplevel(window: Ptr) -> Ptr;
    fn gdk_window_show_window_menu(window: Ptr, event: Ptr) -> i32;
    fn gdk_window_move_to_rect(
        window: Ptr,
        rect: *const [i32; 4],
        rect_anchor: i32,
        window_anchor: i32,
        hints: u32,
        dx: i32,
        dy: i32,
    );
    fn gdk_event_get_event_type(event: Ptr) -> i32;
    fn gdk_event_get_window(event: Ptr) -> Ptr;
    fn gdk_event_get_button(event: Ptr, button: *mut u32) -> i32;
    fn gdk_event_get_root_coords(event: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_event_get_time(event: Ptr) -> u32;
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_region_create() -> Ptr;
    fn cairo_region_union_rectangle(region: Ptr, rectangle: *const [i32; 4]) -> i32;
    fn cairo_region_destroy(region: Ptr);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_type_from_name(name: Str) -> usize;
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
}

/// GTK_WINDOW_TOPLEVEL and GTK_WINDOW_POPUP
const TOPLEVEL: i32 = 0;
const POPUP: i32 = 1;

pub(super) unsafe fn is_wayland() -> bool {
    let kind = g_type_from_name(c"GdkWaylandDisplay".as_ptr());
    kind != 0 && g_type_check_instance_is_a(gdk_display_get_default(), kind) != 0
}

fn parent_window() -> Option<Ptr> {
    WINDOWS.with(|windows| {
        let parent = windows.parent(windows.current())?;
        Some(windows.native(parent)? as Ptr)
    })
}

/// Wayland places a window relative to its parent only as a popup surface,
/// which takes no keyboard focus without a grab.
pub(super) unsafe fn window_type() -> i32 {
    let anchored = frame::popup().is_some_and(|popup| !popup.focusable)
        && parent_window().is_some()
        && is_wayland();
    if anchored { POPUP } else { TOPLEVEL }
}

unsafe fn style(widget: Ptr, css: &str) {
    let provider = css_provider(css);
    // Above the theme and Onbit's window colors.
    gtk_style_context_add_provider(gtk_widget_get_style_context(widget), provider, 800);
    g_object_unref(provider);
}

/// Settings that must precede the window's first realization.
pub(super) unsafe fn configure(window: Ptr) {
    if let Some(popup) = frame::popup() {
        gtk_window_set_decorated(window, 0);
        gtk_window_set_skip_taskbar_hint(window, 1);
        gtk_window_set_skip_pager_hint(window, 1);
        // GDK_WINDOW_TYPE_HINT_POPUP_MENU or UTILITY
        gtk_window_set_type_hint(window, if window_type() == POPUP { 9 } else { 5 });
        if let Some(parent) = parent_window() {
            gtk_window_set_transient_for(window, parent);
            gtk_window_set_destroy_with_parent(window, 1);
        }
        gtk_window_set_keep_above(window, i32::from(popup.always_on_top));
        gtk_window_set_accept_focus(window, i32::from(popup.focusable));
        gtk_window_set_focus_on_map(window, i32::from(popup.focusable));
        if popup.transparent {
            // Without a compositor there is no such visual, and the window is opaque.
            let visual = gdk_screen_get_rgba_visual(gtk_widget_get_screen(window));
            if !visual.is_null() {
                gtk_widget_set_visual(window, visual);
                gtk_widget_set_app_paintable(window, 1);
            }
        }
    } else if FRAME.with(|frame| frame.titled.get()) {
        let titlebar = gtk_box_new(0, 0);
        style(
            titlebar,
            "*{min-height:0;padding:0;margin:0;border:none;box-shadow:none;}",
        );
        gtk_window_set_titlebar(window, titlebar);
        gtk_widget_show(titlebar);
    }
}

/// Put the scrolled content in the window, under the window buttons if any.
pub(super) unsafe fn contain(window: Ptr, scroller: Ptr, stack: Ptr) {
    FRAME.with(|frame| frame.content.set(scroller as usize));
    menu::register(window);
    if frame::popup().is_some_and(|popup| popup.transparent) {
        gtk_container_add(window, scroller);
        gtk_container_add(scroller, stack);
        for widget in [window, scroller, gtk_bin_get_child(scroller), stack] {
            style(
                widget,
                "*{background:transparent;box-shadow:none;border:none;}",
            );
        }
        return;
    }
    if !FRAME.with(|frame| frame.titled.get()) {
        menu::contain(window, scroller);
        gtk_container_add(scroller, stack);
        return;
    }
    let outer = gtk_overlay_new();
    gtk_container_add(window, outer);
    gtk_container_add(outer, scroller);
    gtk_container_add(scroller, stack);
    // The desktop decides which side holds which button.
    let mut layout: *mut c_char = null_mut();
    g_object_get(
        gtk_widget_get_settings(window),
        c"gtk-decoration-layout".as_ptr(),
        &raw mut layout,
        null_mut::<c_char>(),
    );
    let value = if layout.is_null() {
        "menu:minimize,maximize,close".into()
    } else {
        CStr::from_ptr(layout).to_string_lossy().into_owned()
    };
    g_free(layout.cast());
    let (left, right) = value.split_once(':').unwrap_or((&value, ""));
    let mut headers = [0; 2];
    for (side, (buttons, text)) in [(left, format!("{left}:")), (right, format!(":{right}"))]
        .into_iter()
        .enumerate()
    {
        let shown = buttons
            .split(',')
            .any(|name| matches!(name.trim(), "close" | "minimize" | "maximize"));
        if !shown {
            continue;
        }
        let header = gtk_header_bar_new();
        gtk_header_bar_set_custom_title(header, gtk_box_new(0, 0));
        gtk_header_bar_set_has_subtitle(header, 0);
        gtk_header_bar_set_decoration_layout(header, c(&text).as_ptr());
        gtk_header_bar_set_show_close_button(header, 1);
        // GTK_ALIGN_START or GTK_ALIGN_END
        gtk_widget_set_halign(header, 1 + side as i32);
        gtk_widget_set_valign(header, 1);
        style(
            header,
            "*{background:transparent;border:none;box-shadow:none;min-height:0;}",
        );
        gtk_style_context_add_class(
            gtk_widget_get_style_context(header),
            c"onbit-window-buttons".as_ptr(),
        );
        gtk_overlay_add_overlay(outer, header);
        gtk_widget_show_all(header);
        headers[side] = header as usize;
    }
    FRAME.with(|frame| frame.headers.set(headers));
}

/// The widget that holds the application's view. Client side decorations put
/// it inside the window's own surface, so the window's allocation is larger:
/// on Wayland it includes the shadows.
pub(super) fn content_widget(window: Ptr) -> Ptr {
    match FRAME.with(|frame| frame.content.get()) {
        0 => window,
        content => content as Ptr,
    }
}

pub(super) unsafe fn content_offset(window: Ptr) -> (i32, i32) {
    let content = content_widget(window);
    let (mut x, mut y) = (0, 0);
    if content != window
        && pointer::gtk_widget_translate_coordinates(content, window, 0, 0, &mut x, &mut y) == 0
    {
        return (0, 0);
    }
    (x, y)
}

/// Initial size and position of a popup.
pub(super) unsafe fn position(window: Ptr, (w, h): (i32, i32), bounds_given: bool) {
    let Some(popup) = frame::popup() else { return };
    if bounds_given {
        return;
    }
    gtk_window_resize(window, w.max(1), h.max(1));
    let Some(parent) = parent_window() else {
        gtk_window_set_position(window, 1); // GTK_WIN_POS_CENTER
        return;
    };
    // The parent's content, relative to the parent's own surface.
    let parent_content = WINDOWS.with(|windows| {
        let id = windows.parent(windows.current())?;
        windows.scope(id, || FRAME.with(|frame| frame.content.get()) as Ptr)
    });
    let Some(parent_content) = parent_content else {
        return;
    };
    let (mut x, mut y) = (0, 0);
    pointer::gtk_widget_translate_coordinates(parent_content, parent, 0, 0, &mut x, &mut y);
    let width = events::gtk_widget_get_allocated_width(parent_content);
    let height = events::gtk_widget_get_allocated_height(parent_content);
    let [a, b] = popup.anchor.unwrap_or([width / 2, height / 2]);
    let surface = pointer::gtk_widget_get_window(parent);
    if is_wayland() {
        // A relative position makes the window a popup surface, which gets no
        // keyboard focus and cannot be dragged. The compositor places others.
        if popup.focusable {
            return;
        }
        gtk_widget_realize(window);
        // GDK_GRAVITY_NORTH_WEST or CENTER, sliding to stay on the display.
        let gravity = if popup.anchor.is_some() { 1 } else { 5 };
        let rect = [x + a, y + b, 1, 1];
        let own = pointer::gtk_widget_get_window(window);
        gdk_window_move_to_rect(own, &rect, 1, gravity, 4 | 8, 0, 0);
    } else if !surface.is_null() {
        let (mut left, mut top) = (0, 0);
        gdk_window_get_origin(surface, &mut left, &mut top);
        let mut origin = [left + x + a, top + y + b];
        if popup.anchor.is_none() {
            origin = [origin[0] - w / 2, origin[1] - h / 2];
        }
        let screen = gtk_widget_get_screen(window);
        let monitor = gdk_screen_get_monitor_at_point(screen, origin[0], origin[1]);
        let mut area = [0; 4];
        gdk_screen_get_monitor_workarea(screen, monitor, &mut area);
        let [x, y, ..] = frame::anchored(origin, [w, h], &[area]);
        gtk_window_set_gravity(window, 10); // GDK_GRAVITY_STATIC
        gtk_window_move(window, x, y);
    }
}

/// Limit a transparent popup's input to its items and scroll areas.
pub(super) unsafe fn shape(window: Ptr, ui: &Ui) {
    if !frame::popup().is_some_and(|popup| popup.transparent) {
        return;
    }
    let region = cairo_region_create();
    for (index, item) in ui.items.iter().enumerate() {
        if ui.scroll_of(index).is_none() {
            cairo_region_union_rectangle(region, &item.rect);
        }
    }
    for area in &ui.scrolls {
        cairo_region_union_rectangle(region, &area.rect);
    }
    gtk_widget_input_shape_combine_region(window, region);
    cairo_region_destroy(region);
}

pub(super) unsafe fn sync_title(host: &mut Host, fullscreen: Option<bool>) {
    let Some(bar) = frame::title_bar(&*host.model) else {
        return;
    };
    if let Some(fullscreen) = fullscreen {
        FRAME.with(|frame| frame.fullscreen.set(fullscreen));
    }
    let fullscreen = FRAME.with(|frame| frame.fullscreen.get());
    let mut widths = [0; 2];
    for (header, width) in FRAME
        .with(|frame| frame.headers.get())
        .into_iter()
        .zip(&mut widths)
    {
        if header == 0 {
            continue;
        }
        let header = header as Ptr;
        gtk_widget_set_visible(header, i32::from(!fullscreen));
        gtk_widget_set_size_request(header, -1, bar.height);
        let mut minimum = 0;
        if !fullscreen {
            gtk_widget_get_preferred_width(header, &mut minimum, width);
        }
    }
    let insets = if fullscreen {
        TitleBarInsets::default()
    } else {
        TitleBarInsets {
            left: widths[0],
            right: widths[1],
            height: bar.height,
        }
    };
    if frame::insets(&mut *host.model, insets) {
        content::request_redraw();
    }
}

pub(super) unsafe extern "C" fn window_state(_: Ptr, event: *const [usize; 4], data: Ptr) -> i32 {
    #[repr(C)]
    struct State {
        kind: i32,
        window: Ptr,
        send_event: i8,
        changed_mask: u32,
        new_window_state: u32,
    }
    let fullscreen = (*event.cast::<State>()).new_window_state & (1 << 4) != 0;
    in_window(WindowId(data as usize), || {
        if fullscreen::pending() {
            return;
        }
        HOST.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut()
                && let Some(host) = slot.as_mut()
            {
                sync_title(host, Some(fullscreen));
            }
        });
    });
    0
}

/// Close a popup the way the user would, so `hide_on_close` applies.
unsafe fn dismiss(ids: Vec<WindowId>) {
    for id in ids {
        let window = WINDOWS.with(|windows| windows.native(id));
        if let Some(window) = window
            && gtk_widget_get_visible(window as Ptr) != 0
            && in_window(id, crate::dialog::open).flatten().is_none()
        {
            gtk_window_close(window as Ptr);
        }
    }
}

/// Popups close with the window that opened them.
pub(super) unsafe fn close_owned() {
    let owned: Vec<_> = WINDOWS.with(|windows| {
        windows
            .owned(windows.current())
            .into_iter()
            .filter_map(|id| windows.native(id))
            .collect()
    });
    for window in owned {
        gtk_widget_destroy(window as Ptr);
    }
}

/// Focus moves in two steps, so look after the next window has had it.
pub(super) unsafe extern "C" fn focus_left(_: Ptr, _: Ptr, _: Ptr) -> i32 {
    popup_drag::focus_left();
    g_timeout_add(100, check_focus, null_mut());
    0
}

pub(super) unsafe extern "C" fn focus_returned(_: Ptr, _: Ptr, _: Ptr) -> i32 {
    popup_drag::focus_returned();
    0
}

unsafe extern "C" fn check_focus(_: Ptr) -> i32 {
    // The compositor holds the focus while it moves a window.
    if popup_drag::moving() {
        return 0;
    }
    let ids = WINDOWS.with(|windows| {
        let focused = windows.ids().into_iter().find(|&id| {
            windows
                .native(id)
                .is_some_and(|window| gtk_window_has_toplevel_focus(window as Ptr) != 0)
        });
        windows.dismissed_by(focused)
    });
    dismiss(ids);
    0
}

/// Presses that dismiss popups or act on a drag region. True when consumed.
pub(super) unsafe fn pointer(event: Ptr) -> bool {
    // GDK_MOTION_NOTIFY, BUTTON_PRESS, 2BUTTON_PRESS and BUTTON_RELEASE
    let kind = gdk_event_get_event_type(event);
    if popup_drag::observe(kind, event) {
        g_timeout_add(100, check_focus, null_mut());
    }
    if !matches!(kind, 3 | 4 | 5 | 7) {
        return false;
    }
    let mut button = 0;
    if kind != 3 && gdk_event_get_button(event, &mut button) == 0 {
        return false;
    }
    if kind == 4 {
        let ids = WINDOWS.with(|windows| windows.dismissed_by(Some(windows.current())));
        dismiss(ids);
    }
    let (mut x, mut y) = (0., 0.);
    if gdk_event_get_root_coords(event, &mut x, &mut y) == 0 {
        return false;
    }
    let (x, y) = (x as i32, y as i32);
    let pending = FRAME.with(|frame| frame.press.get());
    if kind == 3 {
        let Some((window, from, time)) = pending else {
            return false;
        };
        // The threshold of gtk-dnd-drag-threshold.
        if (x - from[0]).abs().max((y - from[1]).abs()) > 8 {
            FRAME.with(|frame| frame.press.set(None));
            popup_drag::begin();
            gtk_window_begin_move_drag(window as Ptr, 1, from[0], from[1], time);
        }
        return true;
    }
    if kind == 7 {
        return FRAME.with(|frame| frame.press.take()).is_some();
    }
    let drag = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        if host.ui.drag_regions.is_empty() {
            return None;
        }
        let surface = pointer::gtk_widget_get_window(host.window);
        let (mut left, mut top) = (0, 0);
        gdk_window_get_origin(surface, &mut left, &mut top);
        let (mut a, mut b) = (0, 0);
        if pointer::gtk_widget_translate_coordinates(
            host.overlay,
            host.window,
            0,
            0,
            &mut a,
            &mut b,
        ) == 0
        {
            return None;
        }
        // The window buttons belong to GTK.
        let buttons = FRAME.with(|frame| frame.headers.get()).into_iter();
        let over_buttons = buttons.filter(|&header| header != 0).any(|header| {
            let header = header as Ptr;
            let (mut l, mut t) = (0, 0);
            gtk_widget_get_visible(header) != 0
                && pointer::gtk_widget_translate_coordinates(
                    header,
                    host.window,
                    0,
                    0,
                    &mut l,
                    &mut t,
                ) != 0
                && (x - left - l) >= 0
                && (x - left - l) < events::gtk_widget_get_allocated_width(header)
                && (y - top - t) >= 0
                && (y - top - t) < events::gtk_widget_get_allocated_height(header)
        });
        let root = pointer::gtk_widget_get_window(host.window);
        let own = gdk_window_get_toplevel(gdk_event_get_window(event)) == root;
        (own && !over_buttons && host.ui.drags_window(x - left - a, y - top - b))
            .then_some((host.window, surface))
    });
    let Some((window, surface)) = drag else {
        return false;
    };
    if button == 3 {
        return kind == 4
            && frame::popup().is_none()
            && gdk_window_show_window_menu(surface, event) != 0;
    }
    if button != 1 {
        return false;
    }
    if kind == 4 {
        let press = (window as usize, [x, y], gdk_event_get_time(event));
        FRAME.with(|frame| frame.press.set(Some(press)));
    } else {
        FRAME.with(|frame| frame.press.set(None));
        if frame::popup().is_none() {
            double_click(window);
        }
    }
    true
}

unsafe fn double_click(window: Ptr) {
    let mut action: *mut c_char = null_mut();
    g_object_get(
        gtk_widget_get_settings(window),
        c"gtk-titlebar-double-click".as_ptr(),
        &raw mut action,
        null_mut::<c_char>(),
    );
    let value = if action.is_null() {
        String::new()
    } else {
        CStr::from_ptr(action).to_string_lossy().into_owned()
    };
    g_free(action.cast());
    match value.as_str() {
        "none" => {}
        "minimize" => gtk_window_iconify(window),
        _ if gtk_window_is_maximized(window) != 0 => gtk_window_unmaximize(window),
        _ => gtk_window_maximize(window),
    }
}
