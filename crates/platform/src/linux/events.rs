use super::{menu, *};
use crate::content::{self, Area, report_area};
use crate::wake::{WakeQueue, deliver_redraw};
use std::collections::HashSet;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_im_multicontext_new() -> Ptr;
    fn gtk_im_context_set_client_window(context: Ptr, window: Ptr);
    fn gtk_im_context_filter_keypress(context: Ptr, event: Ptr) -> i32;
    fn gtk_im_context_get_preedit_string(
        context: Ptr,
        text: *mut *mut c_char,
        attrs: Ptr,
        cursor: Ptr,
    );
    fn gtk_im_context_focus_in(context: Ptr);
    fn gtk_im_context_focus_out(context: Ptr);
    fn gtk_im_context_reset(context: Ptr);
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_get_event_widget(event: Ptr) -> Ptr;
    fn gtk_widget_is_ancestor(widget: Ptr, ancestor: Ptr) -> i32;
    fn gtk_window_get_group(window: Ptr) -> Ptr;
    fn gtk_window_group_get_current_grab(group: Ptr) -> Ptr;
    fn gtk_widget_has_focus(widget: Ptr) -> i32;
    fn gtk_window_present(window: Ptr);
    fn gtk_window_is_active(window: Ptr) -> i32;
    fn gtk_window_set_startup_id(window: Ptr, id: Str);
    fn gtk_window_move(window: Ptr, x: i32, y: i32);
    fn gtk_window_set_gravity(window: Ptr, gravity: i32);
    fn gtk_window_resize(window: Ptr, width: i32, height: i32);
    fn gtk_window_maximize(window: Ptr);
    fn gtk_window_unmaximize(window: Ptr);
    fn gtk_widget_hide(window: Ptr);
    fn gtk_window_fullscreen(window: Ptr);
    fn gtk_window_fullscreen_on_monitor(window: Ptr, screen: Ptr, monitor: i32);
    fn gtk_window_unfullscreen(window: Ptr);
    fn gtk_widget_get_window(widget: Ptr) -> Ptr;
    fn gtk_widget_get_mapped(widget: Ptr) -> i32;
    pub(super) fn gtk_widget_get_allocated_width(widget: Ptr) -> i32;
    pub(super) fn gtk_widget_get_allocated_height(widget: Ptr) -> i32;
    fn gtk_widget_get_scale_factor(widget: Ptr) -> i32;
    fn gtk_widget_add_events(widget: Ptr, events: i32);
    fn gtk_widget_set_can_focus(widget: Ptr, can_focus: i32);
    fn gtk_window_set_default_size(window: Ptr, width: i32, height: i32);
    fn gtk_scrolled_window_set_policy(scroller: Ptr, horizontal: i32, vertical: i32);
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_event_type(event: Ptr) -> i32;
    fn gdk_event_get_seat(event: Ptr) -> Ptr;
    fn gdk_seat_grab(
        seat: Ptr,
        window: Ptr,
        capabilities: u32,
        owner_events: i32,
        cursor: Ptr,
        event: Ptr,
        prepare: Ptr,
        data: Ptr,
    ) -> i32;
    fn gdk_seat_ungrab(seat: Ptr);
    fn gdk_event_get_window(event: Ptr) -> Ptr;
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
    fn gdk_event_get_button(event: Ptr, button: *mut u32) -> i32;
    fn gdk_event_get_keycode(event: Ptr, keycode: *mut u16) -> i32;
    fn gdk_event_get_keyval(event: Ptr, keyval: *mut u32) -> i32;
    fn gdk_event_get_scancode(event: Ptr) -> i32;
    fn gdk_event_get_root_coords(event: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_event_get_scroll_direction(event: Ptr, direction: *mut i32) -> i32;
    fn gdk_event_get_scroll_deltas(event: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_screen_get_primary_monitor(screen: Ptr) -> i32;
    fn gdk_screen_get_monitor_at_window(screen: Ptr, window: Ptr) -> i32;
    fn gdk_screen_get_n_monitors(screen: Ptr) -> i32;
    fn gdk_screen_get_display(screen: Ptr) -> Ptr;
    fn gdk_screen_get_monitor_geometry(screen: Ptr, index: i32, rect: *mut [i32; 4]);
    fn gdk_screen_get_monitor_workarea(screen: Ptr, index: i32, rect: *mut [i32; 4]);
    fn gdk_screen_get_monitor_scale_factor(screen: Ptr, index: i32) -> i32;
    fn gdk_window_get_toplevel(window: Ptr) -> Ptr;
    fn gdk_window_get_display(window: Ptr) -> Ptr;
    fn gdk_window_get_state(window: Ptr) -> u32;
    fn gdk_window_get_origin(window: Ptr, x: *mut i32, y: *mut i32) -> i32;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_connect_object(
        instance: Ptr,
        signal: *const c_char,
        callback: *const c_void,
        object: Ptr,
        flags: u32,
    ) -> usize;
    fn g_type_from_name(name: *const c_char) -> usize;
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_free(data: Ptr);
    fn g_idle_add_full(
        priority: i32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;

}

mod late_keys;
#[cfg(test)]
mod leave_tests;
#[cfg(test)]
mod menu_key_tests;
#[cfg(test)]
mod raw_keyboard_tests;
#[cfg(test)]
mod scroll_tests;
mod text_input;

/// Report a moved caret after work that ran outside this module.
pub(super) fn sync_text_input() {
    unsafe { text_input::sync() };
}

const INPUT: Field<RefCell<Option<Input>>> = Field::new(|state| &state.input);
const WAKE: Field<WakeQueue> = Field::new(|state| &state.wake);

pub(super) struct Input {
    window: Ptr,
    im: Ptr,
    held: HashSet<u16>,
    window_press: crate::window_press::Capture,
    grabbed: bool,
    size: (i32, i32, i32),
    /// Last normal content size, before maximization or fullscreen.
    windowed: Option<[i32; 4]>,
    /// Bounds to apply once a Wayland window returns to its normal frame.
    restore: Option<[i32; 4]>,
    /// The window has the keyboard.
    active: bool,
    text: text_input::State,
}

unsafe extern "C" fn redraw(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), redraw_window);
    0
}

