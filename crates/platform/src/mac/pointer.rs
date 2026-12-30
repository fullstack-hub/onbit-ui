use super::*;
use crate::pointer::{Event, Pointer};
use std::sync::OnceLock;

const POINTER: Field<RefCell<Pointer>> = Field::new(|state| &state.pointer);

thread_local! {
    /// Whether AppKit took the press of the left button for a window edge or a
    /// scroll bar.
    static TAKEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether AppKit keeps the left button after an event, and whether the event
/// is its own. `takes` says so of a press.
fn hold(taken: bool, kind: usize, takes: bool) -> (bool, bool) {
    match kind {
        1 => (takes, takes),
        2 => (false, taken),
        6 => (taken, taken),
        _ => (taken, false),
    }
}

/// What decides whether a press brings the keyboard to its window.
#[derive(Clone, Copy)]
struct Press {
    kind: usize,
    command: bool,
    key: bool,
    can_become_key: bool,
    sheet: bool,
}

/// AppKit makes a window key while it handles a left press. A press that the
/// application uses never gets there, so the window asks for the keyboard
/// itself. With Command held a window in the background stays there.
fn takes_keyboard(press: Press) -> bool {
    press.kind == 1 && !press.key && press.can_become_key && !press.command && !press.sheet
}

/// Whether a left press has to bring the keyboard to its window.
unsafe fn wants_keyboard(window: Id, event: Id, kind: usize) -> bool {
    if kind != 1 {
        return false;
    }
    let flags: usize = msg_send![event, modifierFlags];
    let sheet: Id = msg_send![window, attachedSheet];
    takes_keyboard(Press {
        kind,
        command: flags & (1 << 20) != 0,
        key: msg_send![window, isKeyWindow],
        can_become_key: msg_send![window, canBecomeKeyWindow],
        sheet: !sheet.is_null(),
    })
}

/// The press that brings the application forward activates it only once AppKit
/// has handled that press. Until then no window becomes key, whatever the
/// window asks for, and later presses do not end that state. So AppKit also
/// gets a press that the application used, unless a native control would act on
/// it. `Focused(true)` comes after the press then.
unsafe fn finish_press(window: Id, event: Id, routed: bool) {
    if !wants_keyboard(window, event, 1) {
        return;
    }
    if !routed && control_at(window, event).is_null() {
        let _: () = msg_send![super(window, superclass(window)), sendEvent: event];
    }
    if msg_send![window, isKeyWindow] {
        return;
    }
    let popup: bool = msg_send![window, isKindOfClass: class!(NSPanel)];
    if !popup {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, activateIgnoringOtherApps: true];
    }
    let _: () = msg_send![window, makeKeyAndOrderFront: null_mut::<Obj>()];
}

/// Follow the native hit, including clips and scroll offsets.
unsafe fn control_at(window: Id, event: Id) -> Id {
    let content: Id = msg_send![window, contentView];
    if content.is_null() {
        return null_mut();
    }
    let edge: Id = msg_send![content, superview];
    if edge.is_null() {
        return null_mut();
    }
    let at: NSPoint = msg_send![event, locationInWindow];
    let mut view: Id = msg_send![edge, hitTest: at];
    while !view.is_null() && view != content {
        if msg_send![view, isKindOfClass: class!(NSControl)]
            || msg_send![view, isKindOfClass: class!(NSText)]
        {
            return view;
        }
        view = msg_send![view, superview];
    }
    null_mut()
}

unsafe fn press_button(window: Id, event: Id) -> bool {
    HOST.with(|slot| {
        let Ok(host) = slot.try_borrow() else {
            return false;
        };
        let Some(host) = host.as_ref() else {
            return false;
        };
        if host.window != window || host.ui.window_presses.is_empty() {
            return false;
        }
        let hit = control_at(window, event);
        !hit.is_null()
            && host
                .views
                .iter()
                .position(|&v| v == hit)
                .is_some_and(|i| host.ui.uses_window_press(i))
    })
}

