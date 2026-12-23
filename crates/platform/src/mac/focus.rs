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
    let already = focused(window, target);
    // Keep the composition and the selection of the control that has both.
    if already && (!request.select_all || !editor.is_null()) {
        return;
    }
    // Text in an app-drawn input, then in a native one.
    events::commit_marked();
    if !editor.is_null() {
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