fn redraw_window() {
    unsafe {
        let wake = WAKE.with(Clone::clone);
        let id = WINDOWS.with(Windows::current);
        let requests = HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                // A nested GTK loop may receive the wake while the model is busy.
                if g_timeout_add(16, redraw, id.0 as Ptr) == 0 {
                    wake.take();
                }
                return None;
            };
            let host = slot.as_mut()?;
            if !wake.deliver(&mut *host.model) {
                super::frames::sync(host);
                return None;
            }
            let requests = deliver_redraw(&mut *host.model);
            if !requests.close {
                host.render();
            }
            Some((host.window, requests))
        });
        text_input::sync();
        if let Some((window, requests)) = requests {
            if requests.close {
                gtk_widget_destroy(window);
                return;
            }
            if requests.visible == Some(false) {
                gtk_widget_hide(window);
            }
            // A window that cannot be resized refuses these.
            if requests.maximized == Some(true) || requests.mode == Some(WindowMode::Fullscreen) {
                limits::unlock(window, chrome::content_widget(window));
            }
            if requests.maximized == Some(false) {
                gtk_window_unmaximize(window);
            }
            if let Some(bounds) = requests.bounds {
                // A hidden Wayland window has no configured frame. Resizing
                // before maximizing can count its shadow again on restore.
                let defer = chrome::is_wayland()
                    && (requests.maximized == Some(true) || limits::large(window));
                let saved = INPUT.with(|slot| {
                    let mut slot = slot.borrow_mut();
                    let Some(input) = slot.as_mut() else {
                        return false;
                    };
                    input.restore = defer.then_some(bounds);
                    defer
                });
                if !saved {
                    place(window, bounds, false);
                }
            }
            if requests.maximized == Some(true) {
                gtk_window_maximize(window);
            }
            // A window shown by this same request needs only its first map.
            let mapped = requests.activate && gtk_widget_get_mapped(window) != 0;
            if requests.visible == Some(true) {
                focus::show(window, gtk_widget_show);
            }
            match requests.mode {
                Some(WindowMode::Fullscreen) if !fullscreen::pending() => {
                    gtk_window_fullscreen(window)
                }
                Some(WindowMode::Windowed) => leave_fullscreen(window),
                _ => {}
            }
            if requests.activate {
                activate(
                    window,
                    mapped,
                    requests.activation_token.as_deref(),
                    requests.mode != Some(WindowMode::Windowed),
                );
            }
            if requests.minimize {
                screen_gaps::minimize(window);
            }
            if WINDOWS
                .with(|windows| windows.id_for_native(window as usize) == Some(windows.current()))
            {
                for model in requests.new_windows {
                    insert_window(model, true);
                }
            }
        }
    }
}

pub(super) unsafe fn start_fullscreen(window: Ptr) {
    limits::unlock(window, chrome::content_widget(window));
    let screen = gtk_widget_get_screen(window);
    let primary = gdk_screen_get_primary_monitor(screen);
    resume_fullscreen(window, Some(primary));
}

pub(super) unsafe fn resume_fullscreen(window: Ptr, monitor: Option<i32>) {
    let screen = gtk_widget_get_screen(window);
    let monitor = monitor.unwrap_or(-1);
    if monitor < 0 || monitor >= gdk_screen_get_n_monitors(screen) {
        gtk_window_fullscreen(window);
    } else {
        gtk_window_fullscreen_on_monitor(window, screen, monitor);
    }
}

pub(super) unsafe fn leave_fullscreen(window: Ptr) {
    let already_windowed = fullscreen::cancel(window) && !is_fullscreen(window);
    gtk_window_unfullscreen(window);
    if already_windowed {
        // The intermediate windowed event was hidden from the application.
        HOST.with(|slot| {
            if let Some(host) = slot.borrow_mut().as_mut() {
                chrome::sync_title(host, Some(false));
            }
        });
        if INPUT.with(|s| s.borrow().is_none()) {
            return;
        }
        let data = WINDOWS.with(Windows::current).0 as Ptr;
        emit(WindowEvent::ModeChanged(WindowMode::Windowed), true);
        geometry(window, null_mut(), data);
        g_idle_add_full(200, restore, data, None);
    }
}