/// Popups are panels, which can take clicks without activating the application.
pub(super) fn window_class(panel: bool) -> &'static AnyClass {
    static WINDOW: OnceLock<&AnyClass> = OnceLock::new();
    static PANEL: OnceLock<&AnyClass> = OnceLock::new();
    let (cell, name, superclass) = if panel {
        (&PANEL, c"OnbitPopupPanel", class!(NSPanel))
    } else {
        (&WINDOW, c"OnbitPointerWindow", class!(NSWindow))
    };
    cell.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(name, superclass).unwrap();
        cls.add_method(sel!(sendEvent:), send_event as extern "C" fn(Id, Sel, Id));
        cls.add_method(
            sel!(onbitKeyLoop:),
            tabbing::idle as extern "C" fn(Id, Sel, Id),
        );
        cls.add_method(
            sel!(performKeyEquivalent:),
            key_equivalent as extern "C" fn(Id, Sel, Id) -> objc2::runtime::Bool,
        );
        cls.add_method(
            sel!(makeFirstResponder:),
            make_responder as extern "C" fn(Id, Sel, Id) -> objc2::runtime::Bool,
        );
        if panel {
            // A borderless window refuses the keyboard unless it says otherwise.
            cls.add_method(
                sel!(canBecomeKeyWindow),
                can_become_key as extern "C" fn(Id, Sel) -> objc2::runtime::Bool,
            );
        }
        dropping::add_methods(&mut cls);
        cls.register()
    })
}

extern "C" fn can_become_key(this: Id, _: Sel) -> objc2::runtime::Bool {
    let focusable = in_native(this, || {
        crate::frame::popup().is_some_and(|popup| popup.focusable)
    });
    objc2::runtime::Bool::new(focusable.unwrap_or(false))
}

unsafe fn superclass(window: Id) -> &'static AnyClass {
    if msg_send![window,isKindOfClass:class!(NSPanel)] {
        class!(NSPanel)
    } else {
        class!(NSWindow)
    }
}

// The text caret and the selected outline row are not reliable focus cues.
// Decorate only the surrounding scroll view, never AppKit's shared field editor.
unsafe fn document_scroll(responder: Id) -> Id {
    if responder.is_null() {
        return null_mut();
    }
    let text: bool = msg_send![responder,isKindOfClass:class!(NSTextView)];
    let outline: bool = msg_send![responder,isKindOfClass:class!(NSOutlineView)];
    let field: bool = text && msg_send![responder, isFieldEditor];
    if outline || (text && !field) {
        msg_send![responder, enclosingScrollView]
    } else {
        null_mut()
    }
}

// AppKit owns and can replace the backing layer on a scroll view.
// Use a separate, non-interactive layer above the clip view and scrollbars.
#[link(name = "objc")]
unsafe extern "C" {
    pub(super) fn objc_setAssociatedObject(object: Id, key: *const u8, value: Id, policy: usize);
    pub(super) fn objc_getAssociatedObject(object: Id, key: *const u8) -> Id;
}
static FOCUS_LAYER: u8 = 0;
static WINDOW_TARGET: u8 = 0;

