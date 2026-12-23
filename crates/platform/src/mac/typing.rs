//! `Application::edit` while the user types: chosen fields and text areas, and
//! the search field of an open picker.
use super::*;
use objc2_foundation::NSRange;

unsafe fn string(view: Id, selector: Sel) -> String {
    let value: *const NSString = msg_send![view, performSelector: selector];
    (*value).to_string()
}

/// The text a control shows, from its editor while it has one.
unsafe fn shown(view: Id, multiline: bool) -> String {
    if multiline {
        return editing::text(view);
    }
    let editor: Id = msg_send![view, currentEditor];
    if editor.is_null() {
        string(view, sel!(stringValue))
    } else {
        string(editor, sel!(string))
    }
}

/// The text without what the input method is still composing.
unsafe fn committed(editor: Id) -> String {
    let value: *const NSString = msg_send![editor, string];
    let marked: bool = msg_send![editor, hasMarkedText];
    if !marked {
        return (*value).to_string();
    }
    let range: NSRange = msg_send![editor, markedRange];
    let value: *const NSString =
        msg_send![value, stringByReplacingCharactersInRange: range, withString: &*ns("")];
    (*value).to_string()
}

/// A field or text view reported that the user changed its text.
pub(super) unsafe fn changed(sender: Id) {
    HOST.with(|slot| {
        let Ok(mut borrow) = slot.try_borrow_mut() else {
            return;
        };
        let Some(host) = borrow.as_mut() else { return };
        let Some((key, view, multiline)) = host
            .fields
            .iter()
            .find(|&&(_, view, multiline)| {
                sender
                    == if multiline {
                        editing::editor(view)
                    } else {
                        view
                    }
            })
            .cloned()
        else {
            return;
        };
        let chosen = host.ui.edits_while_typing(&key);
        if !chosen && (multiline || !host.ui.filtering_choice(&key)) {
            return;
        }
        let editor: Id = if multiline {
            sender
        } else {
            msg_send![view, currentEditor]
        };
        if editor.is_null() {
            return;
        }
        let marked: bool = msg_send![editor, hasMarkedText];
        if marked && !chosen {
            return;
        }
        let text = committed(editor);
        if text == host.app.value(&key) {
            return;
        }
        // The render may remove the view that AppKit is still editing.
        let pinned: Id = msg_send![view, retain];
        let _: Id = msg_send![pinned, autorelease];
        // Text typed into other fields reaches the model with the next action.
        // This render must not put their old values back.
        let kept: Vec<_> = host
            .fields
            .iter()
            .filter(|field| chosen && field.1 != view)
            .filter_map(|(key, view, multiline)| {
                let typed = shown(*view, *multiline);
                let model = host.app.value(key);
                (typed != model).then(|| (*view, model.to_owned(), typed))
            })
            .collect();
        host.app.edit(&key, text);
        host.render();
        for (view, model, typed) in kept {
            let Some((key, _, multiline)) = host.fields.iter().find(|field| field.1 == view) else {
                continue;
            };
            if host.app.value(key) != model {
                continue;
            }
            if *multiline {
                if editing::text(view) != typed {
                    editing::set_text(view, &typed);
                }
            } else if shown(view, false) != typed {
                let _: () = msg_send![view, setStringValue: &*ns(&typed)];
            }
        }
    });
}

/// Show the application's value in an editor without moving the caret to an
/// end. Undo cannot cross a replaced value.
pub(super) unsafe fn replace(editor: Id, value: &str) {
    let range: NSRange = msg_send![editor, selectedRange];
    let old: Vec<u16> = string(editor, sel!(string)).encode_utf16().collect();
    let new: Vec<u16> = value.encode_utf16().collect();
    let _: () = msg_send![editor, setString: &*ns(value)];
    let start = crate::typing::caret(&old, &new, range.location);
    let end = crate::typing::caret(&old, &new, range.location + range.length);
    let range = NSRange::new(start, end.saturating_sub(start));
    let _: () = msg_send![editor, setSelectedRange: range];
    let undo: Id = msg_send![editor, undoManager];
    if !undo.is_null() {
        let _: () = msg_send![undo, removeAllActions];
    }
}