unsafe fn is_fullscreen(window: Ptr) -> bool {
    let surface = gtk_widget_get_window(window);
    !surface.is_null() && gdk_window_get_state(surface) & FULLSCREEN != 0
}

#[repr(C)]
struct WindowStateEvent {
    kind: i32,
    window: Ptr,
    send_event: i8,
    changed_mask: u32,
    new_window_state: u32,
}

const MAXIMIZED: u32 = 1 << 2; // GDK_WINDOW_STATE_MAXIMIZED
const FULLSCREEN: u32 = 1 << 4; // GDK_WINDOW_STATE_FULLSCREEN
const FOCUSED: u32 = 1 << 7; // GDK_WINDOW_STATE_FOCUSED

unsafe extern "C" fn restore(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        let Some(window) = INPUT.with(|slot| slot.borrow().as_ref().map(|i| i.window)) else {
            return;
        };
        if gtk_widget_get_mapped(window) != 0
            && !fullscreen::pending()
            && !limits::large(window)
            && let Some(bounds) = INPUT.with(|slot| slot.borrow_mut().as_mut()?.restore.take())
        {
            place(window, bounds, false);
        }
    });
    0
}

unsafe extern "C" fn window_state(window: Ptr, event: *const WindowStateEvent, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        let event = &*event;
        if fullscreen::internal_mode(window, event.new_window_state & FULLSCREEN != 0) {
            return 0;
        }
        if event.changed_mask & (FOCUSED | FULLSCREEN) != 0 {
            let lost_focus = event.new_window_state & (FOCUSED | FULLSCREEN) == FULLSCREEN;
            fullscreen::remember((lost_focus && chrome::is_wayland()).then(|| {
                gdk_screen_get_monitor_at_window(
                    gtk_widget_get_screen(window),
                    gtk_widget_get_window(window),
                )
            }));
        }
        if INPUT.with(|s| s.borrow().is_none()) {
            return 0;
        }
        limits::schedule();
        if event.changed_mask & (MAXIMIZED | FULLSCREEN) != 0
            && event.new_window_state & (MAXIMIZED | FULLSCREEN) == 0
            && INPUT.with(|slot| slot.borrow().as_ref().is_some_and(|i| i.restore.is_some()))
        {
            // GTK installs the normal frame during its resize pass.
            g_idle_add_full(200, restore, data, None);
        }
        if event.new_window_state & FULLSCREEN == 0 {
            content::maximized(event.new_window_state & MAXIMIZED != 0);
        }
        area(window, Some(event.new_window_state));
        if event.changed_mask & FULLSCREEN != 0 {
            let mode = if event.new_window_state & FULLSCREEN != 0 {
                WindowMode::Fullscreen
            } else {
                WindowMode::Windowed
            };
            emit(WindowEvent::ModeChanged(mode), true);
        }
        0
    })
    .unwrap_or(0)
}
pub(super) unsafe fn activate_window(window: Ptr) {
    activate(window, gtk_widget_get_mapped(window) != 0, None, true);
}

unsafe fn activate(window: Ptr, mapped: bool, token: Option<&str>, keep_fullscreen: bool) {
    if let Some(token) = token {
        present_with(window, token);
    } else {
        crate::gtk_shared::remap_for_activation(
            chrome::is_wayland(),
            mapped && !fullscreen::pending(),
            gtk_window_is_active(window) != 0,
            || {
                // The new Wayland surface loses GTK's normal restore size.
                // Explicit bounds from the application still take priority.
                let bounds = INPUT.with(|slot| {
                    let mut slot = slot.borrow_mut();
                    let input = slot.as_mut()?;
                    if limits::large(window) {
                        input.restore = input.restore.or(input.windowed);
                    }
                    input.restore
                });
                let fullscreen = keep_fullscreen && is_fullscreen(window);
                if fullscreen {
                    let monitor = gdk_screen_get_monitor_at_window(
                        gtk_widget_get_screen(window),
                        gtk_widget_get_window(window),
                    );
                    fullscreen::begin(window, Some(monitor));
                }
                gtk_widget_hide(window);
                if fullscreen {
                    gtk_window_unfullscreen(window);
                    if let Some(bounds) = bounds {
                        place(window, bounds, false);
                    }
                }
                focus::show(window, gtk_widget_show);
            },
        );
    }
    // Presenting can synchronously emit focus and size signals.
    if crate::frame::popup().is_some_and(|popup| !popup.focusable) {
        gtk_widget_show(window);
    } else {
        gtk_window_present(window);
    }
}

/// GTK hands the token to the compositor with the next request for focus. A
/// hidden window has no surface to focus yet, so it is shown first.
unsafe fn present_with(window: Ptr, token: &str) {
    let Ok(token) = std::ffi::CString::new(token) else {
        return;
    };
    gtk_widget_show(window);
    gtk_window_set_startup_id(window, token.as_ptr());
}

