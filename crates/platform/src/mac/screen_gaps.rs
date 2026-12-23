//! Read-only text, picker keys, minimizing and the dialog role.
use super::*;
use onbit_core::{SelectKey, SelectStep};

/// Apply after `states::sync`, which leaves disabled text inputs alone here.
pub(super) unsafe fn sync_read_only(ui: &Ui, old: &Ui, views: &[Id]) {
    if ui.read_only.is_empty() && old.read_only.is_empty() {
        return;
    }
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        let multiline = matches!(item.kind, Kind::TextArea);
        if !(multiline || matches!(item.kind, Kind::Field(_))) || ui.disables(index) {
            continue;
        }
        let target: Id = if multiline {
            msg_send![view, documentView]
        } else {
            view
        };
        let wanted = !ui.is_read_only(index);
        let editable: bool = msg_send![target, isEditable];
        if editable != wanted {
            let _: () = msg_send![target,setEditable:wanted];
            let _: () = msg_send![target,setSelectable:true];
        }
        // A field being edited has its text in the window's field editor.
        if !multiline {
            let editor: Id = msg_send![view, currentEditor];
            if !editor.is_null() {
                let _: () = msg_send![editor,setEditable:wanted];
            }
        }
    }
}

/// Whether a text field, or the editor of one, holds no text.
pub(super) unsafe fn is_empty(view: Id) -> bool {
    let editor: bool = msg_send![view,isKindOfClass:class!(NSTextView)];
    let text: Id = if editor {
        msg_send![view, string]
    } else {
        msg_send![view, stringValue]
    };
    let length: usize = msg_send![text, length];
    length == 0
}

/// Arrows open a closed list, as on a pop-up button, and Home and End reach the
/// ends of an open one.
fn mapped(code: u16, flags: usize) -> Option<SelectKey> {
    // Shift, Control, Option and Command.
    if flags & (0b1111 << 17) != 0 {
        return None;
    }
    match code {
        125 | 126 => Some(SelectKey::Open),
        115 => Some(SelectKey::First),
        119 => Some(SelectKey::Last),
        _ => None,
    }
}

pub(super) unsafe fn select_key(window: &Obj, code: u16, flags: usize, focus: Id) -> bool {
    let Some(key) = mapped(code, flags) else {
        return false;
    };
    let step = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let from = host.views.iter().position(|&view| view == focus)?;
        let step = host.ui.select_key(key, from)?;
        let (SelectStep::Press(at) | SelectStep::Focus(at)) = step;
        Some((step, host.views[at], host.target))
    });
    match step {
        Some((SelectStep::Press(_), view, target)) => {
            msg_send![view,sendAction:sel!(activate:),to:target]
        }
        Some((SelectStep::Focus(_), view, _)) => msg_send![window,makeFirstResponder:view],
        None => false,
    }
}

pub(super) unsafe fn minimize(window: Id) {
    let visible: bool = msg_send![window, isVisible];
    if visible && crate::frame::popup().is_none() {
        let _: () = msg_send![window,miniaturize:null_mut::<Obj>()];
    }
}

pub(super) unsafe fn dialog_role(window: Id) {
    let _: () = msg_send![window,setAccessibilitySubrole:&*ns("AXDialog")];
}

#[test]
fn read_only_text_stays_selectable_and_turns_editable_again() {
    let r = [0, 0, 100, 30];
    let mut ui = Ui::default();
    ui.field(r, "Name", "name", false).read_only(true);
    unsafe {
        let view = make(class!(NSTextField), frame(0., 0., 100., 30.));
        let state = |view: Id| {
            let editable: bool = msg_send![view, isEditable];
            let selectable: bool = msg_send![view, isSelectable];
            (editable, selectable)
        };
        sync_read_only(&ui, &Ui::default(), &[view]);
        assert_eq!(state(view), (false, true));
        assert!(is_empty(view));
        let mut plain = ui.clone();
        plain.read_only.clear();
        sync_read_only(&plain, &ui, &[view]);
        assert_eq!(state(view), (true, true));
    }
    assert_eq!(mapped(125, 0), Some(SelectKey::Open));
    assert_eq!(mapped(125, 1 << 20), None);
    assert_eq!(mapped(119, 1 << 23), Some(SelectKey::Last));
}
