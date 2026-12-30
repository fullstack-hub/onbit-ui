use super::*;
use objc2_foundation::NSRange;
use std::ffi::c_void;

pub(super) fn schedule() {
    let id = WINDOWS.with(Windows::current).0 as *mut c_void;
    events::schedule(id, apply_later, false);
}

extern "C" fn apply_later(data: *mut c_void) {
    in_window(WindowId(data as usize), || unsafe {
        autoreleasepool(|_| apply());
    });
}

/// The view that takes the keyboard for an item.
unsafe fn responder(host: &Host, item: usize) -> Id {
    let view = host.views[item];
    if host.ui.takes_keyboard(item) {
        // The window itself holds the keyboard for a surface.
        return host.window;
    }
    if matches!(host.ui.items[item].kind, Kind::Tree(_) | Kind::TextArea) {
        msg_send![view, documentView]
    } else {
        view
    }
}

/// The field editor or text view that is composing.
unsafe fn composing(window: Id) -> Id {
    let focus: Id = msg_send![window, firstResponder];
    if !focus.is_null()
        && msg_send![focus,isKindOfClass:class!(NSTextView)]
        && msg_send![focus, hasMarkedText]
    {
        focus
    } else {
        null_mut()
    }
}

/// Keep the composed text of an editor and give it to the application.
unsafe fn commit(editor: Id) {
    let _: () = msg_send![editor, unmarkText];
    let context: Id = msg_send![editor, inputContext];
    if !context.is_null() {
        let _: () = msg_send![context, discardMarkedText];
    }
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            host.commit_fields();
            host.render();
        }
    });
}

/// A press outside the field that is composing ends the composition, so that
/// a button acts on the whole text. Buttons do not take the focus on macOS.
pub(super) unsafe fn commit_before(window: Id, event: Id) {
    let editor = composing(window);
    if editor.is_null() {
        return;
    }
    let at: NSPoint = msg_send![event, locationInWindow];
    let none: Id = null_mut();
    let point: NSPoint = msg_send![editor, convertPoint: at, fromView: none];
    let visible: NSRect = msg_send![editor, visibleRect];
    let within: bool = msg_send![editor, mouse: point, inRect: visible];
    if !within {
        commit(editor);
    }
}

unsafe fn focused(window: Id, target: Id) -> bool {
    let focus: Id = msg_send![window, firstResponder];
    if focus == target {
        return true;
    }
    let field: bool = msg_send![target,isKindOfClass:class!(NSTextField)];
    field && !focus.is_null() && {
        let editor: Id = msg_send![target, currentEditor];
        focus == editor
    }
}

/// Apply the pending request. The host must be free.
pub(super) unsafe fn apply() {
    let found = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let Some(host) = slot.as_ref() else {
            return Some(None);
        };
        let Some(request) = crate::focus::take() else {
            return Some(None);
        };
        if request.targets_window() {
            return Some(Some((request, host.window, host.window)));
        }
        let Some((item, _)) = crate::focus::resolve(&host.ui, &request) else {
            return Some(None);
        };
        Some(Some((request, host.window, responder(host, item))))
    });
    let Some(found) = found else {
        return schedule();
    };
    let Some((request, window, target)) = found else {
        return;
    };
    let editor = composing(window);
    // Keep the composition and the selection of the control that has both.
    if !request.targets_window()
        && focused(window, target)
        && (!request.select_all || !editor.is_null())
    {
        return;
    }
    // Text in an app-drawn input, then in a native one.
    events::commit_marked();
    if !editor.is_null() {
        commit(editor);
    }
    if request.targets_window() {
        // The queued request runs after a closing picker restores its button.
        let _: bool = msg_send![window, makeFirstResponder: null_mut::<Obj>()];
        return;
    }
    // The render may have replaced views.
    let area = HOST.with(|slot| {
        let mut slot = slot.try_borrow_mut().ok()?;
        let host = slot.as_mut()?;
        let (_, scroll) = crate::focus::resolve(&host.ui, &request)?;
        scroll.map(|(area, offset)| (host.areas[area], offset))
    });
    if let Some((area, offset)) = area {
        scroll::move_to(area, offset);
    }
    let target = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let (item, _) = crate::focus::resolve(&host.ui, &request)?;
        Some((responder(host, item), host.ui.items[item].kind.clone()))
    });
    let Some((target, kind)) = target else { return };
    if !focused(window, target) {
        let next = if target == window { null_mut() } else { target };
        let _: bool = msg_send![window,makeFirstResponder:next];
    }
    let text: Id = match kind {
        Kind::Field(_) => msg_send![target, currentEditor],
        Kind::TextArea => target,
        _ => return,
    };
    if text.is_null() {
        return;
    }
    let value: *const NSString = msg_send![text, string];
    let length = (*value).length();
    let range = if request.select_all {
        NSRange::new(0, length)
    } else {
        NSRange::new(length, 0)
    };
    let _: () = msg_send![text,setSelectedRange:range];
    let _: () = msg_send![text,scrollRangeToVisible:range];
}
