//! The menu key and Shift+F10 on a focused control of Windows and Linux. The
//! application hears a right click inside the control, so it opens the menu it
//! would open for the pointer. A key that did so is not delivered as a key.
use onbit_core::{Modifiers, PointerKind};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
};

thread_local! {
    static ANCHOR: Cell<Option<[i32; 2]>> = const { Cell::new(None) };
    static SHOWN: Cell<u32> = const { Cell::new(0) };
    /// Keys used for a menu, until their release.
    static TAKEN: RefCell<HashSet<u32>> = RefCell::default();
}

/// Where a menu without a position opens, while the application hears a right
/// click that came from the keyboard.
pub(crate) fn anchor() -> Option<[i32; 2]> {
    ANCHOR.get()
}

/// A menu was opened.
pub(crate) fn shown() {
    SHOWN.set(SHOWN.get().wrapping_add(1));
}

/// Whether the keys of a press ask for a menu. `menu` is the menu key and
/// `f10` the F10 key.
pub(crate) fn requests(menu: bool, f10: bool, modifiers: Modifiers) -> bool {
    !(modifiers.control || modifiers.alt || modifiers.meta) && (menu || f10 && modifiers.shift)
}

/// Send the secondary button at `at` to the application. True when it used it:
/// it took an event or opened a menu.
pub(crate) fn right_click(at: [i32; 2], mut send: impl FnMut(PointerKind) -> bool) -> bool {
    let outer = ANCHOR.replace(Some(at));
    let before = SHOWN.get();
    let mut used = send(PointerKind::Down(2));
    // A menu shown for the press takes the release, as with the pointer.
    if SHOWN.get() == before {
        used |= send(PointerKind::Up(2));
    }
    ANCHOR.set(outer);
    used || SHOWN.get() != before
}

/// Whether a key that asked for a menu is still down.
pub(crate) fn holds(key: u32) -> bool {
    TAKEN.with_borrow(|taken| taken.contains(&key))
}

/// A release, which may have gone to the menu.
pub(crate) fn release(key: u32) -> bool {
    TAKEN.with_borrow_mut(|taken| taken.remove(&key))
}

/// The releases go elsewhere.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn forget() {
    TAKEN.with_borrow_mut(HashSet::clear);
}

/// Whether the event of a key belongs to a menu request. `open` runs for a new
/// press that asks for a menu, and returns whether the application used it.
pub(crate) fn key(
    key: u32,
    pressed: bool,
    repeat: bool,
    requests: bool,
    open: impl FnOnce() -> bool,
) -> bool {
    if !pressed {
        return release(key);
    }
    if repeat {
        return holds(key);
    }
    release(key);
    if !requests {
        return false;
    }
    // Recorded first: the loop of the menu can deliver the release.
    TAKEN.with_borrow_mut(|taken| taken.insert(key));
    let used = open();
    if !used {
        release(key);
    }
    used
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_key_and_shift_f10_ask_for_a_menu() {
        let none = Modifiers::default();
        let shift = Modifiers {
            shift: true,
            ..none
        };
        let control = Modifiers {
            control: true,
            ..shift
        };
        assert!(requests(true, false, none));
        assert!(requests(false, true, shift));
        assert!(!requests(false, true, none));
        assert!(!requests(false, true, control));
        assert!(!requests(true, false, control));
        assert!(!requests(false, false, shift));
    }

    #[test]
    fn a_right_click_counts_when_the_application_uses_it() {
        let mut heard = Vec::new();
        assert!(!right_click([3, 4], |kind| {
            assert_eq!(anchor(), Some([3, 4]));
            heard.push(kind);
            false
        }));
        assert_eq!(heard, [PointerKind::Down(2), PointerKind::Up(2)]);
        assert_eq!(anchor(), None);
        assert!(right_click([0, 0], |kind| kind == PointerKind::Up(2)));
        // A menu takes the release.
        let mut heard = 0;
        assert!(right_click([0, 0], |_| {
            heard += 1;
            shown();
            false
        }));
        assert_eq!(heard, 1);
    }

    #[test]
    fn a_used_key_stays_with_the_menu_until_its_release() {
        assert!(key(7, true, false, true, || true));
        assert!(key(7, true, true, true, || unreachable!()));
        assert!(key(7, false, false, false, || unreachable!()));
        assert!(!key(7, false, false, false, || unreachable!()));
        // An unused key goes on to the application.
        assert!(!key(7, true, false, true, || false));
        assert!(!key(7, true, true, true, || unreachable!()));
        assert!(!key(7, false, false, false, || unreachable!()));
        // The menu took the release.
        assert!(key(7, true, false, true, || release(7)));
        assert!(!holds(7));
        // A new press without a menu request is a plain key again.
        assert!(key(7, true, false, true, || true));
        assert!(!key(7, true, false, false, || unreachable!()));
        assert!(key(8, true, false, true, || true));
        forget();
        assert!(!holds(8));
    }
}
