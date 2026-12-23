//! Disabled controls, accessible names and descriptions, and picker group
//! titles. All of them are stored beside the items.
use crate::{Kind, Style, Ui, layout::Control, layout::Layout};

impl Ui {
    /// With `enabled` false, every control that `content` adds is disabled. The
    /// system's disabled state is used: it takes no input or focus and screen
    /// readers report it. A picker added this way stays closed. An inner
    /// `enabled(true, ..)` does not enable anything again.
    pub fn enabled(&mut self, enabled: bool, content: impl FnOnce(&mut Ui)) {
        let outer = self.disabling;
        self.disabling = outer || !enabled;
        let start = self.items.len();
        content(self);
        self.disabling = outer;
        if !enabled {
            self.disabled.extend(start..self.items.len());
        }
    }

    /// False for an item inside [`Ui::enabled`] with `false`, or one turned off
    /// with [`Control::enabled`].
    pub fn is_enabled(&self, index: usize) -> bool {
        !self.disabled.contains(&index)
    }

    /// A disabled item that has a native control to disable. Backends leave
    /// text, boxes, pictures and surfaces as they are.
    #[doc(hidden)]
    pub fn disables(&self, index: usize) -> bool {
        !self.is_enabled(index) && self.items.get(index).is_some_and(|i| is_control(&i.kind))
    }

    /// Give the progress bars that `content` adds a name for screen readers.
    /// Nothing changes on screen.
    pub fn progress_label(&mut self, label: impl Into<String>, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        let label = label.into();
        for item in &mut self.items[start..] {
            if matches!(item.kind, Kind::Progress(_) | Kind::IndeterminateProgress) {
                item.text.clone_from(&label);
            }
        }
    }

    /// Describe the controls that `content` adds, such as a switch, to screen
    /// readers. Nothing changes on screen. See [`Control::description`] for a
    /// visible description of a flow switch.
    pub fn description(&mut self, text: impl Into<String>, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        let text = text.into();
        for index in start..self.items.len() {
            if is_control(&self.items[index].kind) && !text.is_empty() {
                self.descriptions.insert(index, text.clone());
            }
        }
    }

    /// The description set on an item.
    pub fn item_description(&self, index: usize) -> Option<&str> {
        self.descriptions.get(&index).map(String::as_str)
    }

    /// Titles for groups in the list of the picker with this `prefix`, as
    /// `(id of the first choice in the group, title)`. A group runs until the
    /// next one starts. A title is text: it cannot be chosen and keyboard
    /// navigation passes over it. Call before adding the picker.
    pub fn choice_groups(&mut self, prefix: &str, groups: &[(&str, &str)]) {
        self.choice_groups.insert(
            prefix.to_owned(),
            groups
                .iter()
                .map(|&(id, title)| (id.to_owned(), title.to_owned()))
                .collect(),
        );
    }

    /// The group title of each choice, in the order of `items`.
    pub(crate) fn group_titles<'a>(
        &self,
        prefix: &str,
        items: &[(&str, &str)],
        groups: &'a mut Vec<(String, String)>,
    ) -> Vec<Option<&'a str>> {
        *groups = self.choice_groups.get(prefix).cloned().unwrap_or_default();
        let mut current = None;
        items
            .iter()
            .map(|(id, _)| {
                if let Some((_, title)) = groups.iter().find(|(first, _)| first == id) {
                    current = Some(title.as_str());
                }
                current
            })
            .collect()
    }
}

fn is_control(kind: &Kind) -> bool {
    matches!(
        kind,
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
}

impl Layout<'_> {
    /// As [`Ui::enabled`], for flow controls.
    pub fn enabled(&mut self, enabled: bool, content: impl FnOnce(&mut Self)) {
        let outer = self.ui.disabling;
        self.ui.disabling = outer || !enabled;
        let start = self.ui.items.len();
        content(self);
        self.ui.disabling = outer;
        if !enabled {
            self.ui.disabled.extend(start..self.ui.items.len());
        }
    }

    /// As [`Ui::choice_groups`].
    pub fn choice_groups(&mut self, prefix: &str, groups: &[(&str, &str)]) {
        self.ui.choice_groups(prefix, groups);
    }
}

