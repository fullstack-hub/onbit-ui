//! Moving the keyboard focus to a control the application names.
use crate::{Kind, Ui};

/// See [`Application::take_focus_request`](crate::Application::take_focus_request).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusRequest {
    /// Action key of the control, as given to [`Action::id`](crate::Action::id)
    /// or as the key of a text field, or the name of a surface declared with
    /// [`Ui::focusable_surface`].
    pub action: String,
    /// Select all the text of a text field or editor. Otherwise the caret is
    /// put after the last character.
    pub select_all: bool,
}

impl FocusRequest {
    /// Give the keyboard back to the window after pressing drawn content
    /// on Windows or Linux. Does not activate a background window.
    pub fn window() -> Self {
        Self::new("")
    }

    #[doc(hidden)]
    pub fn targets_window(&self) -> bool {
        self.action.is_empty()
    }

    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            select_all: false,
        }
    }

    pub fn select_all(mut self) -> Self {
        self.select_all = true;
        self
    }
}

impl Ui {
    /// The item that takes the focus for an action key. `None` when the view
    /// has no such control that can have the keyboard focus.
    pub fn focus_target(&self, action: &str) -> Option<usize> {
        if action.is_empty() {
            return None;
        }
        let control = self.items.iter().enumerate().position(|(index, item)| {
            self.is_enabled(index)
                && item.action == action
                && matches!(
                    item.kind,
                    Kind::Btn(_)
                        | Kind::Field(_)
                        | Kind::TextArea
                        | Kind::Range(_)
                        | Kind::Calendar(_)
                        | Kind::Check(_)
                        | Kind::Radio { .. }
                        | Kind::Switch(_)
                        | Kind::Tree(_)
                )
        });
        control.or_else(|| {
            (0..self.items.len()).find(|&index| {
                matches!(&self.items[index].kind, Kind::NativeSurface(name) if name == action)
                    && self.takes_keyboard(index)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{Action, Button, Style, Ui};

    #[test]
    fn only_controls_can_take_the_focus() {
        let mut ui = Ui::default();
        let r = [0, 0, 100, 30];
        ui.text(r, "name", Style::Body);
        ui.field(r, "Name", "name", false);
        ui.button(r, "Save", Action::none().id("save"), Button::Primary);
        assert_eq!(ui.focus_target("name"), Some(1));
        assert_eq!(ui.focus_target("save"), Some(2));
        assert_eq!(ui.focus_target("missing"), None);
        assert_eq!(ui.focus_target(""), None);
    }
}

#[test]
fn focus_window_needs_no_control_or_surface() {
    let request = FocusRequest::window();
    assert!(request.targets_window());
    assert!(!request.select_all);
    assert!(!FocusRequest::new("viewer").targets_window());
    assert_eq!(Ui::default().focus_target(&request.action), None);
}