pub(super) unsafe fn start(window: Ptr, scroller: Ptr, model: &mut dyn Application) {
    let id = WINDOWS.with(Windows::current);
    g_signal_connect_data(
        window,
        c"delete-event".as_ptr(),
        on_close as *const c_void,
        id.0 as Ptr,
        null_mut(),
        0,
    );
    // GTK unrealizes the children before it emits "destroy".
    let release = close_surfaces as *const c_void;
    let refresh = refresh_surfaces as *const c_void;
    for (signal, callback) in [
        (c"unrealize", release),
        (c"map", refresh),
        (c"unmap", refresh),
        (c"window-state-event", refresh),
        (c"notify::scale-factor", refresh),
    ] {
        const SWAPPED: u32 = 1 << 1;
        g_signal_connect_data(
            window,
            signal.as_ptr(),
            callback,
            id.0 as Ptr,
            null_mut(),
            SWAPPED,
        );
    }
    super::frames::watch(window);
    let observes = model.observes_window_events();
    let screen = gtk_widget_get_screen(window);
    if observes {
        model.monitors_changed(&monitors(screen));
    }
    content::start(
        model,
        WAKE.with(|wake| {
            wake.handle(move |queue| unsafe {
                // A stream of wakes must not keep GTK from painting.
                let priority = if queue.wake_only() { 200 } else { 100 };
                g_idle_add_full(priority, redraw, id.0 as Ptr, None) != 0
            })
        }),
    );
    // Tray windows can be restored even without an application event observer.
    for (signal, callback) in [
        (c"unmap", unmapped as *const c_void),
        (c"window-state-event", window_state as *const c_void),
    ] {
        g_signal_connect_data(
            window,
            signal.as_ptr(),
            callback,
            id.0 as Ptr,
            null_mut(),
            0,
        );
    }
    if !observes {
        return;
    }
    g_signal_connect_object(
        screen,
        c"monitors-changed".as_ptr(),
        monitors_changed as *const c_void,
        window,
        0,
    );
    if let Some(bounds) = model
        .initial_window_bounds()
        .filter(|r| content::valid_bounds(*r))
    {
        place(window, bounds, true);
    } else {
        let (w, h) = model.size();
        gtk_window_set_default_size(window, w, h + menu::height(window));
    }
    gtk_scrolled_window_set_policy(scroller, 3, 3); // GTK_POLICY_EXTERNAL
    // GTK would give it the first focus, and keys reach the application only
    // while no widget has it. Controls still take the focus as before.
    gtk_widget_set_can_focus(scroller, 0);
    let im = gtk_im_multicontext_new();
    INPUT.with(|slot| {
        *slot.borrow_mut() = Some(Input {
            window,
            im,
            held: HashSet::new(),
            window_press: Default::default(),
            grabbed: false,
            size: (0, 0, 0),
            windowed: None,
            restore: None,
            active: false,
            text: Default::default(),
        })
    });
    gtk_widget_add_events(
        window,
        (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11) | (1 << 14),
    );
    for (instance, signal, callback) in [
        (im, c"commit", commit as *const c_void),
        (im, c"preedit-changed", preedit as *const c_void),
        (window, c"size-allocate", geometry as *const c_void),
        (window, c"configure-event", configured as *const c_void),
        (window, c"map", mapped as *const c_void),
        (
            window,
            c"notify::scale-factor",
            scale_changed as *const c_void,
        ),
        (window, c"focus-in-event", focus_in as *const c_void),
        (window, c"focus-out-event", focus_out as *const c_void),
        (window, c"grab-broken-event", cancel as *const c_void),
    ] {
        g_signal_connect_data(
            instance,
            signal.as_ptr(),
            callback,
            id.0 as Ptr,
            null_mut(),
            0,
        );
    }
}

unsafe extern "C" fn close_surfaces(data: Ptr) {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut()
                && let Some(host) = slot.as_mut()
            {
                surface::close(&mut *host.model);
            }
        })
    });
}

// Connected with the window ID first, because each signal has other arguments.
unsafe extern "C" fn refresh_surfaces(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        if surface::empty() {
            return;
        }
        let delivered = HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                return false;
            };
            if let Some(host) = slot.as_mut() {
                let (shown, scale) = surface_state(host.window);
                if shown || !crate::gtk_shared::remapping() {
                    surface::refresh(&mut *host.model, shown, scale);
                }
            }
            true
        });
        if !delivered {
            content::request_redraw();
        }
    });
    0
}

pub(super) unsafe fn surface_state(window: Ptr) -> (bool, f64) {
    let scale = gtk_widget_get_scale_factor(window);
    (shown(window, None), f64::from(scale))
}

pub(super) fn stop() {
    // A window that was never realized has not closed its surfaces yet.
    unsafe { close_surfaces(WINDOWS.with(Windows::current).0 as Ptr) };
    super::frames::close();
    WAKE.with(WakeQueue::close);
    content::stop();
    if let Some(input) = INPUT.with(|slot| slot.borrow_mut().take()) {
        unsafe { g_object_unref(input.im) };
        emit(WindowEvent::Closed, false);
    }
}
fn emit(event: WindowEvent, render: bool) -> bool {
    let handled = HOST.with(|slot| {
        let Ok(mut host) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = host.as_mut() else {
            return false;
        };
        let result = host.model.window_event(event);
        unsafe {
            if render {
                host.render();
            } else {
                super::frames::sync(host);
            }
        }
        result
    });
    unsafe { text_input::sync() };
    handled
}

