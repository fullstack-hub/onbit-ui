//! Fields and text areas whose text can be selected and copied but not
//! changed. Stored beside the items.
use crate::{
    Kind, Ui,
    layout::{Control, Layout},
};

impl Ui {
    /// Make the text fields and text areas that `content` adds read-only: they
    /// keep the focus, selection and copying, take no edits, and screen readers
    /// do not offer to edit them. The application can still change their text.
    pub fn read_only(&mut self, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        for index in start..self.items.len() {
            self.lock(index);
        }
    }

    /// True for a field or text area made read-only.
    pub fn is_read_only(&self, index: usize) -> bool {
        self.read_only.contains(&index)
    }

    fn lock(&mut self, index: usize) {
        if matches!(self.items[index].kind, Kind::Field(_) | Kind::TextArea) {
            self.read_only.insert(index);
        }
    }
}

impl Layout<'_> {
    /// As [`Ui::read_only`], for flow controls.
    pub fn read_only(&mut self, content: impl FnOnce(&mut Self)) {
        let start = self.ui.items.len();
        content(self);
        for index in start..self.ui.items.len() {
            self.ui.lock(index);
        }
    }
}

impl Control<'_> {
    /// Make this field read-only, as [`Ui::read_only`]. Other controls ignore it.
    pub fn read_only(self, read_only: bool) -> Self {
        if let Some(index) = self.index
            && read_only
        {
            self.ui.lock(index);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::Ui;

    #[test]
    fn only_text_inputs_become_read_only() {
        let mut ui = Ui::default();
        let r = [0, 0, 100, 30];
        ui.field(r, "Name", "name", false).read_only(true);
        ui.field(r, "Other", "other", false).read_only(false);
        ui.read_only(|ui| {
            ui.text_area(r, "Notes", "notes");
            ui.progress(r, 0.5);
        });
        ui.flow().w(300).h(300).children(|col| {
            col.read_only(|col| {
                col.field("Key", "key");
            });
        });
        let locked: Vec<_> = (0..ui.items.len())
            .filter(|&i| ui.is_read_only(i))
            .map(|i| ui.items[i].action.as_str())
            .collect();
        assert_eq!(locked, ["name", "notes", "key"]);
    }
}
