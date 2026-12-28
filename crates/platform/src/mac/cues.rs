//! Focus rings show while the keyboard moves the focus, not after a press of a
//! pointer. Text inputs always show theirs. AppKit has no such setting, so the
//! ring of the focused control is turned off and back on.
use super::*;

#[derive(Default)]
struct Cues {
    /// A pointer was pressed after the last key that moves the focus.
    hidden: bool,
    /// The control without its ring, and the ring that it had.
    bare: Option<(Retained<Obj>, usize)>,
}

thread_local! {
    static CUES: RefCell<Cues> = RefCell::default();
}

pub(super) fn hidden() -> bool {
    CUES.with_borrow(|cues| cues.hidden)
}

/// Tab, the arrows, Space, Return and Escape move or use the focus. Shortcuts
/// with Command do not.
fn moves(code: u16, flags: usize) -> bool {
    flags & (1 << 20) == 0 && matches!(code, 36 | 48 | 49 | 53 | 76 | 123..=126)
}

pub(super) unsafe fn pressed(window: Id) {
    CUES.with_borrow_mut(|cues| cues.hidden = true);
    apply(window);
}

pub(super) unsafe fn key(window: Id, code: u16, flags: usize) {
    if moves(code, flags) {
        CUES.with_borrow_mut(|cues| cues.hidden = false);
        apply(window);
    }
}

/// Whether `view` is a control whose ring follows the keyboard.
unsafe fn follows(view: Id) -> bool {
    let is = |class: &AnyClass| -> bool { msg_send![view, isKindOfClass: class] };
    !view.is_null()
        && (is(class!(NSButton))
            || is(class!(NSSwitch))
            || is(class!(NSSlider))
            || is(class!(NSOutlineView)))
}

/// After the first responder or the input that was used last changed.
pub(super) unsafe fn apply(window: Id) {
    let responder: Id = msg_send![window, firstResponder];
    let (hidden, bare) = CUES.with_borrow_mut(|cues| (cues.hidden, cues.bare.take()));
    if let Some((view, ring)) = bare {
        let view = Retained::as_ptr(&view).cast_mut();
        let _: () = msg_send![view, setFocusRingType: ring];
        redraw(view);
    }
    if !follows(responder) {
        return;
    }
    if hidden {
        let ring: usize = msg_send![responder, focusRingType];
        // NSFocusRingTypeNone
        let _: () = msg_send![responder, setFocusRingType: 1_usize];
        let kept = Retained::<Obj>::retain(responder).map(|view| (view, ring));
        CUES.with_borrow_mut(|cues| cues.bare = kept);
    }
    redraw(responder);
}

unsafe fn redraw(view: Id) {
    let _: () = msg_send![view, noteFocusRingMaskChanged];
    let _: () = msg_send![view, setNeedsDisplay: true];
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::rc::autoreleasepool;

    #[test]
    fn a_press_hides_the_ring_and_a_key_that_moves_shows_it() {
        // Stands for a window, which tests cannot open off the main thread.
        thread_local!(static HELD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
        extern "C" fn held(_: Id, _: Sel) -> Id {
            HELD.get() as Id
        }
        autoreleasepool(|_| unsafe {
            static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
            let class = CLASS.get_or_init(|| {
                let mut class = ClassBuilder::new(c"OnbitCueProbe", class!(NSView)).unwrap();
                class.add_method(sel!(firstResponder), held as extern "C" fn(Id, Sel) -> Id);
                class.register()
            });
            let window = make(class, frame(0., 0., 10., 10.));
            let button = make(class!(NSButton), frame(0., 0., 80., 30.));
            let _: () = msg_send![button, setFocusRingType: 2_usize];
            HELD.set(button as usize);
            let ring = || -> usize { msg_send![button, focusRingType] };
            apply(window);
            assert_eq!(ring(), 2, "focus that no pointer moved shows");
            pressed(window);
            assert!(hidden());
            assert_eq!(ring(), 1);
            // A shortcut and a letter keep it hidden.
            key(window, 36, 1 << 20);
            key(window, 0, 0);
            assert_eq!(ring(), 1);
            key(window, 48, 0);
            assert!(!hidden());
            assert_eq!(ring(), 2);
        });
    }
}