/// Details of the event that `emit` delivers next.
fn detail(tell: impl FnOnce(&mut dyn Application)) {
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            tell(&mut *host.model);
        }
    });
}
unsafe fn shown(window: Ptr, new_state: Option<u32>) -> bool {
    const WITHDRAWN_OR_ICONIFIED: u32 = (1 << 0) | (1 << 1);
    let surface = gtk_widget_get_window(window);
    !surface.is_null()
        && gtk_widget_get_mapped(window) != 0
        && new_state.unwrap_or_else(|| gdk_window_get_state(surface)) & WITHDRAWN_OR_ICONIFIED == 0
}

unsafe fn area(window: Ptr, new_state: Option<u32>) {
    let surface = gtk_widget_get_window(window);
    let visible = shown(window, new_state);
    // A size allocation can run after unmap and before the new map.
    if !visible && (crate::gtk_shared::remapping() || fullscreen::pending()) {
        return;
    }
    let bounds = visible
        .then(|| {
            // Do not rely on XDG_SESSION_TYPE. A Wayland login can host XWayland.
            let x11 = g_type_from_name(c"GdkX11Display".as_ptr());
            if x11 == 0 || g_type_check_instance_is_a(gdk_window_get_display(surface), x11) == 0 {
                return None;
            }
            let (mut x, mut y) = (0, 0);
            if gdk_window_get_origin(surface, &mut x, &mut y) == 0 {
                return None;
            }
            let (left, top) = chrome::content_offset(window);
            let content = chrome::content_widget(window);
            Some(Area::x11(
                [
                    x + left,
                    y + top,
                    gtk_widget_get_allocated_width(content),
                    gtk_widget_get_allocated_height(content),
                ],
                gtk_widget_get_scale_factor(window),
            ))
        })
        .flatten();
    report_area(Area::new(visible, bounds));
}

unsafe extern "C" fn mapped(window: Ptr, data: Ptr) {
    in_window(WindowId(data as usize), || {
        area(window, None);
    });
}
unsafe extern "C" fn unmapped(window: Ptr, data: Ptr) {
    in_window(WindowId(data as usize), || {
        if !crate::gtk_shared::remapping() {
            fullscreen::cancel(window);
            if INPUT.with(|s| s.borrow().is_some()) {
                report_area(Area::new(false, None));
            }
        }
    });
}
unsafe extern "C" fn configured(window: Ptr, _: Ptr, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        area(window, None);
        0
    })
    .unwrap_or(0)
}

unsafe extern "C" fn geometry(window: Ptr, _: Ptr, data: Ptr) {
    in_window(WindowId(data as usize), || {
        if fullscreen::pending() {
            return;
        }
        area(window, None);
        let content = chrome::content_widget(window);
        let size = (
            gtk_widget_get_allocated_width(content),
            gtk_widget_get_allocated_height(content),
            gtk_widget_get_scale_factor(window),
        );
        let previous = INPUT.with(|slot| {
            let mut slot = slot.borrow_mut();
            let input = slot.as_mut()?;
            if input.size != size && !limits::large(window) && !crate::gtk_shared::remapping() {
                input.windowed = Some([0, 0, size.0, size.1]);
            }
            Some(std::mem::replace(&mut input.size, size))
        });
        if previous.is_some_and(|old| old != size) {
            // GTK drops layout requests made while it allocates, so the
            // application renders for its new size after this pass.
            g_idle_add_full(100, resized, data, None);
        }
    });
}
unsafe extern "C" fn resized(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        if fullscreen::pending() {
            return;
        }
        let Some((width, height, scale)) =
            INPUT.with(|slot| slot.borrow().as_ref().map(|s| s.size))
        else {
            return;
        };
        emit(
            WindowEvent::Resized {
                width,
                height,
                scale: f64::from(scale),
            },
            true,
        );
    });
    0
}
unsafe extern "C" fn scale_changed(window: Ptr, _: Ptr, data: Ptr) {
    geometry(window, null_mut(), data);
}
unsafe extern "C" fn focus_in(window: Ptr, _: Ptr, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        if let Some(im) = INPUT.with(|s| s.borrow().as_ref().map(|i| i.im)) {
            gtk_im_context_set_client_window(im, gtk_widget_get_window(window));
            set_active(true);
            if !crate::raw_keyboard::applied() {
                gtk_im_context_focus_in(im);
            }
        }
        emit(WindowEvent::Focused(true), false);
        0
    })
    .unwrap_or(0)
}
fn set_active(active: bool) {
    INPUT.with(|s| {
        if let Some(input) = s.borrow_mut().as_mut() {
            input.active = active;
        }
    });
}

/// Run [`sync_raw_keyboard`] after the render that changed the view.
pub(super) unsafe fn schedule_raw_keyboard() {
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    g_idle_add_full(100, apply_raw_keyboard, id, None);
}

unsafe extern "C" fn apply_raw_keyboard(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || sync_raw_keyboard());
    0
}

