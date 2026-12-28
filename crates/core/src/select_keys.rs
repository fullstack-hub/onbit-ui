//! Keys of a picker beyond moving between its open choices.
use crate::{Gesture, Ui, forms::PickerPart};

/// A key that a backend has mapped from its platform's convention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectKey {
    /// Open a closed list.
    Open,
    /// The first choice of an open list.
    First,
    /// The last choice of an open list.
    Last,
}

/// What the backend does, with the item index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectStep {
    Press(usize),
    Focus(usize),
}

impl Ui {
    /// The step for a key while the item `focused` has the keyboard.
    #[doc(hidden)]
    pub fn select_key(&self, key: SelectKey, focused: usize) -> Option<SelectStep> {
        let part = self.picker_part(focused)?;
        if key == SelectKey::Open {
            return (part == PickerPart::Trigger(false) && self.is_enabled(focused))
                .then_some(SelectStep::Press(focused));
        }
        let id = &self.items[focused].action;
        let options = self.gestures.iter().find_map(|gesture| match gesture {
            Gesture::Choice {
                trigger,
                open: true,
                options,
                ..
            } if trigger == id || options.contains(id) => Some(options),
            _ => None,
        })?;
        let choice = if key == SelectKey::First {
            options.first()
        } else {
            options.last()
        }?;
        let at = self.items.iter().position(|item| &item.action == choice)?;
        Some(SelectStep::Focus(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ITEMS: &[(&str, &str)] = &[("a", "A"), ("b", "B"), ("c", "C")];

    #[test]
    fn keys_open_a_closed_list_and_reach_both_ends_of_an_open_one() {
        let mut ui = Ui::default();
        ui.select([0, 0, 180, 32], "A", false, "closed", ITEMS);
        ui.select([200, 0, 180, 32], "A", true, "open", ITEMS);
        let at = |id: &str| ui.items.iter().position(|i| i.action == id).unwrap();
        let closed = at("closed:toggle");
        let open = at("open:toggle");
        let (first, last) = (at("open:pick:a"), at("open:pick:c"));
        assert_eq!(
            ui.select_key(SelectKey::Open, closed),
            Some(SelectStep::Press(closed))
        );
        assert_eq!(ui.select_key(SelectKey::Open, open), None);
        assert_eq!(ui.select_key(SelectKey::First, closed), None);
        assert_eq!(
            ui.select_key(SelectKey::First, last),
            Some(SelectStep::Focus(first))
        );
        assert_eq!(
            ui.select_key(SelectKey::Last, open),
            Some(SelectStep::Focus(last))
        );
    }
}
