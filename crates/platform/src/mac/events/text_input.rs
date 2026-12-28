//! The caret area for the candidate window and the layout text of a key.
use super::*;
use crate::text_input::{is_hangul, key_text};

#[derive(Default)]
pub(super) struct State {
    area: Option<[i32; 4]>,
}

/// The text of the key in the current layout with Shift and Caps Lock only.
/// AppKit does no dead key processing here.
pub(super) unsafe fn key_value(event: Id, flags: usize) -> Option<String> {
    const CAPS_LOCK: usize = 1 << 16;
    const SHIFT: usize = 1 << 17;
    const COMMAND: usize = 1 << 20;
    let selector = sel!(charactersByApplyingModifiers:);
    let supported: bool = msg_send![event, respondsToSelector: selector];
    if !supported {
        return None;
    }
    let characters = |flags: usize| {
        let value: *const NSString = msg_send![event, charactersByApplyingModifiers: flags];
        value.as_ref().map(ToString::to_string)
    };
    let kept = flags & (CAPS_LOCK | SHIFT);
    let mut value = characters(kept)?;
    // Korean layouts type jamo. Their Command layer holds the Latin letters
    // that shortcuts use, as on Windows and Linux.
    if value.chars().any(is_hangul) {
        value = characters(kept | COMMAND)?;
    }
    key_text(&value).map(String::from)
}

/// Tell the input method when the application moved its caret.
pub(super) fn sync() {
    sync_raw_keyboard();
    let Some(area) = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        Some(slot.as_ref()?.app.ime_cursor_area())
    }) else {
        return;
    };
    let moved = INPUT.with(|slot| {
        let mut input = slot.borrow_mut();
        let input = input.as_mut()?;
        (std::mem::replace(&mut input.text.area, area) != area).then(|| input.context.clone())
    });
    if let Some(context) = moved {
        // AppKit can ask for the rectangle before this returns.
        unsafe {
            let _: () = msg_send![&*context, invalidateCharacterCoordinates];
        }
    }
}

/// The screen rectangle AppKit puts the candidate window next to.
pub(super) unsafe fn screen_rect(window: Id, area: Option<[i32; 4]>) -> NSRect {
    let view: Id = msg_send![window, contentView];
    let Some([x, y, width, height]) = area.filter(|_| !view.is_null()) else {
        return msg_send![window,convertRectToScreen:frame(0.,0.,1.,1.)];
    };
    let bounds: NSRect = msg_send![view, bounds];
    let local = frame(
        f64::from(x),
        bounds.size.height - f64::from(y) - f64::from(height),
        f64::from(width.max(1)),
        f64::from(height.max(1)),
    );
    let base: NSRect = msg_send![view, convertRect:local, toView:null_mut::<Obj>()];
    msg_send![window,convertRectToScreen:base]
}