pub(super) unsafe fn retain_target(window: Id, target: &Target) {
    objc_setAssociatedObject(
        window,
        &WINDOW_TARGET,
        std::ptr::from_ref(target).cast_mut().cast(),
        1,
    );
}
pub(super) unsafe fn document_ring(scroll: Id) -> Id {
    objc_getAssociatedObject(scroll, &FOCUS_LAYER)
}
unsafe fn set_document_focus(scroll: Id, on: bool) {
    let look = looks::ring(scroll);
    let ring = document_ring(scroll);
    if on != ring.is_null() {
        return;
    }
    let tx = class!(CATransaction);
    let _: () = msg_send![tx, begin];
    let _: () = msg_send![tx,setDisableActions:true];
    if on {
        let _: () = msg_send![scroll,setWantsLayer:true];
        let layer: Id = msg_send![scroll, layer];
        let bounds: NSRect = msg_send![layer, bounds];
        let ring: Id = msg_send![class!(CALayer), layer];
        let _: () = msg_send![ring,setFrame:bounds];
        let _: () = msg_send![ring,setAutoresizingMask:18_u32];
        let _: () = msg_send![ring,setZPosition:1000.0_f64];
        let _: () =
            msg_send![ring,setCornerRadius:look.map_or(5.0, |(_, radius)| f64::from(radius))];
        let accent: Id = match look {
            Some((rgb, _)) => color(rgb),
            None => msg_send![class!(NSColor), controlAccentColor],
        };
        let cg: *const std::ffi::c_void = msg_send![accent, CGColor];
        let _: () = msg_send![ring,setBorderColor:cg];
        let _: () = msg_send![ring,setBorderWidth:2.0_f64];
        let _: () = msg_send![layer,addSublayer:ring];
        objc_setAssociatedObject(scroll, &FOCUS_LAYER, ring, 1);
    } else {
        let _: () = msg_send![ring, removeFromSuperlayer];
        objc_setAssociatedObject(scroll, &FOCUS_LAYER, null_mut(), 1);
    }
    let _: () = msg_send![tx, commit];
}
extern "C" fn make_responder(window: Id, _: Sel, next: Id) -> objc2::runtime::Bool {
    unsafe {
        if !next.is_null() {
            in_native(window, || tabbing::flush(window));
        }
        let before: Id = msg_send![window, firstResponder];
        let scroll = document_scroll(before);
        let previous = Retained::<Obj>::retain(scroll);
        let ok: bool = msg_send![super(window,superclass(window)),makeFirstResponder:next];
        let after: Id = msg_send![window, firstResponder];
        let current = document_scroll(after);
        if current != scroll && previous.is_some() {
            set_document_focus(scroll, false);
        }
        if !current.is_null() {
            let outline: bool = msg_send![after, isKindOfClass: class!(NSOutlineView)];
            set_document_focus(current, !(outline && cues::hidden()));
        }
        cues::apply(window);
        scroll::reveal_focus(after);
        in_native(window, field_events::schedule);
        objc2::runtime::Bool::new(ok)
    }
}

/// AppKit asks the window about a shortcut before the menu bar.
extern "C" fn key_equivalent(this: Id, _: Sel, event: Id) -> objc2::runtime::Bool {
    unsafe {
        if in_native(this, || events::before_menus(this, event)) == Some(true) {
            return objc2::runtime::Bool::YES;
        }
        msg_send![super(this, superclass(this)), performKeyEquivalent: event]
    }
}

extern "C" fn send_event(this: Id, _: Sel, event: Id) {
    unsafe {
        let button: usize = msg_send![event, type];
        let mut routed = false;
        let handled = in_native(this, || {
            let press = matches!(button, 1 | 3 | 25);
            // Resolve the final order before any click or key down reaches AppKit.
            if press || button == 10 {
                tabbing::flush(this);
            }
            if press {
                chrome::pressed(true);
            }
            // Neither the application nor the focus hears of a press that
            // scrolls or resizes the window, nor of its drag and release.
            let takes = button == 1 && chrome::takes_press(this, event);
            let (taken, own) = hold(TAKEN.get(), button, takes);
            TAKEN.set(taken);
            if own {
                return false;
            }
            routed = events::window_press(button, button == 1 && press_button(this, event));
            if press {
                focus::commit_before(this, event);
                field_events::press(this, event);
            }
            if routed {
                events::input(this, event);
                return true;
            }
            (button == 1 && chrome::drag(this, event))
                || (events::first_offer(event) && events::input(this, event))
                || handle(&*this, &*event)
                || scroll::key(this, event)
        });
        // Native views follow the pointer even where the application does too.
        // Motion without a button, entry and exit.
        if !handled.unwrap_or(false) || matches!(button, 5 | 8 | 9) {
            let _: () = msg_send![super(this, superclass(this)), sendEvent:event];
        } else if button == 1 {
            // The application may have closed the window during the press.
            let window = Retained::<Obj>::retain(this);
            if msg_send![this, isVisible] {
                finish_press(this, event, routed);
            }
            drop(window);
        }
        // After AppKit, so that the requested shape is the one that remains.
        // Mouse buttons, motion, entry, exit and cursor updates.
        let kind: usize = msg_send![event, type];
        if matches!(kind, 1..=9 | 17 | 27) {
            in_native(this, || {
                HOST.with(|slot| {
                    if let Ok(slot) = slot.try_borrow()
                        && let Some(host) = slot.as_ref()
                        && host.window == this
                    {
                        cursor::apply(this, host.root, &host.ui, host.app.size());
                        if kind != 17 {
                            looks::hover(host, kind != 9);
                        }
                    }
                });
            });
        }
    }
}

