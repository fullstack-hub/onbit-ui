//! Keys that the application takes before the menu bar. See
//! [`Application::takes_keys_before_menus`].
use super::*;

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct State {
    /// The last key press that the application had, by its address and time.
    offered: Option<(usize, f64)>,
    /// Keys pressed while the application took them first.
    pub(super) held: Vec<u16>,
}

fn takes() -> bool {
    HOST.with(|slot| {
        slot.try_borrow().is_ok_and(|slot| {
            slot.as_ref().is_some_and(|host| {
                host.app.observes_window_events() && host.app.takes_keys_before_menus()
            })
        })
    })
}

/// Offer a shortcut to the application. Whether it used the key.
pub(in crate::mac) unsafe fn before_menus(window: Id, event: Id) -> bool {
    let kind: usize = msg_send![event, type];
    kind == 10
        && INPUT.with(|input| input.borrow().is_some())
        && takes()
        && first_offer(event)
        && input(window, event)
}

/// Whether the application has not had this key press yet. AppKit asks the
/// window about a shortcut before it sends the event, and once more about a
/// key that the window left unused.
pub(in crate::mac) unsafe fn first_offer(event: Id) -> bool {
    let kind: usize = msg_send![event, type];
    if kind != 10 {
        return true;
    }
    let press = Some((event as usize, msg_send![event, timestamp]));
    INPUT.with(|input| {
        let mut input = input.borrow_mut();
        let Some(input) = input.as_mut() else {
            return true;
        };
        std::mem::replace(&mut input.menu_keys.offered, press) != press
    })
}

/// AppKit drops the release of a key while Command is down. Report it before
/// the release of Command.
pub(super) fn track(code: u16, kind: usize, modifiers: Modifiers) {
    let takes = kind == 10 && takes();
    let released = INPUT.with(|input| {
        let mut input = input.borrow_mut();
        let Some(input) = input.as_mut() else {
            return Vec::new();
        };
        let held = &mut input.menu_keys.held;
        if kind == 12 {
            // Left and right Command.
            return if matches!(code, 54 | 55) && !modifiers.meta {
                std::mem::take(held)
            } else {
                Vec::new()
            };
        }
        held.retain(|key| *key != code);
        if takes {
            held.push(code);
        }
        Vec::new()
    });
    for code in released {
        let event = WindowEvent::Key {
            code: crate::physical_key::appkit(code),
            pressed: false,
            repeat: false,
            modifiers,
        };
        Typed { event, value: None }.send();
    }
}
