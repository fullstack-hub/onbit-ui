//! Ownership belongs to the window, independent of the current native children.
use onbit_core::PointerKind;

#[derive(Default)]
pub(crate) struct Capture(bool);

impl Capture {
    pub(crate) fn route(&mut self, kind: PointerKind, on_button: bool) -> bool {
        match kind {
            PointerKind::Down(0) => {
                self.0 = on_button;
                on_button
            }
            PointerKind::Move => self.0,
            PointerKind::Up(0) => self.cancel(),
            _ => false,
        }
    }

    pub(crate) fn cancel(&mut self) -> bool {
        std::mem::take(&mut self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PointerKind::*;
    use onbit_core::{Action, Button, Ui};

    #[test]
    fn only_the_matching_enabled_button_passes_primary_presses() {
        let mut ui = Ui::default();
        ui.window_press("tile");
        ui.window_press("");
        for key in ["tile", "other", ""] {
            ui.button([0, 0, 40, 40], "", Action::none().id(key), Button::Normal);
        }
        ui.field([0, 40, 40, 40], "", "tile", false);
        assert!(ui.uses_window_press(0));
        assert_eq!(ui.items[0].event().key(), "tile");
        for i in 1..=ui.items.len() {
            assert!(!ui.uses_window_press(i));
        }
        ui.disabled.insert(0);
        assert!(!ui.uses_window_press(0));
    }

    #[test]
    fn the_original_press_decides_even_after_replacement_or_leaving() {
        let mut held = Capture::default();
        assert!(!held.route(Down(1), true));
        assert!(!held.route(Move, true));
        assert!(held.route(Down(0), true));
        assert!(!held.route(Leave, false));
        assert!(held.route(Move, false));
        assert!(!held.route(Up(1), false));
        assert!(held.route(Move, true));
        assert!(held.route(Up(0), false));
        assert!(!held.route(Move, true));
        assert!(!held.route(Up(0), true));
        assert!(!held.route(Down(0), false));
        assert!(!held.route(Move, true));
        assert!(!held.route(Up(0), true));
        assert!(held.route(Down(0), true));
        assert!(held.cancel());
        assert!(!held.route(Up(0), true));
    }
}
