//! Keys of a window that starts to observe events after it opened. It has no
//! input context, and pointer and size events stay off.
use super::*;

pub(super) unsafe fn input(window: Id, event: Id) -> bool {
    let kind: usize = msg_send![event, type];
    let observes = HOST.with(|slot| {
        let slot = slot.try_borrow().ok();
        slot.is_some_and(|s| s.as_ref().is_some_and(|h| h.app.observes_window_events()))
    });
    // Key down and up. The field editor keeps its own keys.
    if !matches!(kind, 10 | 11) || !observes {
        return false;
    }
    let focus: Id = msg_send![window, firstResponder];
    if !focus.is_null() && msg_send![focus,isKindOfClass:class!(NSTextView)] {
        return false;
    }
    let flags: usize = msg_send![event, modifierFlags];
    let code: u16 = msg_send![event, keyCode];
    let repeat = kind == 10 && msg_send![event, isARepeat];
    let value = text_input::key_value(event, flags);
    detail(|app| app.key_value(value.as_deref()));
    emit(
        WindowEvent::Key {
            code: crate::physical_key::appkit(code),
            pressed: kind == 10,
            repeat,
            modifiers: Modifiers {
                shift: flags & (1 << 17) != 0,
                control: flags & (1 << 18) != 0,
                alt: flags & (1 << 19) != 0,
                meta: flags & (1 << 20) != 0,
            },
        },
        false,
    )
}
