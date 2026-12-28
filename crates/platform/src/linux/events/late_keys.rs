//! Keys of a window that starts to observe events after it opened. It has no
//! input method, and pointer and size events stay off.
use super::*;
use std::{cell::RefCell, collections::HashSet};

thread_local!(static HELD: RefCell<HashSet<u16>> = RefCell::default());

pub(super) unsafe fn route(event: Ptr) -> bool {
    let kind = gdk_event_get_event_type(event);
    if !matches!(kind, 8 | 9) {
        return false;
    }
    let Some(window) = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        host.model.observes_window_events().then_some(host.window)
    }) else {
        return false;
    };
    let source = gdk_event_get_window(event);
    let root = gtk_widget_get_window(window);
    if source.is_null() || root.is_null() || gdk_window_get_toplevel(source) != root {
        return false;
    }
    let focus = gtk_window_get_focus(window);
    let mut raw = 0;
    if !(focus.is_null() || focus == window) || gdk_event_get_keycode(event, &mut raw) == 0 {
        return false;
    }
    let mut state = 0;
    gdk_event_get_state(event, &mut state);
    let pressed = kind == 8;
    let repeat = HELD.with_borrow_mut(|held| {
        if pressed {
            !held.insert(raw)
        } else {
            held.remove(&raw);
            false
        }
    });
    let value = text_input::key_value(event);
    detail(|app| app.key_value(value.as_deref()));
    emit(
        WindowEvent::Key {
            code: crate::physical_key::evdev(raw.saturating_sub(8)),
            pressed,
            repeat,
            modifiers: Modifiers {
                shift: state & 1 != 0,
                control: state & 4 != 0,
                alt: state & 8 != 0,
                meta: state & ((1 << 26) | (1 << 28) | (1 << 6)) != 0,
            },
        },
        false,
    )
}