impl Control<'_> {
    /// Disable this control, as [`Ui::enabled`].
    pub fn enabled(self, enabled: bool) -> Self {
        if let Some(index) = self.index
            && !enabled
        {
            self.ui.disabled.insert(index);
        }
        self
    }

    /// Describe this control to screen readers. A switch with a visible label
    /// also shows the description under it.
    pub fn description(self, text: impl AsRef<str>) -> Self {
        let text = text.as_ref();
        let Some(index) = self.index.filter(|_| !text.is_empty()) else {
            return self;
        };
        self.ui.descriptions.insert(index, text.to_owned());
        let Some(item) = self.ui.items.get(index) else {
            return self;
        };
        if !matches!(item.kind, Kind::Switch(_)) {
            return self;
        }
        let name = item.text.clone();
        // The label is added right before or after its switch.
        let label = [index.checked_sub(1), Some(index + 1)]
            .into_iter()
            .flatten()
            .find(|&at| {
                self.ui
                    .items
                    .get(at)
                    .is_some_and(|i| matches!(i.kind, Kind::Text(_)) && i.text == name)
            });
        if let Some(label) = label {
            let [x, y, w, h] = self.ui.items[label].rect;
            self.ui.items[label].rect = [x, y, w, h / 2];
            self.ui
                .text([x, y + h / 2, w, h - h / 2], text, Style::Muted);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::forms::ChoiceKey;
    use crate::{Action, Button, Cursor, Kind, State, Style, Ui};

    const ZONES: &[(&str, &str)] = &[("kr", "Seoul"), ("jp", "Tokyo"), ("fr", "Paris")];

    #[test]
    fn disabled_content_takes_no_focus_and_keeps_pickers_closed() {
        let mut ui = Ui::default();
        let r = [0, 0, 100, 30];
        ui.button(r, "On", Action::none().id("on"), Button::Normal);
        ui.enabled(false, |ui| {
            ui.field(r, "Name", "name", false);
            ui.enabled(true, |ui| {
                ui.button(r, "Still off", Action::none().id("off"), Button::Normal)
            });
            ui.select(r, "Seoul", true, "zone", ZONES);
        });
        ui.button(r, "After", Action::none().id("after"), Button::Normal);
        assert_eq!(ui.focus_target("on"), Some(0));
        assert_eq!(ui.focus_target("name"), None);
        assert_eq!(ui.focus_target("off"), None);
        assert_eq!(ui.focus_target("zone:toggle"), None);
        assert!(ui.is_enabled(ui.items.len() - 1));
        assert!(!ui.items.iter().any(|i| i.action == "zone:pick:kr"));
        assert!(ui.disables(1) && ui.disables(2));
        // Boxes are not controls.
        assert!(!ui.disables(3) && !ui.is_enabled(3));
    }

    #[test]
    fn flow_controls_can_be_disabled_and_show_no_pointer() {
        let mut ui = Ui::default();
        ui.flow().w(300).h(300).children(|col| {
            col.field("Name", "name").enabled(false);
            col.button("Save").cursor(Cursor::Pointer).enabled(false);
            col.switch("Sync", true).enabled(true);
        });
        ui.flow().w(300).h(100).children(|col| {
            col.enabled(false, |col| col.switch("Off", false).on_change(|_, _| {}));
        });
        assert!(!ui.is_enabled(0) && !ui.is_enabled(1) && ui.is_enabled(2));
        assert!(!ui.is_enabled(ui.items.len() - 2));
        let [x, y, ..] = ui.items[0].rect;
        assert_eq!(ui.cursor_at(x, y + 40), None);
    }

    #[test]
    fn group_titles_are_not_choices_and_do_not_shift_them() {
        let mut ui = Ui::default();
        ui.choice_groups("zone", &[("kr", "Asia"), ("fr", "Europe")]);
        let mut state = State::default();
        ui.select([0, 0, 180, 32], "Tokyo", true, "zone", ZONES);
        let at = |id: &str| ui.items.iter().position(|i| i.action == id).unwrap();
        let title = |text: &str| ui.items.iter().position(|i| i.text == text).unwrap();
        let (kr, jp, fr) = (at("zone:pick:kr"), at("zone:pick:jp"), at("zone:pick:fr"));
        assert!(matches!(ui.items[title("Europe")].kind, Kind::Text(_)));
        assert!(title("Asia") < kr && jp < title("Europe") && title("Europe") < fr);
        assert!(ui.items[title("Europe")].rect[1] >= ui.items[jp].rect[1] + 30);
        assert!(ui.items[fr].rect[1] >= ui.items[title("Europe")].rect[1] + 20);
        assert_eq!(ui.choice_key(ChoiceKey::Down, Some(jp)), Some(fr));
        assert_eq!(ui.choice_key(ChoiceKey::Up, Some(kr)), Some(fr));
        ui.items[fr].handler.run(&mut state);
        assert_eq!(state.get("zone"), "Paris");
    }

    #[test]
    fn a_filtered_list_keeps_the_title_of_each_shown_group() {
        let mut ui = Ui::default();
        ui.choice_groups("zone", &[("kr", "Asia"), ("fr", "Europe")]);
        ui.choice_rows([0, 0, 180, 32], "zone", ZONES, "tok");
        let texts: Vec<_> = ui
            .items
            .iter()
            .filter(|i| matches!(i.kind, Kind::Text(Style::Muted)))
            .map(|i| i.text.as_str())
            .collect();
        assert_eq!(texts, ["Asia"]);
    }

    #[test]
    fn names_and_descriptions_stay_with_their_items() {
        let mut ui = Ui::default();
        ui.progress_label("Upload", |ui| ui.progress([0, 0, 100, 8], 0.5));
        ui.description("Uses data", |ui| {
            ui.switch([0, 20, 50, 30], "Sync", Action::none(), true)
        });
        assert_eq!(ui.accessible_name(0), "Upload");
        assert_eq!(ui.item_description(1), Some("Uses data"));
        ui.flow().w(300).h(100).children(|col| {
            col.switch_label_first("Backup", true).description("Daily");
        });
        let detail = ui.items.last().unwrap();
        let label = &ui.items[ui.items.len() - 3];
        assert_eq!(
            (detail.text.as_str(), label.text.as_str()),
            ("Daily", "Backup")
        );
        assert_eq!(label.rect[1] + label.rect[3], detail.rect[1]);
    }
}