/// Take the input method off the window, or give it back, as the view asks.
/// Native editors have their own and keep it.
unsafe fn sync_raw_keyboard() {
    let Some((im, active)) = INPUT.with(|s| s.borrow().as_ref().map(|i| (i.im, i.active))) else {
        return;
    };
    let Some(wanted) = HOST.with(|slot| Some(slot.try_borrow().ok()?.as_ref()?.ui.raw_keyboard))
    else {
        return;
    };
    // Recorded first, so what the input method sends below is dropped.
    match crate::raw_keyboard::change(wanted) {
        Some(true) => {
            let composed = text_input::preedit(im).is_some_and(|(value, _)| !value.is_empty());
            gtk_im_context_reset(im);
            gtk_im_context_focus_out(im);
            if composed {
                emit(WindowEvent::ImePreedit(String::new()), false);
            }
        }
        Some(false) if active => {
            INPUT.with(|s| {
                if let Some(input) = s.borrow_mut().as_mut() {
                    input.text.forget_area();
                }
            });
            gtk_im_context_focus_in(im);
            text_input::sync();
        }
        _ => {}
    }
}

unsafe extern "C" fn focus_out(_: Ptr, _: Ptr, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        crate::menu_key::forget();
        if let Some(im) = INPUT.with(|s| {
            s.borrow_mut().as_mut().map(|i| {
                i.held.clear();
                i.active = false;
                i.text.forget_area();
                i.im
            })
        }) {
            gtk_im_context_reset(im);
            gtk_im_context_focus_out(im);
        }
        emit(WindowEvent::Focused(false), false);
        0
    })
    .unwrap_or(0)
}
unsafe extern "C" fn cancel(_: Ptr, _: Ptr, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        INPUT.with(|slot| {
            if let Some(input) = slot.borrow_mut().as_mut() {
                input.window_press.cancel();
                input.grabbed = false;
            }
        });
        emit(WindowEvent::CancelInput, false);
        0
    })
    .unwrap_or(0)
}
unsafe extern "C" fn commit(_: Ptr, text: Str, data: Ptr) {
    in_window(WindowId(data as usize), || {
        if crate::raw_keyboard::applied() {
            return;
        }
        emit(
            WindowEvent::ImeCommit(CStr::from_ptr(text).to_string_lossy().into_owned()),
            false,
        );
    });
}
/// Commit the text composed in an app-drawn input, before the focus leaves it.
pub(super) unsafe fn commit_marked() {
    let Some(im) = INPUT.with(|slot| slot.borrow().as_ref().map(|input| input.im)) else {
        return;
    };
    if !crate::raw_keyboard::applied()
        && text_input::preedit(im).is_some_and(|(value, _)| !value.is_empty())
    {
        // Input methods commit when they lose the focus.
        gtk_im_context_focus_out(im);
        gtk_im_context_focus_in(im);
    }
}
unsafe extern "C" fn preedit(im: Ptr, data: Ptr) {
    in_window(WindowId(data as usize), || {
        if crate::raw_keyboard::applied() {
            return;
        }
        if let Some((value, selection)) = text_input::preedit(im) {
            if !value.is_empty() {
                detail(|app| app.ime_selection(selection));
            }
            emit(WindowEvent::ImePreedit(value), false);
        }
    });
}

#[repr(C)]
struct KeyEventHeader {
    kind: i32,
    window: Ptr,
    send_event: i8,
}

/// The start of `GdkEventCrossing`, which has no accessors.
#[repr(C)]
struct Crossing {
    kind: i32,
    window: Ptr,
    send_event: i8,
    subwindow: Ptr,
    time: u32,
    at: [f64; 4],
    mode: i32,
    detail: i32,
}

/// Whether the pointer went out of the window. GDK also reports a leave of the
/// top window when the pointer enters a widget in it, and when a press on that
/// widget ends.
pub(super) unsafe fn left_window(event: Ptr, root: Ptr) -> bool {
    const LEAVE: i32 = 11;
    const INFERIOR: i32 = 2;
    gdk_event_get_event_type(event) == LEAVE
        && gdk_event_get_window(event) == root
        && (*event.cast::<Crossing>()).detail != INFERIOR
}

/// The wheel steps of a scroll event, positive to the right and down. A smooth
/// wheel or a touchpad reports fractions of a step. None for an event that does
/// not move, such as the one that ends a touchpad gesture.
pub(super) unsafe fn scroll_steps(event: Ptr) -> Option<(f64, f64)> {
    let (mut dx, mut dy) = (0., 0.);
    // Each call answers for its own kind of event only.
    if gdk_event_get_scroll_deltas(event, &mut dx, &mut dy) == 0 {
        let mut direction = 0;
        if gdk_event_get_scroll_direction(event, &mut direction) == 0 {
            return None;
        }
        (dx, dy) = match direction {
            0 => (0., -1.),
            1 => (0., 1.),
            2 => (-1., 0.),
            3 => (1., 0.),
            _ => return None,
        };
    }
    (dx != 0. || dy != 0.).then_some((dx, dy))
}

