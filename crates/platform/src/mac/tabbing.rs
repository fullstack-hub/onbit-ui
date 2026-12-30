//! Tab and Shift+Tab reach every control, as on Windows and Linux. AppKit leaves
//! buttons out of its key view loop unless "Keyboard navigation" is on, and then
//! its own loop is used.
use super::*;

const TAB: u16 = 48;

const PENDING: Field<std::cell::Cell<bool>> = Field::new(|state| &state.key_loop_pending);

unsafe fn refresh(window: Id) {
    #[cfg(feature = "diagnostics")]
    let _focus_loop = list_measure::span("focus_loop");
    let _: () = msg_send![window, recalculateKeyViewLoop];
}

unsafe fn cancel(window: Id) -> bool {
    if !PENDING.with(|slot| slot.replace(false)) {
        return false;
    }
    let _: () = msg_send![class!(NSObject),cancelPreviousPerformRequestsWithTarget:window,
        selector:sel!(onbitKeyLoop:),object:null_mut::<Obj>()];
    true
}

pub(super) unsafe fn flush(window: Id) {
    if cancel(window) {
        refresh(window);
    }
}

pub(super) extern "C" fn idle(window: Id, _: Sel, _: Id) {
    in_native(window, || unsafe { flush(window) });
}

pub(super) unsafe fn needs_native_navigation() -> bool {
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    let workspace: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
    msg_send![app, isFullKeyboardAccessEnabled]
        || msg_send![workspace, isVoiceOverEnabled]
        || msg_send![workspace, isSwitchControlEnabled]
}

/// Rebuilding the window's key loop walks the entire view hierarchy. During
/// a rotation there are no new or removed controls. Rebuild once after the
/// burst, or synchronously before a press or focus change. Native keyboard
/// navigation and focused controls always get an immediate update.
pub(super) unsafe fn update(window: Id, rotated: bool) {
    let wait = rotated && !needs_native_navigation();
    cancel(window);
    if wait {
        PENDING.with(|slot| slot.set(true));
        let _: () = msg_send![window,performSelector:sel!(onbitKeyLoop:),
            withObject:null_mut::<Obj>(),afterDelay:0.2_f64];
    } else {
        refresh(window);
    }
}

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
        let takes: Vec<bool> = (host.ui.items.iter().zip(&host.views).enumerate())
            .map(|(index, (item, &view))| {
                host.ui.tab_stops_at(index, from) && unsafe { self::takes(&item.kind, view) }
            })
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

/// Whether a key moves the keyboard: Tab or Shift+Tab.
pub(super) fn navigates(code: u16, flags: usize) -> bool {
    // Control, Option and Command.
    code == TAB && flags & ((1 << 18) | (1 << 19) | (1 << 20)) == 0
}

/// Tab pressed while a control without a text editor holds the keyboard.
pub(super) unsafe fn key(code: u16, flags: usize, focus: Id) -> bool {
    if !navigates(code, flags) {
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

    /// A screen that shows a new value every second.
    struct Clock(std::rc::Rc<std::cell::Cell<u32>>);
    impl Application for Clock {
        fn title(&self) -> &str {
            "Areas"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            let seconds = self.0.get().to_string();
            ui.text([10, 10, 100, 20], seconds, Style::Body);
            for (y, name) in [(40, "one"), (80, "two")] {
                let id = Action::none().id(name);
                ui.button([10, y, 80, 30], name, id, Button::Normal);
            }
            ui
        }
    }

    #[test]
    fn tab_moves_from_the_window_and_stays_through_renders() {
        let seconds = std::rc::Rc::new(std::cell::Cell::new(0));
        let app = Box::new(Clock(seconds.clone()));
        super::super::scroll::tests::with_app(app, |run| unsafe {
            let mut window = null_mut();
            let mut views = Vec::new();
            run(&mut |host| (window, views) = (host.window, host.views.clone()));
            let focus = || -> Id { msg_send![window, firstResponder] };
            let _: bool = msg_send![window, makeFirstResponder: window];
            for (flags, index) in [(0, 1), (0, 2), (1 << 17, 1), (1 << 17, 2)] {
                // As `sendEvent:`, which holds no borrow of the host.
                assert!(key(TAB, flags, focus()));
                assert_eq!(focus(), views[index]);
                let parent: Id = msg_send![views[index], superview];
                for _ in 0..3 {
                    seconds.set(seconds.get() + 1);
                    run(&mut |host| host.render());
                }
                run(&mut |host| assert_eq!(host.views, views));
                assert_eq!(focus(), views[index]);
                let after: Id = msg_send![views[index], superview];
                assert_eq!(after, parent, "the control stays in the window");
            }
        });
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
