//! Reusable configuration for form controls.
use crate::Ui;
pub use onbit_core::forms::*;

pub struct NumberInput<'a> {
    key: &'a str,
    step: i64,
    width: Option<i32>,
}
impl<'a> NumberInput<'a> {
    pub fn new(key: &'a str) -> Self {
        Self {
            key,
            step: 1,
            width: None,
        }
    }
    pub fn step(mut self, step: i64) -> Self {
        self.step = step;
        self
    }
    pub fn width(mut self, width: i32) -> Self {
        self.width = Some(width.max(0));
        self
    }
    pub fn show(&self, ui: &mut Ui, mut bounds: [i32; 4]) {
        if let Some(width) = self.width {
            bounds[2] = width.min(bounds[2]);
        }
        ui.number_input_by(bounds, self.key, self.step);
    }
}
pub struct Stepper<'a> {
    key: &'a str,
    value: i64,
    step: i64,
    bounds: Option<(i64, i64)>,
}
impl<'a> Stepper<'a> {
    pub fn new(key: &'a str) -> Self {
        Self {
            key,
            value: 0,
            step: 1,
            bounds: None,
        }
    }
    pub fn value(mut self, value: i64) -> Self {
        self.value = value;
        self
    }
    pub fn step(mut self, step: i64) -> Self {
        self.step = step;
        self
    }
    pub fn range(mut self, min: i64, max: i64) -> Self {
        self.bounds = (min <= max).then_some((min, max));
        self
    }
    pub fn show(&self, ui: &mut Ui, bounds: [i32; 4]) {
        let value = self
            .bounds
            .map_or(self.value, |(min, max)| self.value.clamp(min, max));
        let start = ui.items.len();
        ui.stepper_by(bounds, value, self.key, self.step);
        if let Some((min, max)) = self.bounds {
            for (suffix, delta) in [("down", -self.step.max(1)), ("up", self.step.max(1))] {
                let id = format!("{}:{suffix}", self.key);
                if let Some(item) = ui.items[start..].iter_mut().find(|item| item.action == id) {
                    let key = self.key.to_owned();
                    item.handler = crate::Action::new(move |state| {
                        let value = state
                            .get(&key)
                            .parse::<i64>()
                            .unwrap_or(value)
                            .clamp(min, max)
                            .saturating_add(delta)
                            .clamp(min, max);
                        state.set(&key, value.to_string());
                    })
                    .id(id);
                }
            }
        }
    }
}
pub struct TimePicker<'a> {
    key: &'a str,
    minutes: i32,
    width: Option<i32>,
}
impl<'a> TimePicker<'a> {
    pub fn new(key: &'a str) -> Self {
        Self {
            key,
            minutes: 1,
            width: None,
        }
    }
    pub fn minutes(mut self, minutes: i32) -> Self {
        self.minutes = minutes;
        self
    }
    pub fn width(mut self, width: i32) -> Self {
        self.width = Some(width.max(0));
        self
    }
    pub fn show(&self, ui: &mut Ui, mut bounds: [i32; 4]) {
        if let Some(width) = self.width {
            bounds[2] = width.min(bounds[2]);
        }
        ui.time_picker_by(bounds, self.key, self.minutes);
    }
}
pub struct SettingRow<'a> {
    label_style: crate::Style,
    divider: bool,
    label: &'a str,
    description: &'a str,
}
impl<'a> SettingRow<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label_style: crate::Style::Heading,
            divider: true,
            label,
            description: "",
        }
    }
    pub fn label_style(mut self, value: crate::Style) -> Self {
        self.label_style = value;
        self
    }
    pub fn divider(mut self, value: bool) -> Self {
        self.divider = value;
        self
    }
    pub fn description(mut self, description: &'a str) -> Self {
        self.description = description;
        self
    }
    pub fn show(&self, ui: &mut Ui, bounds: [i32; 4]) {
        let [x, y, w, h] = bounds;
        if self.description.is_empty() {
            ui.text(bounds, self.label, self.label_style);
        } else {
            ui.text([x, y, w, h.min(29)], self.label, self.label_style);
            if h > 30 {
                ui.text(
                    [x, y + 30, w, h - 30],
                    self.description,
                    crate::Style::Muted,
                );
            }
        }
        if self.divider {
            ui.separator([x, y + h - 1, w, 1]);
        }
    }
}

