//! Keys and focus of text fields, and surfaces that take the keyboard.
use crate::{Kind, Modifiers, Ui, layout::Control};

/// A key that a text field offers to [`Application::field_key`](crate::Application::field_key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKey {
    Escape,
    /// Return and the keypad Enter.
    Enter,
    ArrowUp,
    ArrowDown,
    /// Backspace (Delete on a Mac keyboard) in a field that holds no text. A
    /// field with text keeps the key.
    Backspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldKeyPress {
    pub key: FieldKey,
    pub modifiers: Modifiers,
}

impl Ui {
    /// Offer the keys of [`FieldKey`] pressed in the field or text area with
    /// `key` to [`Application::field_key`](crate::Application::field_key), and
    /// report its focus to
    /// [`Application::field_focus_changed`](crate::Application::field_focus_changed).
    /// Declare it in every render.
    pub fn field_events(&mut self, key: &str) {
        self.event_fields.insert(key.to_owned());
    }

    /// Let the native surface with `name` take the keyboard: a press on it
    /// takes the focus from a native control, and a
    /// [`FocusRequest`](crate::FocusRequest) with its name does the same.
    /// Keys and composed text then arrive as window events. Declare it in every
    /// render.
    pub fn focusable_surface(&mut self, name: &str) {
        self.focusable_surfaces.insert(name.to_owned());
    }

    /// Give the keys as they are pressed, without the input method, while no
    /// native text field or text area has the focus. For games, canvases and
    /// remote screens. Each key arrives as
    /// [`WindowEvent::Key`](crate::WindowEvent::Key), no
    /// [`ImePreedit`](crate::WindowEvent::ImePreedit) or
    /// [`ImeCommit`](crate::WindowEvent::ImeCommit) is sent, and what is being
    /// composed when this starts is dropped, with one empty `ImePreedit`.
    /// Native text fields keep their input method. Needs
    /// [`observes_window_events`](crate::Application::observes_window_events).
    /// Declare it in every render.
    pub fn raw_keyboard(&mut self) {
        self.raw_keyboard = true;
    }

    #[doc(hidden)]
    pub fn reports_field_events(&self, key: &str) -> bool {
        self.event_fields.contains(key)
    }

    /// Whether an item is a surface that takes the keyboard.
    #[doc(hidden)]
    pub fn takes_keyboard(&self, index: usize) -> bool {
        matches!(&self.items[index].kind, Kind::NativeSurface(name)
            if self.focusable_surfaces.contains(name))
    }

    /// The focusable surface that a press at a point lands on. A control or a
    /// panel drawn over the surface takes the press instead.
    #[doc(hidden)]
    pub fn focusable_surface_at(&self, x: i32, y: i32) -> Option<&str> {
        if self.focusable_surfaces.is_empty() {
            return None;
        }
        let top = (0..self.items.len()).rev().find(|&index| {
            let item = &self.items[index];
            let covers = !item.action.is_empty()
                || matches!(item.kind, Kind::Box(..) | Kind::NativeSurface(_));
            covers && self.item_contains(index, x, y)
        })?;
        match &self.items[top].kind {
            Kind::NativeSurface(name) if self.takes_keyboard(top) => Some(name),
            _ => None,
        }
    }
}

impl Control<'_> {
    /// Offer keys and report focus. See [`Ui::field_events`]. Controls other
    /// than text fields ignore it.
    pub fn field_events(self) -> Self {
        if let Some(item) = self.index.map(|index| &self.ui.items[index])
            && matches!(item.kind, Kind::Field(_))
        {
            let key = item.action.clone();
            self.ui.field_events(&key);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::{Action, Button, Fill, FocusRequest, Style, Ui};

    #[test]
    fn only_chosen_fields_report_events() {
        let mut ui = Ui::default();
        ui.column([0, 0, 300, 200]).children(|col| {
            col.field("Find", "find").field_events();
            col.field("Name", "name");
            col.checkbox("Save", false).field_events();
        });
        ui.field_events("notes");
        assert!(ui.reports_field_events("find"));
        assert!(!ui.reports_field_events("name"));
        assert_eq!(ui.event_fields.len(), 2);
    }

    #[test]
    fn keys_are_raw_only_when_the_view_asks() {
        let mut ui = Ui::default();
        assert!(!ui.raw_keyboard);
        ui.raw_keyboard();
        assert!(ui.raw_keyboard);
    }

    #[test]
    fn presses_and_requests_reach_only_focusable_surfaces() {
        let mut ui = Ui::default();
        ui.native_surface([0, 0, 400, 300], "terminal");
        ui.native_surface([400, 0, 100, 300], "preview");
        ui.text([10, 10, 100, 20], "Label", Style::Body);
        ui.panel([0, 200, 100, 100], Fill::Card, 0);
        ui.button(
            [200, 0, 80, 30],
            "Close",
            Action::none().id("close"),
            Button::Normal,
        );
        assert_eq!(ui.focusable_surface_at(5, 5), None);
        assert_eq!(ui.focus_target("terminal"), None);
        ui.focusable_surface("terminal");
        assert_eq!(ui.focusable_surface_at(20, 15), Some("terminal"));
        assert_eq!(ui.focusable_surface_at(50, 250), None);
        assert_eq!(ui.focusable_surface_at(210, 10), None);
        assert_eq!(ui.focusable_surface_at(450, 10), None);
        assert_eq!(ui.focusable_surface_at(600, 10), None);
        assert_eq!(ui.focus_target("terminal"), Some(0));
        assert_eq!(ui.focus_target("preview"), None);
        assert_eq!(FocusRequest::new("terminal").action, "terminal");
    }
}
