//! Text fields that report changes while the user types.
use crate::{Kind, Ui, layout::Control};

impl Ui {
    /// Call `Application::edit` whenever the text of the field or text area
    /// with `key` changes, not only when it is committed. Declare it in every
    /// render. Text an input method is still composing is not reported.
    ///
    /// Rendering the reported value leaves the caret, selection and undo
    /// history alone. Rendering another value shows that value.
    pub fn edit_while_typing(&mut self, key: &str) {
        self.typing_edits.insert(key.to_owned());
    }

    #[doc(hidden)]
    pub fn edits_while_typing(&self, key: &str) -> bool {
        self.typing_edits.contains(key)
    }
}

impl Control<'_> {
    /// Report changes while the user types. See [`Ui::edit_while_typing`].
    /// Controls other than text fields ignore it.
    pub fn edit_while_typing(self) -> Self {
        if let Some(item) = self.index.map(|index| &self.ui.items[index])
            && matches!(item.kind, Kind::Field(_))
        {
            let key = item.action.clone();
            self.ui.edit_while_typing(&key);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_chosen_fields_report_while_typing() {
        let mut ui = Ui::default();
        ui.column([0, 0, 300, 200]).children(|col| {
            col.field("Search", "search").secret().edit_while_typing();
            col.field("Name", "name");
            col.checkbox("Save", false).edit_while_typing();
        });
        ui.edit_while_typing("notes");
        assert!(ui.edits_while_typing("search"));
        assert!(ui.edits_while_typing("notes"));
        assert!(!ui.edits_while_typing("name"));
        assert_eq!(ui.typing_edits.len(), 2);
    }
}
