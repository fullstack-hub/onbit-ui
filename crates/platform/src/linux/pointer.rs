use super::*;
use crate::pointer::{Event, Pointer};
use std::cell::Cell;

thread_local! {
    /// The input event that the application is handling, before GTK sees it.
    static DELIVERING: Cell<Ptr> = const { Cell::new(null_mut()) };
    /// The button that a scroll bar holds.
    static ON_BAR: Cell<Option<u32>> = const { Cell::new(None) };
}

/// A copy of the event that opens a menu. The application hears a press or a
/// key before GTK does, when GTK has no current event yet. The caller frees it.
pub(crate) unsafe fn trigger_event() -> Ptr {
    let current = gtk_get_current_event();
    let delivering = DELIVERING.get();
    if current.is_null() && !delivering.is_null() {
        return gdk_event_copy(delivering);
    }
    current
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_handler_set(
        callback: unsafe extern "C" fn(Ptr, Ptr),
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    );
    fn gdk_event_get_keyval(event: Ptr, key: *mut u32) -> i32;
    fn gdk_event_get_keycode(event: Ptr, keycode: *mut u16) -> i32;
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
    fn gdk_event_get_event_type(event: Ptr) -> i32;
    fn gdk_event_get_window(event: Ptr) -> Ptr;
    fn gdk_event_get_button(event: Ptr, button: *mut u32) -> i32;
    fn gdk_event_get_root_coords(event: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_window_get_toplevel(window: Ptr) -> Ptr;
    fn gdk_window_get_origin(window: Ptr, x: *mut i32, y: *mut i32) -> i32;
    fn gdk_window_get_user_data(window: Ptr, data: *mut Ptr);
    fn gdk_event_copy(event: Ptr) -> Ptr;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    pub(super) fn gtk_window_get_focus(win: Ptr) -> Ptr;
    pub(super) fn gtk_widget_grab_focus(w: Ptr);
    fn gtk_main_do_event(event: Ptr);
    fn gtk_get_current_event() -> Ptr;
    pub(super) fn gtk_widget_get_window(widget: Ptr) -> Ptr;

    fn gtk_widget_add_events(widget: Ptr, events: i32);
    pub(super) fn gtk_widget_translate_coordinates(
        source: Ptr,
        target: Ptr,
        x: i32,
        y: i32,
        target_x: *mut i32,
        target_y: *mut i32,
    ) -> i32;
}

const POINTER: Field<RefCell<Pointer>> = Field::new(|state| &state.pointer);

pub(super) unsafe fn install() {
    gdk_event_handler_set(handle, null_mut(), None);
}

pub(super) unsafe fn watch(window: Ptr) {
    const MOTION: i32 = 1 << 2;
    // Presses on the window itself reach drag regions.
    const BUTTONS: i32 = (1 << 8) | (1 << 9);
    const ENTER: i32 = 1 << 12;
    const LEAVE: i32 = 1 << 13;
    const SCROLL: i32 = 1 << 21;
    const SMOOTH_SCROLL: i32 = 1 << 23;
    gtk_widget_add_events(
        window,
        MOTION | BUTTONS | ENTER | LEAVE | SCROLL | SMOOTH_SCROLL,
    );
}

unsafe extern "C" fn handle(event: Ptr, _: Ptr) {
    // Motion, buttons, entry and exit can change the requested shape.
    let moved = matches!(gdk_event_get_event_type(event), 3..=7 | 10 | 11);
    let source = gdk_event_get_window(event);
    let mut widget = null_mut();
    if !source.is_null() {
        gdk_window_get_user_data(gdk_window_get_toplevel(source), &mut widget);
    }
    // Presses, releases, keys and touches can open a menu. A menu runs a loop
    // of its own, which delivers events through here again.
    let input = matches!(gdk_event_get_event_type(event), 4..=9 | 37..=40);
    let outer = DELIVERING.replace(if input { event } else { null_mut() });
    let handled = WINDOWS
        .with(|windows| {
            let id = windows.id_for_native(widget as usize)?;
            windows.scope(id, || {
                // Hide before a press can enter a nested GTK menu loop.
                if matches!(gdk_event_get_event_type(event), 4..=6 | 31) {
                    HOST.with(|slot| {
                        if let Ok(mut slot) = slot.try_borrow_mut()
                            && let Some(host) = slot.as_mut()
                        {
                            host.tip.hide();
                        }
                    });
                }
                cues::event(widget, event);
                if on_bar(event) {
                    return false;
                }
                field_events::press(event);
                chrome::pointer(event) || events::route(event) || route(event) || scroll::key(event)
            })
        })
        .unwrap_or(false);
    DELIVERING.set(outer);
    // A release in a menu's own window ends a menu key too.
    let mut key = 0;
    if gdk_event_get_event_type(event) == 9 && gdk_event_get_keycode(event, &mut key) != 0 {
        crate::menu_key::release(u32::from(key));
    }
    if !handled {
        gtk_main_do_event(event);
    }
    // After GTK, so that the requested shape is the one that remains.
    if moved {
        follow(widget, event);
    }
}

/// Whether an event belongs to a scroll bar: a press on it, and the pointer
/// until the release. Neither the application nor the focus hears of these.
unsafe fn on_bar(event: Ptr) -> bool {
    let kind = gdk_event_get_event_type(event);
    let mut button = 0;
    let presses = matches!(kind, 4..=7) && gdk_event_get_button(event, &mut button) != 0;
    let on = presses && kind != 7 && indicators::takes(event);
    let (held, bar) = hold(ON_BAR.get(), kind, button, on);
    ON_BAR.set(held);
    bar
}

/// The button that a bar holds after an event, and whether the event is its own.
fn hold(held: Option<u32>, kind: i32, button: u32, on: bool) -> (Option<u32>, bool) {
    match (kind, held) {
        (4, None) if on => (Some(button), true),
        // A release that went elsewhere.
        (4, Some(of)) if of == button => (on.then_some(button), on),
        (7, Some(of)) if of == button => (None, true),
        // GDK_GRAB_BROKEN
        (35, _) => (None, false),
        (3..=7 | 10 | 11, Some(_)) => (held, true),
        _ => (held, false),
    }
}

unsafe fn follow(widget: Ptr, event: Ptr) {
    WINDOWS.with(|windows| {
        let Some(id) = windows.id_for_native(widget as usize) else {
            return;
        };
        windows.scope(id, || {
            HOST.with(|slot| {
                if let Ok(mut slot) = slot.try_borrow_mut()
                    && let Some(host) = slot.as_mut()
                {
                    cursor::refresh(host.window, host.overlay, &host.ui, host.size);
                    let left = events::left_window(event, gtk_widget_get_window(host.window));
                    host.pointer = position(host, event).filter(|&(x, y)| {
                        let (w, h) = host.size;
                        !left && x >= 0 && x < w && y >= 0 && y < h
                    });
                    let mut state = 0;
                    gdk_event_get_state(event, &mut state);
                    let over =
                        crate::tooltip_point(host.pointer, gdk_event_get_event_type(event), state);
                    host.tip.update(host.overlay, &host.ui, over);
                    host.hover();
                }
            })
        });
    });
}

/// Where in the view an event happened.
unsafe fn position(host: &Host, event: Ptr) -> Option<(i32, i32)> {
    let window = gtk_widget_get_window(host.window);
    let source = gdk_event_get_window(event);
    if source.is_null() || window.is_null() || gdk_window_get_toplevel(source) != window {
        return None;
    }
    let (mut x, mut y) = (0., 0.);
    if gdk_event_get_root_coords(event, &mut x, &mut y) == 0 {
        return None;
    }
    let (mut origin_x, mut origin_y) = (0, 0);
    gdk_window_get_origin(window, &mut origin_x, &mut origin_y);
    let (mut offset_x, mut offset_y) = (0, 0);
    if gtk_widget_translate_coordinates(
        host.overlay,
        host.window,
        0,
        0,
        &mut offset_x,
        &mut offset_y,
    ) == 0
    {
        return None;
    }
    Some((
        (x - f64::from(origin_x) - f64::from(offset_x)).floor() as i32,
        (y - f64::from(origin_y) - f64::from(offset_y)).floor() as i32,
    ))
}

unsafe fn route(event: Ptr) -> bool {
    let kind = gdk_event_get_event_type(event);
    if kind == 8 {
        use onbit_core::forms::ChoiceKey;
        let mut keyval = 0;
        if gdk_event_get_keyval(event, &mut keyval) == 0 {
            return false;
        }
        if screen_gaps::select_key(event, keyval) {
            return true;
        }
        // Home and End, also of the keypad, without modifiers.
        let mut state = 0;
        gdk_event_get_state(event, &mut state);
        let end = matches!(keyval, 0xff50 | 0xff57 | 0xff95 | 0xff9c)
            && state & (1 | 4 | 8 | (1 << 6) | (1 << 26) | (1 << 28)) == 0;
        if matches!(keyval, 0xff51..=0xff54) || end {
            let target = HOST.with(|slot| {
                let borrowed = slot.try_borrow().ok()?;
                let host = borrowed.as_ref()?;
                let source = gdk_event_get_window(event);
                if source.is_null()
                    || gdk_window_get_toplevel(source) != gtk_widget_get_window(host.window)
                {
                    return None;
                }
                let focus = gtk_window_get_focus(host.window);
                let index = host.widgets.iter().position(|w| *w == focus)?;
                let next = if end {
                    host.ui
                        .end_radio(index, matches!(keyval, 0xff57 | 0xff9c))?
                } else {
                    host.ui
                        .adjacent_radio(index, matches!(keyval, 0xff53 | 0xff54))?
                };
                Some(host.widgets[next])
            });
            if let Some(target) = target {
                g_object_ref(target);
                gtk_widget_grab_focus(target);
                clicked(target, null_mut());
                g_object_unref(target);
                return true;
            }
        }
        let key = match keyval {
            0xff52 => ChoiceKey::Up,
            0xff54 => ChoiceKey::Down,
            0xff1b => ChoiceKey::Dismiss,
            0xff0d | 0xff8d => ChoiceKey::Confirm,
            _ => return false,
        };
        let target = HOST.with(|slot| {
            let b = slot.try_borrow().ok()?;
            let h = b.as_ref()?;
            let source = gdk_event_get_window(event);
            if source.is_null()
                || gdk_window_get_toplevel(source) != gtk_widget_get_window(h.window)
            {
                return None;
            }
            let focus = gtk_window_get_focus(h.window);
            let i = h.widgets.iter().position(|w| *w == focus);
            if i.is_some_and(|i| {
                h.fields.contains(&i) || matches!(h.ui.items[i].kind, Kind::Range(_))
            }) || h.fields.iter().any(|&i| {
                matches!(h.ui.items[i].kind, Kind::TextArea)
                    && editing::owns_focus(h.widgets[i], focus)
            }) {
                return None;
            }
            Some(h.widgets[h.ui.choice_key(key, i)?])
        });
        if let Some(target) = target {
            if matches!(key, ChoiceKey::Dismiss | ChoiceKey::Confirm) {
                clicked(target, null_mut())
            } else {
                gtk_widget_grab_focus(target)
            }
            return true;
        }
        return false;
    }
    let pointer_event = match kind {
        3 | 10 | 11 => Event::Move,
        4..=7 => {
            let mut button = 0;
            if gdk_event_get_button(event, &mut button) == 0 || button != 1 {
                return false;
            }
            if kind == 7 { Event::Up } else { Event::Down }
        }
        31 => match events::scroll_steps(event) {
            Some((_, y)) if y != 0. => Event::Wheel(y),
            _ => return false,
        },
        35 => {
            // GDK_GRAB_BROKEN
            POINTER.with(|p| *p.borrow_mut() = Pointer::default());
            return false;
        }
        _ => return false,
    };
    HOST.with(|slot| {
        let Ok(mut borrow) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = borrow.as_mut() else {
            return false;
        };
        let Some((x, y)) = position(host, event) else {
            return false;
        };
        let (w, h) = host.size;
        let inside = x >= 0 && x < w && y >= 0 && y < h;
        let pointer_event = if !inside {
            match pointer_event {
                Event::Down | Event::Wheel(_) => return false,
                Event::Move => Event::Leave,
                other => other,
            }
        } else {
            pointer_event
        };
        if matches!(pointer_event, Event::Down) {
            let mut state = 0;
            gdk_event_get_state(event, &mut state);
            let modifiers = onbit_core::Modifiers {
                shift: state & 1 != 0,
                control: state & 4 != 0,
                alt: state & 8 != 0,
                meta: state & ((1 << 26) | (1 << 28) | (1 << 6)) != 0,
            };
            // GTK reports a double click after the two presses, as one more.
            let plain = !(modifiers.shift || modifiers.control || modifiers.meta);
            let clicks = match kind {
                4 => 1,
                _ if plain => 2,
                _ => 0,
            };
            POINTER.with(|p| p.borrow_mut().pressing(modifiers, clicks));
        }
        let update = POINTER.with(|p| p.borrow_mut().update(&host.ui, pointer_event, x, y));
        if update.blur {
            gtk_window_set_focus(host.window, null_mut());
        }
        if let Some(action) = update.action {
            host.commit_fields();
            host.model.dispatch(&action);
            host.dispatched += 1;
            host.render();
            if let Some(i) = host.ui.choice_focus(action.key()) {
                gtk_widget_grab_focus(host.widgets[i]);
            }
        }
        update.consume
    })
}

#[cfg(test)]
mod tests {
    use super::hold;

    #[test]
    fn a_scroll_bar_keeps_the_pointer_until_the_release() {
        // Not on a bar.
        assert_eq!(hold(None, 4, 1, false), (None, false));
        assert_eq!(hold(None, 3, 0, false), (None, false));
        // The press, the motion and the release are of the bar.
        assert_eq!(hold(None, 4, 1, true), (Some(1), true));
        assert_eq!(hold(Some(1), 3, 0, false), (Some(1), true));
        assert_eq!(hold(Some(1), 7, 3, false), (Some(1), true));
        assert_eq!(hold(Some(1), 7, 1, false), (None, true));
        // The wheel and keys stay with the application.
        assert_eq!(hold(Some(1), 31, 0, false), (Some(1), false));
        assert_eq!(hold(Some(1), 8, 0, false), (Some(1), false));
        // A lost release does not hold the pointer for good.
        assert_eq!(hold(Some(1), 35, 0, false), (None, false));
        assert_eq!(hold(Some(1), 4, 1, false), (None, false));
    }
}
