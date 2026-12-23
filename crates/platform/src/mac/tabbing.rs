//! Tab and Shift+Tab reach every control, as on Windows and Linux. AppKit leaves
//! buttons out of its key view loop unless "Keyboard navigation" is on, and then
//! its own loop is used.
use super::*;

const TAB: u16 = 48;

/// The next place after `from` that takes the keyboard, going around.
fn step(takes: &[bool], from: Option<usize>, backward: bool) -> Option<usize> {
    let count = takes.len();
    (1..=count)
        .map(|distance| match (from, backward) {
            (Some(from), false) => (from + distance) % count,
            (Some(from), true) => (from + count - distance) % count,
            (None, false) => distance - 1,
            (None, true) => count - distance,
        })
        .find(|&index| takes[index])
}

/// The view that holds the keyboard for a native control.
unsafe fn responder(kind: &Kind, view: Id) -> Id {
    if matches!(kind, Kind::Tree(_) | Kind::TextArea) {
        msg_send![view, documentView]
    } else {
        view
    }
}

unsafe fn takes(kind: &Kind, view: Id) -> bool {
    let target = responder(kind, view);
    if target.is_null() || msg_send![target, isHiddenOrHasHiddenAncestor] {
        return false;
    }
    let accepts: bool = msg_send![target, acceptsFirstResponder];
    let control: bool = msg_send![target, respondsToSelector: sel!(isEnabled)];
    let enabled = !control || msg_send![target, isEnabled];
    // A label takes the keyboard for selection only.
    let label = msg_send![target, isKindOfClass: class!(NSTextField)] && {
        let editable: bool = msg_send![target, isEditable];
        !editable
    };
    accepts && enabled && !label
}

/// Move the keyboard from `focus`. False leaves the key to AppKit.
unsafe fn advance(focus: Id, backward: bool) -> bool {
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    if msg_send![app, isFullKeyboardAccessEnabled] {
        return false;
    }
    let found = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let from = host
            .ui
            .items
            .iter()
            .zip(&host.views)
            .position(|(item, &view)| {
                view == focus || unsafe { responder(&item.kind, view) } == focus
            });
        let takes: Vec<bool> = (host.ui.items.iter().zip(&host.views))
            .map(|(item, &view)| unsafe { self::takes(&item.kind, view) })
            .collect();
        let next = step(&takes, from, backward)?;
        Some((host.window, unsafe {
            responder(&host.ui.items[next].kind, host.views[next])
        }))
    });
    let Some((window, next)) = found else {
        return false;
    };
    msg_send![window, makeFirstResponder: next]
}

/// Tab typed into a single line field, after the input method has committed its
/// composition. A multiline field keeps the character.
pub(super) unsafe fn command(control: Id, command: Sel) -> bool {
    let backward = command == sel!(insertBacktab:);
    if !backward && command != sel!(insertTab:) {
        return false;
    }
    let editor: Id = msg_send![control, currentEditor];
    if !editor.is_null() && msg_send![editor, hasMarkedText] {
        return false;
    }
    advance(control, backward)
}

/// Tab pressed while a control without a text editor holds the keyboard.
pub(super) unsafe fn key(code: u16, flags: usize, focus: Id) -> bool {
    // Control, Option and Command.
    if code != TAB || flags & ((1 << 18) | (1 << 19) | (1 << 20)) != 0 {
        return false;
    }
    advance(focus, flags & (1 << 17) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_steps_over_what_cannot_take_the_keyboard_and_wraps() {
        let takes = [true, false, true, true];
        assert_eq!(step(&takes, Some(0), false), Some(2));
        assert_eq!(step(&takes, Some(3), false), Some(0));
        assert_eq!(step(&takes, Some(2), true), Some(0));
        assert_eq!(step(&takes, Some(0), true), Some(3));
        assert_eq!(step(&takes, None, false), Some(0));
        assert_eq!(step(&takes, None, true), Some(3));
        assert_eq!(step(&[], None, false), None);
        assert_eq!(step(&[false], Some(0), false), None);
    }

    #[test]
    fn buttons_take_the_keyboard_and_labels_and_disabled_controls_do_not() {
        autoreleasepool(|_| unsafe {
            let kind = Kind::Btn(Button::Normal);
            let button = make(class!(NSButton), frame(0., 0., 80., 30.));
            assert!(takes(&kind, button));
            let _: () = msg_send![button, setEnabled: false];
            assert!(!takes(&kind, button));
            let label = make(class!(NSTextField), frame(0., 0., 80., 30.));
            let _: () = msg_send![label, setEditable: false];
            let _: () = msg_send![label, setSelectable: true];
            assert!(!takes(&kind, label));
            let _: () = msg_send![label, setEditable: true];
            assert!(takes(&kind, label));
        });
    }
}