pub struct RadioGroup<'a> {
    key: &'a str,
    choices: &'a [(&'a str, &'a str)],
    current: &'a str,
    vertical: bool,
}
impl<'a> RadioGroup<'a> {
    pub fn new(key: &'a str, choices: &'a [(&'a str, &'a str)]) -> Self {
        Self {
            key,
            choices,
            current: "",
            vertical: false,
        }
    }
    pub fn current(mut self, value: &'a str) -> Self {
        self.current = value;
        self
    }
    pub fn vertical(mut self, value: bool) -> Self {
        self.vertical = value;
        self
    }
    pub fn show(&self, layout: &mut onbit_core::layout::Layout<'_>) {
        if self.vertical {
            layout.radio_group_vertical(self.choices, self.key, self.current)
        } else {
            layout.radio_group(self.choices, self.key, self.current)
        }
    }
}
pub struct Rating<'a> {
    key: &'a str,
    maximum: u8,
    current: u8,
    style: RatingStyle,
}
impl<'a> Rating<'a> {
    pub fn new(key: &'a str) -> Self {
        Self {
            key,
            maximum: 5,
            current: 0,
            style: RatingStyle::Filled,
        }
    }
    pub fn maximum(mut self, value: u8) -> Self {
        self.maximum = value;
        self
    }
    pub fn current(mut self, value: u8) -> Self {
        self.current = value;
        self
    }
    pub fn style(mut self, value: RatingStyle) -> Self {
        self.style = value;
        self
    }
    pub fn show(&self, ui: &mut Ui, bounds: [i32; 4]) {
        ui.rating_with_style(bounds, self.maximum, self.key, self.current, self.style);
    }
}
pub struct Slider<'a> {
    suffix: &'a str,
    show_value: bool,
    label: &'a str,
    key: &'a str,
    range: SliderRange,
}
impl<'a> Slider<'a> {
    pub fn new(label: &'a str, key: &'a str, range: SliderRange) -> Self {
        Self {
            suffix: "",
            show_value: false,
            label,
            key,
            range,
        }
    }
    pub fn suffix(mut self, value: &'a str) -> Self {
        self.suffix = value;
        self
    }
    pub fn show_value(mut self, value: bool) -> Self {
        self.show_value = value;
        self
    }
    pub fn label(mut self, value: &'a str) -> Self {
        self.label = value;
        self
    }
    pub fn show_labeled(&self, layout: &mut onbit_core::layout::Layout<'_>, state: &crate::State) {
        layout.slot(540, 30, |ui, [x, y, w, h]| {
            let space = if self.show_value { 80.min(w / 2) } else { 0 };
            ui.text([x, y, w - space, h], self.label, crate::Style::Heading);
            if self.show_value {
                ui.text(
                    [x + w - space, y, space, h],
                    format!("{}{}", self.range.value(state.get(self.key)), self.suffix),
                    crate::Style::Accent,
                );
            }
        });
        self.show(layout)
    }
    pub fn range(mut self, value: SliderRange) -> Self {
        self.range = value;
        self
    }
    pub fn show(&self, layout: &mut onbit_core::layout::Layout<'_>) {
        layout.slider(self.label, self.key, self.range);
    }
}
pub struct Select<'a> {
    key: &'a str,
    choices: &'a [(&'a str, &'a str)],
    initial: &'a str,
    clear: Option<&'a str>,
    groups: &'a [(&'a str, &'a str)],
    enabled: bool,
}
impl<'a> Select<'a> {
    pub fn new(key: &'a str, choices: &'a [(&'a str, &'a str)]) -> Self {
        Self {
            key,
            choices,
            initial: "",
            clear: None,
            groups: &[],
            enabled: true,
        }
    }
    pub fn initial(mut self, value: &'a str) -> Self {
        self.initial = value;
        self
    }
    pub fn clear_label(mut self, value: Option<&'a str>) -> Self {
        self.clear = value;
        self
    }
    /// Group titles, as [`Ui::choice_groups`].
    pub fn groups(mut self, value: &'a [(&'a str, &'a str)]) -> Self {
        self.groups = value;
        self
    }
    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
    pub fn show(&self, layout: &mut onbit_core::layout::Layout<'_>, state: &crate::State) {
        if !self.groups.is_empty() {
            layout.choice_groups(self.key, self.groups);
        }
        layout.enabled(self.enabled, |layout| {
            if let Some(label) = self.clear {
                layout.clearable_dropdown(state, self.key, self.initial, self.choices, label)
            } else {
                layout.dropdown(state, self.key, self.initial, self.choices)
            }
        });
    }
}
#[derive(Clone, Copy, Default)]
pub enum SearchMatch {
    #[default]
    Contains,
    StartsWith,
}
pub struct ComboBox<'a> {
    key: &'a str,
    choices: &'a [(&'a str, &'a str)],
    field: &'a str,
    limit: Option<usize>,
    search_match: SearchMatch,
    groups: &'a [(&'a str, &'a str)],
    enabled: bool,
}
impl<'a> ComboBox<'a> {
    pub fn new(key: &'a str, choices: &'a [(&'a str, &'a str)]) -> Self {
        Self {
            key,
            choices,
            field: key,
            limit: None,
            search_match: SearchMatch::Contains,
            groups: &[],
            enabled: true,
        }
    }
    pub fn field(mut self, field: &'a str) -> Self {
        self.field = field;
        self
    }
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }
    /// Group titles, as [`Ui::choice_groups`].
    pub fn groups(mut self, value: &'a [(&'a str, &'a str)]) -> Self {
        self.groups = value;
        self
    }
    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
    pub fn search_match(mut self, search_match: SearchMatch) -> Self {
        self.search_match = search_match;
        self
    }
    pub fn show(&self, layout: &mut onbit_core::layout::Layout<'_>, state: &crate::State) {
        let query = state.get(self.field).trim().to_lowercase();
        // Groups are assigned over every choice, so a filtered list keeps the
        // title of a group whose first choice is hidden.
        let mut title = None;
        let mut titles = Vec::new();
        let choices: Vec<_> = self
            .choices
            .iter()
            .copied()
            .map(|choice| {
                if let Some(&(_, next)) = self.groups.iter().find(|(id, _)| *id == choice.0) {
                    title = Some(next);
                }
                (choice, title)
            })
            .filter(|((_, label), _)| {
                let label = label.to_lowercase();
                match self.search_match {
                    SearchMatch::Contains => label.contains(&query),
                    SearchMatch::StartsWith => label.starts_with(&query),
                }
            })
            .take(self.limit.unwrap_or(usize::MAX))
            .map(|(choice, title)| {
                if let Some(title) = title
                    && titles.last().is_none_or(|&(_, last)| last != title)
                {
                    titles.push((choice.0, title));
                }
                choice
            })
            .collect();
        if !titles.is_empty() {
            layout.choice_groups(self.key, &titles);
        }
        layout.enabled(self.enabled, |layout| {
            layout.combobox(
                self.field,
                self.key,
                &choices,
                state.get(self.field),
                state.on(&format!("{}.open", self.key)),
            )
        });
    }
}
pub struct ColorPicker<'a> {
    swatch_height: i32,
    limit: usize,
    key: &'a str,
    colors: &'a [(&'a str, &'a str)],
    current: &'a str,
}
impl<'a> ColorPicker<'a> {
    pub fn new(key: &'a str, colors: &'a [(&'a str, &'a str)]) -> Self {
        Self {
            swatch_height: 45,
            limit: usize::MAX,
            key,
            colors,
            current: "",
        }
    }
    pub fn swatch_height(mut self, value: i32) -> Self {
        self.swatch_height = value;
        self
    }
    pub fn limit(mut self, value: usize) -> Self {
        self.limit = value;
        self
    }
    pub fn current(mut self, value: &'a str) -> Self {
        self.current = value;
        self
    }
    pub fn colors(mut self, value: &'a [(&'a str, &'a str)]) -> Self {
        self.colors = value;
        self
    }
    pub fn show(&self, layout: &mut onbit_core::layout::Layout<'_>) {
        let colors = &self.colors[..self.limit.min(self.colors.len())];
        layout.slot(560, self.swatch_height.max(1), |ui, r| {
            ui.color_picker(r, colors, self.key, self.current)
        });
    }
}
pub struct TextArea<'a> {
    placeholder: &'a str,
    history: Option<&'a str>,
    history_labels: [&'a str; 3],
    label: &'a str,
    key: &'a str,
    width: i32,
    height: i32,
    while_typing: bool,
    field_events: bool,
    enabled: bool,
}
impl<'a> TextArea<'a> {
    pub fn new(label: &'a str, key: &'a str) -> Self {
        Self {
            label,
            key,
            placeholder: "",
            history: None,
            history_labels: ["Apply", "Undo", "Redo"],
            width: 580,
            height: 150,
            while_typing: false,
            field_events: false,
            enabled: true,
        }
    }
    pub fn label(mut self, value: &'a str) -> Self {
        self.label = value;
        self
    }
    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
    /// Shown while the editor is empty, as [`Ui::placeholder`].
    pub fn placeholder(mut self, value: &'a str) -> Self {
        self.placeholder = value;
        self
    }
    /// Call `Application::edit` whenever the text changes. See
    /// [`Ui::edit_while_typing`].
    pub fn edit_while_typing(mut self, value: bool) -> Self {
        self.while_typing = value;
        self
    }
    /// Offer keys and report focus. See [`Ui::field_events`].
    pub fn field_events(mut self, value: bool) -> Self {
        self.field_events = value;
        self
    }
    /// Bind a separate edit-history key and reserve a row below the editor.
    pub fn history(mut self, key: Option<&'a str>) -> Self {
        self.history = key;
        self
    }
    pub fn history_labels(mut self, labels: [&'a str; 3]) -> Self {
        self.history_labels = labels;
        self
    }
    pub fn size(mut self, width: i32, height: i32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
    pub fn show(&self, layout: &mut onbit_core::layout::Layout<'_>) {
        layout.enabled(self.enabled, |layout| self.parts(layout));
    }
    fn parts(&self, layout: &mut onbit_core::layout::Layout<'_>) {
        layout.slot(self.width, self.height, |ui, bounds| {
            ui.placeholder(self.placeholder, |ui| {
                ui.text_area(bounds, self.label, self.key)
            });
            if self.while_typing {
                ui.edit_while_typing(self.key);
            }
            if self.field_events {
                ui.field_events(self.key);
            }
        });
        if let Some(history) = self.history {
            layout.slot(self.width, 40, |ui, bounds| {
                let width = (bounds[2] - 20) / 3;
                if width < 1 {
                    return;
                }
                ui.row(bounds).gap(10).children(|row| {
                    for (i, label) in self.history_labels.iter().enumerate() {
                        let (key, name) = (self.key.to_owned(), history.to_owned());
                        let btn = row.button(label).w(width);
                        let btn = if i == 0 { btn.primary() } else { btn };
                        btn.on_click(move |state| {
                            let history = EditHistory::new(&name);
                            if i == 0 {
                                history.commit(state, state.get(&key).to_owned());
                            } else {
                                history.shift(state, i == 2);
                                state.set(&key, history.current(state).to_owned());
                            }
                        });
                    }
                })
            });
        }
    }
}
pub struct Switch<'a> {
    label: &'a str,
    checked: bool,
    label_first: bool,
    description: &'a str,
    enabled: bool,
}
impl<'a> Switch<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            checked: false,
            label_first: false,
            description: "",
            enabled: true,
        }
    }
    pub fn checked(mut self, value: bool) -> Self {
        self.checked = value;
        self
    }
    /// Shown under the label and read by screen readers.
    pub fn description(mut self, value: &'a str) -> Self {
        self.description = value;
        self
    }
    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
    pub fn label_first(mut self, value: bool) -> Self {
        self.label_first = value;
        self
    }
    pub fn show<'b>(
        &self,
        layout: &'b mut onbit_core::layout::Layout<'_>,
    ) -> onbit_core::layout::Control<'b> {
        let switch = if self.label_first {
            layout.switch_label_first(self.label, self.checked)
        } else {
            layout.switch(self.label, self.checked)
        };
        switch.description(self.description).enabled(self.enabled)
    }
}
pub struct Calendar<'a> {
    reset_style: crate::Button,
    reset_date: Option<Date>,
    label: &'a str,
    key: &'a str,
    selected: Date,
}
impl<'a> Calendar<'a> {
    pub fn new(label: &'a str, key: &'a str, selected: Date) -> Self {
        Self {
            reset_style: crate::Button::Plain,
            reset_date: None,
            label,
            key,
            selected,
        }
    }
    pub fn reset_style(mut self, value: crate::Button) -> Self {
        self.reset_style = value;
        self
    }
    pub fn reset_date(mut self, value: Option<Date>) -> Self {
        self.reset_date = value;
        self
    }
    pub fn label(mut self, value: &'a str) -> Self {
        self.label = value;
        self
    }
    pub fn selected(mut self, value: Date) -> Self {
        self.selected = value;
        self
    }
    pub fn show(&self, ui: &mut Ui, bounds: [i32; 4]) {
        ui.calendar(bounds, self.label, self.key, self.selected);
    }
    /// Restore the date and optional visible-month binding to their initial state.
    pub fn reset_button(
        &self,
        ui: &mut Ui,
        bounds: [i32; 4],
        label: &str,
        month_key: Option<&str>,
    ) {
        let key = self.key.to_owned();
        let month_key = month_key.map(str::to_owned);
        let reset = self.reset_date.map(|d| d.to_string()).unwrap_or_default();
        ui.button(
            bounds,
            label,
            crate::Action::new(move |state| {
                state.set(&key, reset.clone());
                if let Some(month_key) = &month_key {
                    state.set(month_key, "");
                }
            }),
            self.reset_style,
        );
    }
}
pub struct Flow {
    width: i32,
    height: i32,
    padding_x: i32,
    padding_y: i32,
    gap: i32,
    horizontal: bool,
    centered: bool,
}
impl Flow {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            padding_x: 0,
            padding_y: 0,
            gap: 0,
            horizontal: false,
            centered: false,
        }
    }
    pub fn padding_x(mut self, value: i32) -> Self {
        self.padding_x = value;
        self
    }
    pub fn padding_y(mut self, value: i32) -> Self {
        self.padding_y = value;
        self
    }
    pub fn gap(mut self, value: i32) -> Self {
        self.gap = value;
        self
    }
    pub fn horizontal(mut self, value: bool) -> Self {
        self.horizontal = value;
        self
    }
    pub fn centered(mut self, value: bool) -> Self {
        self.centered = value;
        self
    }
    pub fn show(&self, ui: &mut Ui, children: impl FnOnce(&mut onbit_core::layout::Layout<'_>)) {
        let mut flow = ui
            .flow()
            .w(self.width)
            .h(self.height)
            .px(self.padding_x)
            .py(self.padding_y)
            .gap(self.gap);
        if self.horizontal {
            flow = flow.row();
        } else {
            flow = flow.col();
        }
        if self.centered {
            flow = flow.center();
        }
        flow.children(children);
    }
}
/// Bind a field and its validation message while composing a form layout.
pub struct Form<'a> {
    height: i32,
    secure: bool,
    key: &'a str,
    placeholder: &'a str,
    error: &'a str,
}
impl<'a> Form<'a> {
    pub fn new(key: &'a str) -> Self {
        Self {
            height: 40,
            secure: false,
            key,
            placeholder: "",
            error: "",
        }
    }
    pub fn height(mut self, value: i32) -> Self {
        self.height = value;
        self
    }
    pub fn secure(mut self, value: bool) -> Self {
        self.secure = value;
        self
    }
    pub fn placeholder(mut self, value: &'a str) -> Self {
        self.placeholder = value;
        self
    }
    pub fn error(mut self, value: &'a str) -> Self {
        self.error = value;
        self
    }
    pub fn field<'b>(
        &self,
        layout: &'b mut onbit_core::layout::Layout<'_>,
    ) -> onbit_core::layout::Control<'b> {
        let field = layout.field_sized(self.placeholder, self.key, 220, self.height);
        if self.secure { field.secret() } else { field }
    }
    pub fn show_error(&self, ui: &mut Ui, bounds: [i32; 4]) {
        ui.form_error(bounds, self.error);
    }
}
impl Calendar<'_> {
    pub fn show_month<M, D>(
        &self,
        ui: &mut Ui,
        bounds: [i32; 4],
        month: Date,
        on_month: M,
        on_select: D,
    ) where
        M: Fn(&mut crate::State, Date) + Clone + 'static,
        D: Fn(&mut crate::State, Date) + Clone + 'static,
    {
        ui.month_grid(bounds, month, self.selected, on_month, on_select);
    }
}