pub(super) unsafe fn release_cursor() {
    if let Some(window) = HOST.with(|slot| slot.try_borrow().ok()?.as_ref().map(|h| h.window)) {
        cursor::release(window);
    }
}

unsafe fn handle(window: &Obj, event: &Obj) -> bool {
    let kind: usize = msg_send![event, type];
    let window_id = std::ptr::from_ref(window).cast_mut();
    // Left, right and other buttons going down.
    if matches!(kind, 1 | 3 | 25) {
        cues::pressed(window_id);
    }
    if kind == 10 {
        use onbit_core::forms::ChoiceKey;
        let code: u16 = msg_send![event, keyCode];
        cues::key(window_id, code, msg_send![event, modifierFlags]);
        let focus: Id = msg_send![window, firstResponder];
        // The native field editor owns the input context and all editing
        // commands, including arrow keys and Return during composition.
        if !focus.is_null() {
            let editing: bool = msg_send![focus,isKindOfClass:class!(NSTextView)];
            if editing {
                return false;
            }
        }
        let flags: usize = msg_send![event, modifierFlags];
        if tabbing::key(code, flags, focus) {
            return true;
        }
        if screen_gaps::select_key(window, code, flags, focus) {
            return true;
        }
        // Home and End without shift, control, option or command.
        let end = matches!(code, 115 | 119) && flags & (0b1111 << 17) == 0;
        if matches!(code, 123..=126) || end {
            let radio = HOST.with(|slot| {
                let b = slot.try_borrow().ok()?;
                let h = b.as_ref()?;
                let from = h.views.iter().position(|&view| view == focus)?;
                let to = if end {
                    h.ui.end_radio(from, code == 119)?
                } else {
                    h.ui.adjacent_radio(from, matches!(code, 124 | 125))?
                };
                Some((h.views[to], h.target))
            });
            if let Some((sender, target)) = radio {
                let _: bool = msg_send![window,makeFirstResponder:sender];
                return msg_send![sender,sendAction:sel!(activate:),to:target];
            }
        }
        let key = match code {
            126 => ChoiceKey::Up,
            125 => ChoiceKey::Down,
            53 => ChoiceKey::Dismiss,
            36 | 76 => ChoiceKey::Confirm,
            _ => return false,
        };
        let target = HOST.with(|slot| {
            let b = slot.try_borrow().ok()?;
            let h = b.as_ref()?;
            let i =
                h.ui.choice_key(key, h.views.iter().position(|v| *v == focus))?;
            Some((h.views[i], h.target))
        });
        return if let Some((sender, target)) = target {
            if matches!(key, ChoiceKey::Dismiss | ChoiceKey::Confirm) {
                msg_send![sender,sendAction:sel!(activate:),to:target]
            } else {
                msg_send![window,makeFirstResponder:sender]
            }
        } else {
            false
        };
    }
    let motion = match kind {
        1 => Event::Down,
        2 => Event::Up,
        5 | 6 => Event::Move,
        9 => Event::Leave,
        22 => {
            let precise: bool = msg_send![event, hasPreciseScrollingDeltas];
            let delta: f64 = msg_send![event, scrollingDeltaY];
            Event::Wheel(if precise { -delta / 22.0 } else { -delta })
        }
        _ => return false,
    };
    HOST.with(|slot| {
        let Ok(mut borrow) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = borrow.as_mut() else {
            return false;
        };
        if host.window != std::ptr::from_ref(window).cast_mut() || host.root.is_null() {
            return false;
        }
        let point: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![host.root, convertPoint:point,fromView:null_mut::<Obj>()];
        let x = (point.x).floor() as i32;
        let (w, h) = host.app.size();
        let y = (f64::from(h) - point.y).floor() as i32;
        let inside = x >= 0 && x < w && y >= 0 && y < h;
        let motion = if !inside {
            match motion {
                Event::Down | Event::Wheel(_) => return false,
                Event::Move => Event::Leave,
                motion => motion,
            }
        } else {
            motion
        };
        if matches!(motion, Event::Down) {
            let flags: usize = msg_send![event, modifierFlags];
            let clicks: isize = msg_send![event, clickCount];
            let modifiers = onbit_core::Modifiers {
                shift: flags & (1 << 17) != 0,
                control: flags & (1 << 18) != 0,
                alt: flags & (1 << 19) != 0,
                meta: flags & (1 << 20) != 0,
            };
            POINTER.with(|p| p.borrow_mut().pressing(modifiers, clicks.max(1) as u32));
        }
        let update = POINTER.with(|p| p.borrow_mut().update(&host.ui, motion, x, y));
        if update.blur {
            // A field keeps the keys until another responder takes them.
            let _: bool = msg_send![host.window,makeFirstResponder:null_mut::<Obj>()];
        }
        if let Some(action) = update.action {
            host.commit_fields();
            host.app.dispatch(&action);
            host.render();
            if let Some(i) = host.ui.choice_focus(action.key()) {
                let _: bool = msg_send![host.window,makeFirstResponder:host.views[i]];
            }
        }
        update.consume
    })
}

