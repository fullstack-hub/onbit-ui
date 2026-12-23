//! A popup being dragged. A Wayland compositor takes the keyboard for the
//! whole move, which must not look like a press outside the popup.
use super::Ptr;
use std::cell::Cell;

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Move {
    #[default]
    None,
    Requested,
    /// The keyboard left after the request.
    Unfocused,
}

impl Move {
    /// Whether a pointer event shows that the move is over. None reaches the
    /// window while the compositor moves it.
    fn ended_by(self, kind: i32, button_held: bool) -> bool {
        match self {
            Self::None => false,
            // GDK_BUTTON_PRESS, and GDK_MOTION_NOTIFY without the button
            _ if kind == 4 || (kind == 3 && !button_held) => true,
            // GDK_ENTER_NOTIFY after the keyboard left. GDK may not have seen
            // the button go up.
            Self::Unfocused => kind == 10,
            Self::Requested => false,
        }
    }
}

thread_local!(static MOVE: Cell<Move> = const { Cell::new(Move::None) });

pub(super) fn begin() {
    MOVE.set(Move::Requested);
}

pub(super) fn focus_left() {
    if MOVE.get() == Move::Requested {
        MOVE.set(Move::Unfocused);
    }
}

pub(super) fn finish() {
    MOVE.set(Move::None);
}

/// Focus-in ends a move only after the keyboard has left. GDK on Wayland makes
/// one up while it requests the move, before the compositor takes over.
pub(super) fn focus_returned() {
    if MOVE.get() == Move::Unfocused {
        finish();
    }
}

pub(super) fn moving() -> bool {
    MOVE.get() != Move::None
}

/// True when this event ends a move, so that focus needs another look.
pub(super) unsafe fn observe(kind: i32, event: Ptr) -> bool {
    if !moving() {
        return false;
    }
    let mut state = 0;
    gdk_event_get_state(event, &mut state);
    // GDK_BUTTON1_MASK
    let ended = MOVE.get().ended_by(kind, state & (1 << 8) != 0);
    if ended {
        finish();
    }
    ended
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_focus_in_that_gdk_makes_up_does_not_end_a_move() {
        finish();
        // gtk_window_begin_move_drag, then gdk_seat_ungrab inside it.
        begin();
        focus_returned();
        focus_left();
        assert!(moving());
        focus_returned();
        assert!(!moving());
    }

    #[test]
    fn a_move_lasts_until_the_pointer_comes_back() {
        finish();
        focus_left();
        assert!(!moving());
        begin();
        // Events before the compositor takes over.
        assert!(!MOVE.get().ended_by(3, true));
        assert!(!MOVE.get().ended_by(10, false));
        focus_left();
        assert!(moving());
        assert!(!MOVE.get().ended_by(3, true));
        assert!(!MOVE.get().ended_by(11, false));
        assert!(!MOVE.get().ended_by(7, false));
        assert!(MOVE.get().ended_by(10, true));
        assert!(MOVE.get().ended_by(3, false));
        assert!(MOVE.get().ended_by(4, false));
        finish();
        assert!(!moving() && !MOVE.get().ended_by(3, false));
    }
}
