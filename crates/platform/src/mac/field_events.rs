//! Keys and focus of declared fields, and presses on focusable surfaces.
use super::*;
use onbit_core::{FieldKey, FieldKeyPress, FocusRequest, Modifiers};
use std::ffi::c_void;

pub(super) fn schedule() {
    let id = WINDOWS.with(Windows::current).0 as *mut c_void;
    events::schedule(id, check_later, false);
}

extern "C" fn check_later(data: *mut c_void) {
    in_window(WindowId(data as usize), || unsafe {
        autoreleasepool(|_| check());
    });
}

/// The declared field that has the focus.
unsafe fn focused(host: &Host) -> Option<String> {
    let first: Id = msg_send![host.window, firstResponder];
    if first.is_null() {
        return None;
    }
    let (key, ..) = host.fields.iter().find(|&&(_, view, multiline)| {
        if multiline {
            return first == editing::editor(view);
        }
        let editor: Id = msg_send![view, currentEditor];
        first == view || first == editor
    })?;
    host.ui.reports_field_events(key).then(|| key.clone())
}

unsafe fn check() {
    HOST.with(|slot| {
        let Ok(mut borrow) = slot.try_borrow_mut() else {
            return schedule();
        };
        let Some(host) = borrow.as_mut() else { return };
        let changes = crate::field_events::moved(focused(host).as_deref());
        if changes.is_empty() {
            return;
        }
        host.commit_fields();
        crate::field_events::report(&mut *host.app, &changes);
        host.render();
    });
}

fn press_for(code: u16, flags: usize) -> Option<FieldKeyPress> {
    let key = match code {
        53 => FieldKey::Escape,
        36 | 76 => FieldKey::Enter,
        126 => FieldKey::ArrowUp,
        125 => FieldKey::ArrowDown,
        51 => FieldKey::Backspace,
        _ => return None,
    };
    let modifiers = Modifiers {
        shift: flags & (1 << 17) != 0,
        control: flags & (1 << 18) != 0,
        alt: flags & (1 << 19) != 0,
        meta: flags & (1 << 20) != 0,
    };
    Some(FieldKeyPress { key, modifiers })
}

/// The text system asks its delegate to run a command, after the input method
/// has taken what it needs of the key. True consumes the command.
pub(super) unsafe fn command(sender: Id) -> bool {
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    let event: Id = msg_send![app, currentEvent];
    if event.is_null() {
        return false;
    }
    let kind: usize = msg_send![event, type];
    if kind != 10 {
        return false;
    }
    let code: u16 = msg_send![event, keyCode];
    let flags: usize = msg_send![event, modifierFlags];
    let Some(press) = press_for(code, flags) else {
        return false;
    };
    HOST.with(|slot| {
        let Ok(mut borrow) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = borrow.as_mut() else {
            return false;
        };
        let found = host.fields.iter().find(|&&(_, view, multiline)| {
            sender
                == if multiline {
                    editing::editor(view)
                } else {
                    view
                }
        });
        let Some((key, view, multiline)) = found.cloned() else {
            return false;
        };
        if !host.ui.reports_field_events(&key) {
            return false;
        }
        let editor: Id = if multiline {
            sender
        } else {
            msg_send![view, currentEditor]
        };
        if !editor.is_null() && msg_send![editor, hasMarkedText] {
            return false;
        }
        if press.key == FieldKey::Backspace {
            let empty = screen_gaps::is_empty(if editor.is_null() { view } else { editor });
            if !empty {
                return false;
            }
        }
        // The render may remove the view that AppKit is still editing.
        let pinned: Id = msg_send![view, retain];
        let _: Id = msg_send![pinned, autorelease];
        host.commit_fields();
        let handled = host.app.field_key(&key, press);
        if handled {
            host.render();
        }
        handled
    })
}

/// A press that lands on a focusable surface moves the focus there, before the
/// application hears of the press.
pub(super) unsafe fn press(window: Id, event: Id) {
    let name = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        if host.window != window || host.root.is_null() {
            return None;
        }
        let point: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![host.root, convertPoint:point,fromView:null_mut::<Obj>()];
        let (_, height) = host.app.size();
        let x = point.x.floor() as i32;
        let y = (f64::from(height) - point.y).floor() as i32;
        host.ui.focusable_surface_at(x, y).map(str::to_owned)
    });
    if let Some(name) = name {
        crate::focus::push(FocusRequest::new(name));
        focus::apply();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appkit_keys_become_field_keys() {
        let key = |code| press_for(code, 0).map(|press| press.key);
        assert_eq!(key(53), Some(FieldKey::Escape));
        assert_eq!(key(36), Some(FieldKey::Enter));
        assert_eq!(key(76), Some(FieldKey::Enter));
        assert_eq!(key(126), Some(FieldKey::ArrowUp));
        assert_eq!(key(125), Some(FieldKey::ArrowDown));
        assert_eq!(key(51), Some(FieldKey::Backspace));
        assert_eq!(key(48), None);
        assert!(press_for(36, 1 << 17).unwrap().modifiers.shift);
    }
}