pub(super) unsafe fn add_tracking_area(view: Id, window: Id) {
    // NSTrackingMouseEnteredAndExited | NSTrackingActiveInKeyWindow | NSTrackingInVisibleRect.
    // A popup that never becomes key tracks always (NSTrackingActiveAlways).
    let options = if crate::frame::popup().is_some_and(|popup| !popup.focusable) {
        0x281_usize
    } else {
        0x221
    };
    let area: Id = msg_send![class!(NSTrackingArea), alloc];
    let area: Id = msg_send![area, initWithRect:frame(0.,0.,0.,0.),options:options,owner:window,userInfo:null_mut::<Obj>()];
    let _: () = msg_send![view, addTrackingArea:area];
    let _: () = msg_send![area, release];
}

pub(super) fn cancel() {
    POINTER.with(|p| *p.borrow_mut() = Pointer::default());
}

#[cfg(test)]
mod tests {
    use super::hold;

    #[test]
    fn a_press_on_an_edge_keeps_its_drag_and_release() {
        assert_eq!(hold(false, 1, true), (true, true));
        assert_eq!(hold(true, 6, false), (true, true));
        assert_eq!(hold(true, 2, false), (false, true));
        // Motion and the wheel are still heard.
        assert_eq!(hold(true, 5, false), (true, false));
        assert_eq!(hold(true, 22, false), (true, false));
    }

    #[test]
    fn a_press_on_the_content_is_heard_to_its_release() {
        // Also after AppKit kept a release for itself.
        for before in [false, true] {
            assert_eq!(hold(before, 1, false), (false, false));
        }
        assert_eq!(hold(false, 6, false), (false, false));
        assert_eq!(hold(false, 2, false), (false, false));
    }
}

#[test]
fn a_left_press_brings_the_keyboard_to_a_window_without_it() {
    let press = Press {
        kind: 1,
        command: false,
        key: false,
        can_become_key: true,
        sheet: false,
    };
    assert!(takes_keyboard(press));
    for left_alone in [
        Press { key: true, ..press },
        Press { kind: 3, ..press },
        Press { kind: 25, ..press },
        Press {
            command: true,
            ..press
        },
        Press {
            can_become_key: false,
            ..press
        },
        Press {
            sheet: true,
            ..press
        },
    ] {
        assert!(!takes_keyboard(left_alone));
    }
}
