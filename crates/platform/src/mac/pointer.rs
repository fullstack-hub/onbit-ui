use super::*;
use crate::pointer::{Event, Pointer};
use std::sync::OnceLock;

thread_local! {
    static POINTER: RefCell<Pointer> = RefCell::new(Pointer::default());
}

pub(super) fn window_class() -> &'static AnyClass {
    static WINDOW: OnceLock<&AnyClass> = OnceLock::new();
    WINDOW.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"NaruPointerWindow", class!(NSWindow)).unwrap();
        cls.add_method(sel!(sendEvent:), send_event as extern "C" fn(Id, Sel, Id));
        cls.register()
    })
}

extern "C" fn send_event(this: Id, _: Sel, event: Id) {
    unsafe {
        if !handle(&*this, &*event) {
            let _: () = msg_send![super(this, class!(NSWindow)), sendEvent:event];
        }
    }
}

unsafe fn handle(window: &Obj, event: &Obj) -> bool {
    let kind: usize = msg_send![event, type];
    if kind == 10 {
        use naru_core::forms::ChoiceKey;
        let code: u16 = msg_send![event, keyCode];
        let focus: Id = msg_send![window, firstResponder];
        // The native field editor owns the input context and all editing
        // commands, including arrow keys and Return during composition.
        if !focus.is_null() {
            let editing: bool = msg_send![focus,isKindOfClass:class!(NSTextView)];
            if editing {
                return false;
            }
        }
        if matches!(code, 123..=126) {
            let radio = HOST.with(|slot| {
                let b = slot.try_borrow().ok()?;
                let h = b.as_ref()?;
                let from = h.views.iter().position(|&view| view == focus)?;
                let to = h.ui.adjacent_radio(from, matches!(code, 124 | 125))?;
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
            let delta: f64 = msg_send![event, deltaY];
            Event::Wheel(-delta)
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
        let update = POINTER.with(|p| p.borrow_mut().update(&host.ui, motion, x, y));
        if let Some(action) = update.action {
            host.commit_fields();
            host.app.dispatch(&action);
            host.render();
            if let Some(i) = host.ui.choice_focus(&action) {
                let _: bool = msg_send![host.window,makeFirstResponder:host.views[i]];
            }
        }
        update.consume
    })
}

pub(super) unsafe fn add_tracking_area(view: Id, window: Id) {
    // NSTrackingMouseEnteredAndExited | NSTrackingActiveInKeyWindow | NSTrackingInVisibleRect
    let area: Id = msg_send![class!(NSTrackingArea), alloc];
    let area: Id = msg_send![area, initWithRect:frame(0.,0.,0.,0.),options:0x221_usize,owner:window,userInfo:null_mut::<Obj>()];
    let _: () = msg_send![view, addTrackingArea:area];
    let _: () = msg_send![area, release];
}

pub(super) fn cancel() {
    POINTER.with(|p| *p.borrow_mut() = Pointer::default());
}