unsafe fn focused_button_key(
    window: Ptr,
    focus: Ptr,
    event: Ptr,
    state: u32,
    code: &'static str,
) -> bool {
    // IBus and Fcitx mark events that they process or requeue. Fresh IME
    // events can fill the public hardware_keycode without a GDK scancode.
    const IME_HANDLED_OR_FORWARDED: u32 = (1 << 24) | (1 << 25);
    if gdk_event_get_scancode(event) == 0
        || (*event.cast::<KeyEventHeader>()).send_event != 0
        || state & IME_HANDLED_OR_FORWARDED != 0
        || gtk_widget_has_focus(focus) == 0
        // A GTK grab may redirect the key after this hook.
        || !gtk_window_group_get_current_grab(gtk_window_get_group(window)).is_null()
    {
        return false;
    }
    HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return false;
        };
        let Some(host) = slot.as_ref().filter(|host| host.window == window) else {
            return false;
        };
        let Some(index) = host.widgets.iter().position(|widget| *widget == focus) else {
            return false;
        };
        crate::physical_key::observes_focused_button(&*host.model, &host.ui.items[index].kind, code)
    })
}

/// A right click in the middle of the focused control, for the menu key and
/// Shift+F10. Text editors have the system's menu, and raw keys stay keys.
unsafe fn right_click_control(window: Ptr, focus: Ptr) -> bool {
    if focus.is_null()
        || focus == window
        || crate::raw_keyboard::applied()
        // A menu or another grab has the keys.
        || !gtk_window_group_get_current_grab(gtk_window_get_group(window)).is_null()
    {
        return false;
    }
    let control = HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return false;
        };
        let Some(host) = slot.as_ref().filter(|host| host.window == window) else {
            return false;
        };
        !host.ui.raw_keyboard
            && host
                .widgets
                .iter()
                .position(|widget| *widget == focus)
                .is_some_and(|index| {
                    !matches!(host.ui.items[index].kind, Kind::Field(_) | Kind::TextArea)
                })
    });
    let (mut x, mut y) = (0, 0);
    if !control
        || pointer::gtk_widget_translate_coordinates(
            focus,
            window,
            gtk_widget_get_allocated_width(focus) / 2,
            gtk_widget_get_allocated_height(focus) / 2,
            &mut x,
            &mut y,
        ) == 0
    {
        return false;
    }
    let (left, top) = chrome::content_offset(window);
    let (x, y) = (x - left, y - top);
    crate::menu_key::right_click([x, y], |kind| {
        if let PointerKind::Down(_) = kind {
            detail(|app| app.click_count(1));
        }
        emit(
            WindowEvent::Pointer {
                x: f64::from(x),
                y: f64::from(y),
                kind,
                modifiers: Modifiers::default(),
            },
            false,
        )
    })
}

unsafe fn window_press(root: Ptr, event: Ptr, kind: PointerKind) -> bool {
    let starts = kind == PointerKind::Down(0)
        && HOST.with(|slot| {
            let Ok(slot) = slot.try_borrow() else {
                return false;
            };
            let Some(host) = slot.as_ref() else {
                return false;
            };
            if host.ui.window_presses.is_empty() {
                return false;
            }
            let hit = gtk_get_event_widget(event);
            !hit.is_null()
                && host.widgets.iter().enumerate().any(|(i, &widget)| {
                    host.ui.uses_window_press(i)
                        && !widget.is_null()
                        && (widget == hit || gtk_widget_is_ancestor(hit, widget) != 0)
                })
        });
    let routed = INPUT.with(|s| {
        s.borrow_mut()
            .as_mut()
            .is_some_and(|i| i.window_press.route(kind, starts))
    });
    if routed && matches!(kind, PointerKind::Down(0) | PointerKind::Up(0)) {
        let seat = gdk_event_get_seat(event);
        if !seat.is_null() {
            if starts {
                // Grab the pointer only. The original event window may disappear.
                let grabbed =
                    gdk_seat_grab(seat, root, 1, 0, null_mut(), event, null_mut(), null_mut()) == 0;
                INPUT.with(|s| s.borrow_mut().as_mut().unwrap().grabbed = grabbed);
            } else if INPUT.with(|s| std::mem::take(&mut s.borrow_mut().as_mut().unwrap().grabbed))
            {
                gdk_seat_ungrab(seat);
            }
        }
    }
    routed
}

pub(super) unsafe fn route(event: Ptr) -> bool {
    let Some((window, im)) = INPUT.with(|s| s.borrow().as_ref().map(|i| (i.window, i.im))) else {
        return late_keys::route(event);
    };
    let source = gdk_event_get_window(event);
    let root = gtk_widget_get_window(window);
    if source.is_null() || root.is_null() || gdk_window_get_toplevel(source) != root {
        return false;
    }
    let kind = gdk_event_get_event_type(event);
    let mut state = 0;
    gdk_event_get_state(event, &mut state);
    let modifiers = Modifiers {
        shift: state & 1 != 0,
        control: state & 4 != 0,
        alt: state & 8 != 0,
        meta: state & ((1 << 26) | (1 << 28) | (1 << 6)) != 0,
    };
    if matches!(kind, 8 | 9) {
        // A key may come before the idle callback of the render.
        sync_raw_keyboard();
        let mut raw = 0;
        if gdk_event_get_keycode(event, &mut raw) == 0 {
            return false;
        }
        let focus = gtk_window_get_focus(window);
        let mut keyval = 0;
        gdk_event_get_keyval(event, &mut keyval);
        const MENU: u32 = 0xff67;
        const F10: u32 = 0xffc7;
        if crate::menu_key::key(
            u32::from(raw),
            kind == 8,
            crate::menu_key::holds(u32::from(raw)),
            crate::menu_key::requests(keyval == MENU, keyval == F10, modifiers),
            || right_click_control(window, focus),
        ) {
            return true;
        }
        let window_focus = focus.is_null() || focus == window;
        let code = crate::physical_key::evdev(raw.saturating_sub(8));
        let deliver = window_focus || focused_button_key(window, focus, event, state, code);
        let pressed = kind == 8;
        let repeat = INPUT.with(|s| {
            let mut state = s.borrow_mut();
            let held = &mut state.as_mut().unwrap().held;
            if pressed {
                deliver && !held.insert(raw)
            } else {
                held.remove(&raw);
                false
            }
        });
        if !deliver {
            return false;
        }
        let value = text_input::key_value(event);
        detail(|app| app.key_value(value.as_deref()));
        return emit(
            WindowEvent::Key {
                code,
                pressed,
                repeat,
                modifiers,
            },
            false,
        ) || (window_focus
            && !crate::raw_keyboard::applied()
            && gtk_im_context_filter_keypress(im, event) != 0);
    }
    let kind = match kind {
        3 | 10 => PointerKind::Move,
        11 if left_window(event, root) => PointerKind::Leave,
        4 | 7 => {
            let mut value = 0;
            if gdk_event_get_button(event, &mut value) == 0 {
                return false;
            }
            let button = match value {
                1 => 0,
                2 => 1,
                3 => 2,
                8 => 3,
                9 => 4,
                _ => return false,
            };
            if kind == 4 {
                PointerKind::Down(button)
            } else {
                PointerKind::Up(button)
            }
        }
        31 => {
            let Some((dx, dy)) = scroll_steps(event) else {
                return false;
            };
            PointerKind::Scroll {
                dx,
                dy,
                lines: true,
            }
        }
        _ => return false,
    };
    let (mut x, mut y) = (0., 0.);
    let (mut ox, mut oy) = (0, 0);
    gdk_event_get_root_coords(event, &mut x, &mut y);
    gdk_window_get_origin(root, &mut ox, &mut oy);
    let (left, top) = chrome::content_offset(window);
    (ox, oy) = (ox + left, oy + top);
    if let PointerKind::Down(button) = kind
        && let Some(count) = INPUT.with(|s| {
            let mut input = s.borrow_mut();
            let state = &mut input.as_mut()?.text;
            Some(text_input::click_count(state, event, button, (x, y)))
        })
    {
        detail(|app| app.click_count(count));
    }
    let routed = window_press(root, event, kind);
    emit(
        WindowEvent::Pointer {
            x: x - f64::from(ox),
            y: y - f64::from(oy),
            kind,
            modifiers,
        },
        false,
    ) || routed
}

unsafe extern "C" fn on_close(window: Ptr, _: Ptr, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        fullscreen::cancel(window);
        match content::close_requested() {
            content::Close::Default => 0,
            content::Close::Defer => 1,
            content::Close::Hide => {
                gtk_widget_hide(window);
                chrome::close_owned();
                1
            }
        }
    })
    .unwrap_or(0)
}
unsafe fn is_x11(screen: Ptr) -> bool {
    let kind = g_type_from_name(c"GdkX11Display".as_ptr());
    kind != 0 && g_type_check_instance_is_a(gdk_screen_get_display(screen), kind) != 0
}
unsafe fn monitors(screen: Ptr) -> Vec<Monitor> {
    let primary = gdk_screen_get_primary_monitor(screen);
    let x11 = is_x11(screen);
    (0..gdk_screen_get_n_monitors(screen))
        .map(|id| {
            let (mut bounds, mut work_area) = ([0; 4], [0; 4]);
            gdk_screen_get_monitor_geometry(screen, id, &mut bounds);
            gdk_screen_get_monitor_workarea(screen, id, &mut work_area);
            let scale = gdk_screen_get_monitor_scale_factor(screen, id).max(1);
            if x11 {
                bounds = Area::x11(bounds, scale);
                work_area = Area::x11(work_area, scale);
            }
            Monitor {
                id: i64::from(id),
                bounds,
                work_area,
                scale: scale as f32,
                primary: id == primary.max(0),
            }
        })
        .collect()
}
unsafe extern "C" fn monitors_changed(screen: Ptr, window: Ptr) {
    in_widget(window, || content::monitors(monitors(screen)));
}
unsafe fn place(window: Ptr, bounds: [i32; 4], initial: bool) {
    let x11 = is_x11(gtk_widget_get_screen(window));
    let scale = if x11 {
        gtk_widget_get_scale_factor(window).max(1)
    } else {
        1
    };
    let [x, y, w, h] = crate::limits::raise(bounds, f64::from(scale));
    // The bounds are the content's, below the menu bar.
    let bar = menu::height(window);
    let (w, h) = ((w / scale).max(1), (h / scale).max(1) + bar);
    let y = y - bar * scale;
    if initial {
        gtk_window_set_default_size(window, w, h);
    } else if !limits::resize_fixed(window, w, h) {
        gtk_window_resize(window, w, h);
    }
    if x11 {
        gtk_window_set_position(window, 0); // no forced centering
        gtk_window_set_gravity(window, 10); // GDK_GRAVITY_STATIC (client origin)
        gtk_window_move(window, x / scale, y / scale);
    }
}
