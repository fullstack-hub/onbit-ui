//! Flow layout for composing ordinary controls within a rectangle.
use crate::{Action, Button, State, Style, Ui, Variant};

pub struct Layout<'a> {
    pub(crate) ui: &'a mut Ui,
    rect: [i32; 4],
    padding: i32,
    padding_y: i32,
    width: Option<i32>,
    height: Option<i32>,
    centered: bool,
    background: Option<crate::Fill>,
    radius: i32,
    gap: i32,
    horizontal: bool,
    x: i32,
    y: i32,
    line_height: i32,
}
impl Ui {
    pub fn flow(&mut self) -> Layout<'_> {
        let rect = self.viewport.unwrap_or([0, 0, 800, 600]);
        Layout::new(self, rect, false)
    }
    pub fn column(&mut self, rect: [i32; 4]) -> Layout<'_> {
        Layout::new(self, rect, false)
    }
    pub fn row(&mut self, rect: [i32; 4]) -> Layout<'_> {
        Layout::new(self, rect, true)
    }
}
impl<'a> Layout<'a> {
    fn new(ui: &'a mut Ui, rect: [i32; 4], horizontal: bool) -> Self {
        Self {
            ui,
            rect,
            padding: 0,
            padding_y: 0,
            width: None,
            height: None,
            centered: false,
            background: None,
            radius: 0,
            gap: 0,
            horizontal,
            x: 0,
            y: 0,
            line_height: 0,
        }
    }
    pub fn padding(mut self, value: i32) -> Self {
        self.padding = value.max(0);
        self.padding_y = self.padding;
        self
    }
    pub fn p(self, value: i32) -> Self {
        self.padding(value)
    }
    pub fn px(mut self, value: i32) -> Self {
        self.padding = value.max(0);
        self
    }
    pub fn py(mut self, value: i32) -> Self {
        self.padding_y = value.max(0);
        self
    }
    pub fn w(mut self, value: i32) -> Self {
        self.width = Some(value.max(0));
        self
    }
    pub fn h(mut self, value: i32) -> Self {
        self.height = Some(value.max(0));
        self
    }
    pub fn center(mut self) -> Self {
        self.centered = true;
        self
    }
    pub fn bg(mut self, value: crate::Fill) -> Self {
        self.background = Some(value);
        self
    }
    pub fn rounded(mut self, value: i32) -> Self {
        self.radius = value.max(0);
        self
    }
    pub fn row(mut self) -> Self {
        self.horizontal = true;
        self
    }
    pub fn col(mut self) -> Self {
        self.horizontal = false;
        self
    }
    pub fn gap(mut self, value: i32) -> Self {
        self.gap = value.max(0);
        self
    }
    pub fn children(mut self, render: impl FnOnce(&mut Self)) {
        let width = self.width.unwrap_or(self.rect[2]).min(self.rect[2].max(0));
        let height = self.height.unwrap_or(self.rect[3]).min(self.rect[3].max(0));
        if self.centered {
            self.rect[0] = self.rect[0].saturating_add((self.rect[2].saturating_sub(width)) / 2);
            self.rect[1] = self.rect[1].saturating_add((self.rect[3].saturating_sub(height)) / 2);
        }
        self.rect[2] = width;
        self.rect[3] = height;
        if let Some(fill) = self.background {
            self.ui.panel(self.rect, fill, self.radius);
        }
        self.x = self.padding;
        self.y = self.padding_y;
        render(&mut self);
    }
    fn take(&mut self, width: i32, height: i32) -> Option<[i32; 4]> {
        let inner_w = self.rect[2]
            .saturating_sub(self.padding.saturating_mul(2))
            .max(0);
        let inner_h = self.rect[3]
            .saturating_sub(self.padding_y.saturating_mul(2))
            .max(0);
        let width = if self.horizontal {
            width.min(inner_w)
        } else {
            inner_w
        };
        if width <= 0 || height <= 0 {
            return None;
        }
        if self.horizontal
            && self.x > self.padding
            && self.x.saturating_add(width) > self.padding.saturating_add(inner_w)
        {
            self.x = self.padding;
            self.y = self
                .y
                .saturating_add(self.line_height)
                .saturating_add(self.gap);
            self.line_height = 0;
        }
        if self.y.saturating_add(height) > self.padding_y.saturating_add(inner_h) {
            return None;
        }
        let result = [
            self.rect[0].saturating_add(self.x),
            self.rect[1].saturating_add(self.y),
            width,
            height,
        ];
        if self.horizontal {
            self.x = self.x.saturating_add(width).saturating_add(self.gap);
            self.line_height = self.line_height.max(height);
        } else {
            self.y = self.y.saturating_add(height).saturating_add(self.gap);
        }
        Some(result)
    }
    pub fn heading(&mut self, text: &str) {
        if let Some(r) = self.take(220, 30) {
            self.ui.text(r, text, Style::Heading);
        }
    }
    pub fn body(&mut self, text: &str) {
        if let Some(r) = self.take(220, 26) {
            self.ui.text(r, text, Style::Body);
        }
    }
    pub fn text(&mut self, text: &str) {
        self.body(text);
    }
    pub fn field(&mut self, placeholder: &str, key: &str) -> Control<'_> {
        self.field_sized(placeholder, key, 220, 40)
    }
    pub fn field_sized(
        &mut self,
        placeholder: &str,
        key: &str,
        width: i32,
        height: i32,
    ) -> Control<'_> {
        let index = self.take(width.max(1), height.max(1)).map(|r| {
            let i = self.ui.items.len();
            self.ui.field(r, placeholder, key, false);
            i
        });
        Control { ui: self.ui, index }
    }
    pub fn checkbox(&mut self, label: &str, checked: bool) -> Control<'_> {
        self.checkbox_sized(label, checked, 220, 40)
    }
    pub fn checkbox_sized(
        &mut self,
        label: &str,
        checked: bool,
        width: i32,
        height: i32,
    ) -> Control<'_> {
        let index = self.take(width.max(1), height.max(1)).map(|r| {
            self.ui.check(r, label, Action::none(), checked);
            self.ui.items.len() - 1
        });
        Control { ui: self.ui, index }
    }
    pub fn progress(&mut self, fraction: f64) {
        if let Some(r) = self.take(220, 24) {
            self.ui.progress(r, fraction);
        }
    }
    pub fn indeterminate_progress(&mut self) {
        if let Some(r) = self.take(220, 24) {
            self.ui.indeterminate_progress(r);
        }
    }
    pub fn slot(&mut self, width: i32, height: i32, render: impl FnOnce(&mut Ui, [i32; 4])) {
        if let Some(r) = self.take(width, height) {
            render(self.ui, r);
        }
    }
    pub fn radio_group(&mut self, choices: &[(&str, &str)], prefix: &str, current: &str) {
        self.slot(540, 45, |ui, r| ui.radio_group(r, choices, prefix, current));
    }
    pub fn radio_group_vertical(&mut self, choices: &[(&str, &str)], prefix: &str, current: &str) {
        self.slot(540, 135, |ui, r| {
            ui.radio_group_vertical(r, choices, prefix, current)
        });
    }
    pub fn switch_label_first(&mut self, label: &str, on: bool) -> Control<'_> {
        self.toggle_control(label, on, true)
    }
    pub fn switch(&mut self, label: &str, on: bool) -> Control<'_> {
        self.toggle_control(label, on, false)
    }
    fn toggle_control(&mut self, label: &str, on: bool, label_first: bool) -> Control<'_> {
        let index = self.take(300, 42).map(|r| {
            let start = self.ui.items.len();
            if label_first {
                self.ui.switch_label_first(r, label, Action::none(), on)
            } else {
                self.ui.switch(r, label, Action::none(), on)
            }
            (start..self.ui.items.len())
                .find(|i| matches!(self.ui.items[*i].kind, crate::Kind::Switch(_)))
                .unwrap()
        });
        Control { ui: self.ui, index }
    }
    pub fn rating(&mut self, maximum: u8, prefix: &str, current: u8) {
        self.slot(550, 45, |ui, r| ui.rating(r, maximum, prefix, current));
    }
    pub fn rating_with_style(
        &mut self,
        maximum: u8,
        prefix: &str,
        current: u8,
        style: crate::forms::RatingStyle,
    ) {
        self.slot(550, 45, |ui, r| {
            ui.rating_with_style(r, maximum, prefix, current, style)
        });
    }
    pub fn slider(&mut self, label: &str, key: &str, range: crate::forms::SliderRange) {
        self.slot(540, 52, |ui, r| ui.range_slider(r, label, key, range));
    }
    pub fn number_input(&mut self, field: &str) {
        self.slot(360, 45, |ui, r| ui.number_input(r, field));
    }
    pub fn stepper(&mut self, value: i64, prefix: &str) {
        self.slot(360, 45, |ui, r| ui.stepper(r, value, prefix));
    }
    /// Read the current choice and popup state from a single binding.
    pub fn dropdown(&mut self, state: &State, key: &str, initial: &str, items: &[(&str, &str)]) {
        let value = state.get(key);
        self.select(
            if value.is_empty() { initial } else { value },
            state.on(&format!("{key}.open")),
            key,
            items,
        );
    }

    /// Reserve the row below the trigger for clearing a selection when the popup is closed.
    pub fn clearable_dropdown(
        &mut self,
        state: &State,
        key: &str,
        placeholder: &str,
        items: &[(&str, &str)],
        clear_label: &str,
    ) {
        self.dropdown(state, key, placeholder, items);
        if !state.get(key).is_empty() && !state.on(&format!("{key}.open")) {
            let target = key.to_owned();
            self.button(clear_label)
                .on_click(move |s| s.set(&target, ""));
        }
    }

    pub fn searchable_dropdown(&mut self, state: &State, key: &str, items: &[(&str, &str)]) {
        self.combobox(
            key,
            key,
            items,
            state.get(key),
            state.on(&format!("{key}.open")),
        );
    }

    pub fn select(&mut self, current: &str, open: bool, prefix: &str, items: &[(&str, &str)]) {
        self.slot(300, 38, |ui, r| ui.select(r, current, open, prefix, items));
    }
    pub fn combobox(
        &mut self,
        field: &str,
        prefix: &str,
        items: &[(&str, &str)],
        query: &str,
        open: bool,
    ) {
        self.slot(340, 38, |ui, r| {
            ui.combobox(r, field, prefix, items, query, open)
        });
    }
    pub fn calendar(&mut self, label: &str, key: &str, selected: crate::forms::Date) {
        self.slot(276, 218, |ui, r| ui.calendar(r, label, key, selected));
    }
    pub fn time_picker(&mut self, field: &str) {
        self.slot(400, 45, |ui, r| ui.time_picker(r, field));
    }
    pub fn color_picker(&mut self, colors: &[(&str, &str)], prefix: &str, current: &str) {
        self.slot(560, 45, |ui, r| ui.color_picker(r, colors, prefix, current));
    }
    pub fn text_area(&mut self, label: &str, key: &str) {
        self.slot(580, 150, |ui, r| ui.text_area(r, label, key));
    }
    pub fn button<'b>(&'b mut self, label: &'b str) -> ButtonBuilder<'b, 'a> {
        ButtonBuilder {
            layout: self,
            label,
            width: 140,
            height: 40,
            style: Button::Normal,
            variant: Variant::Default,
            action: Action::none(),
            cursor: None,
            opacity: 1.,
            enabled: true,
            tooltip: String::new(),
            look: None,
        }
    }
}
/// Builds the button once the width and appearance are known.
pub struct ButtonBuilder<'b, 'a> {
    layout: &'b mut Layout<'a>,
    label: &'b str,
    width: i32,
    height: i32,
    style: Button,
    variant: Variant,
    action: Action,
    cursor: Option<crate::Cursor>,
    opacity: f64,
    enabled: bool,
    tooltip: String,
    pub(crate) look: Option<crate::Look>,
}
impl ButtonBuilder<'_, '_> {
    /// The tooltip of the button, as [`Ui::tooltip`].
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = text.into();
        self
    }
    /// Disable the button, as [`Ui::enabled`].
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    /// The opacity of the button, as [`Ui::opacity`].
    pub fn opacity(mut self, opacity: f64) -> Self {
        self.opacity = opacity;
        self
    }
    /// Show this shape over the button. See [`Ui::cursor`].
    pub fn cursor(mut self, cursor: crate::Cursor) -> Self {
        self.cursor = Some(cursor);
        self
    }
    /// Layout and hit area height in logical pixels.
    pub fn h(mut self, height: i32) -> Self {
        self.height = height.max(1);
        self
    }
    pub fn w(mut self, width: i32) -> Self {
        self.width = width;
        self
    }
    pub fn variant(mut self, v: Variant) -> Self {
        self.variant = v;
        self.style = match v {
            Variant::Filled => Button::Primary,
            Variant::Default => Button::Normal,
            _ => Button::Plain,
        };
        self
    }
    pub fn primary(self) -> Self {
        self.variant(Variant::Filled)
    }
    pub fn outline(self) -> Self {
        self.variant(Variant::Outline)
    }
    pub fn soft(self) -> Self {
        self.variant(Variant::Soft)
    }
    pub fn plain(mut self) -> Self {
        self.variant = Variant::Default;
        self.style = Button::Plain;
        self
    }
    pub fn danger(mut self) -> Self {
        self.variant = Variant::Default;
        self.style = Button::Danger;
        self
    }
    pub fn action(mut self, action: Action) {
        self.action = action;
    }
    pub fn on_click(self, f: impl Fn(&mut State) + 'static) {
        self.action(Action::new(f))
    }
}
impl Drop for ButtonBuilder<'_, '_> {
    fn drop(&mut self) {
        if let Some(r) = self.layout.take(self.width, self.height) {
            let ui = &mut self.layout.ui;
            let (variant, label, style) = (self.variant, self.label, self.style);
            let action = std::mem::take(&mut self.action);
            ui.opacity(self.opacity, |ui| {
                if matches!(variant, Variant::Outline | Variant::Soft) {
                    ui.variant(variant, |ui| ui.decoration(r, 8));
                }
                let tooltip = std::mem::take(&mut self.tooltip);
                ui.tooltip(tooltip, |ui| {
                    ui.enabled(self.enabled, |ui| ui.button(r, label, action, style))
                });
                if let Some(look) = self.look {
                    ui.dress(ui.items.len() - 1, look);
                }
            });
            if let Some(cursor) = self.cursor {
                // The button itself does not cover its own region.
                let above = ui.items.len();
                ui.cursors.push(crate::CursorRegion {
                    rect: r,
                    cursor,
                    above,
                });
            }
        }
    }
}
pub struct Control<'a> {
    pub(crate) ui: &'a mut Ui,
    pub(crate) index: Option<usize>,
}
impl<'a> Control<'a> {
    pub(crate) fn last(ui: &'a mut Ui) -> Self {
        let index = ui.items.len().checked_sub(1);
        Self { ui, index }
    }
    /// Show this shape over the control. See [`Ui::cursor`].
    pub fn cursor(self, cursor: crate::Cursor) -> Self {
        if let Some(i) = self.index {
            let rect = self.ui.items[i].rect;
            self.ui.cursors.push(crate::CursorRegion {
                rect,
                cursor,
                above: i + 1,
            });
        }
        self
    }
    pub fn action(self, action: Action) {
        if let Some(i) = self.index {
            let ordinal = self.ui.items[..i]
                .iter()
                .filter(|it| !it.action.is_empty())
                .count();
            let it = &mut self.ui.items[i];
            if it.action.is_empty() {
                it.action = if action.key().is_empty() {
                    format!("control-{}", ordinal)
                } else {
                    action.key().into()
                };
            }
            it.handler = action.id(&it.action);
        }
    }
    pub fn on_click(self, f: impl Fn(&mut State) + 'static) {
        self.action(Action::new(f))
    }
    pub fn on_submit(self, f: impl Fn(&mut State) + 'static) {
        self.on_click(f)
    }
    /// Show a check box as partly on. See [`Ui::mixed`]. Set it before the
    /// handler: a click on a partly checked box asks for `true`.
    pub fn mixed(self, mixed: bool) -> Self {
        if let Some(i) = self.index {
            self.ui.set_mixed(i, mixed);
        }
        self
    }
    pub fn on_change(self, f: impl Fn(&mut State, bool) + 'static) {
        if let Some(i) = self.index {
            let checked = !self.ui.is_mixed(i)
                && matches!(
                    self.ui.items[i].kind,
                    crate::Kind::Check(true) | crate::Kind::Switch(true)
                );
            self.on_click(move |s| f(s, !checked));
        }
    }
    pub fn secret(self) -> Self {
        if let Some(i) = self.index {
            self.ui.items[i].kind = crate::Kind::Field(true);
        }
        self
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn segments_stay_radio_buttons_and_the_chosen_one_takes_its_look() {
        use crate::{Fill, Kind, Look, SegmentLook};
        let radio = |group: &str, on| Kind::Radio {
            group: group.into(),
            on,
        };
        let mut ui = Ui::default();
        let shape = SegmentLook {
            option: Look::new().radius(4),
            chosen: Look::new().radius(6),
        };
        ui.segments(shape, |ui| {
            ui.add(
                [0, 0, 80, 30],
                "Light",
                Action::none().id("light"),
                radio("theme", true),
            );
            ui.add(
                [80, 0, 80, 30],
                "Dark",
                Action::none().id("dark"),
                radio("theme", false),
            );
            ui.check([0, 40, 80, 30], "Other", Action::none(), false);
        });
        ui.add(
            [0, 80, 80, 30],
            "Plain",
            Action::none().id("plain"),
            radio("other", false),
        );
        assert!(ui.is_segment(0) && ui.is_segment(1));
        assert!(!ui.is_segment(2) && !ui.is_segment(3));
        assert!(matches!(
            ui.items[0].kind,
            crate::Kind::Radio { on: true, .. }
        ));
        let [on, off] = [0, 1].map(|i| ui.painted(i).expect("a painted segment"));
        assert_eq!((on.radius, off.radius), (6, 4));
        assert_eq!(
            on.at(crate::Held::default()).fill,
            Some(ui.theme.fill(Fill::Selected))
        );
        assert!(off.hovers());
        assert!(ui.painted(3).is_none());
        // The arrow keys step inside the group.
        assert_eq!(ui.adjacent_radio(0, true), Some(1));
    }
    #[test]
    fn a_mixed_box_keeps_its_value_and_asks_to_be_checked() {
        let mut ui = Ui::default();
        ui.column([0, 0, 300, 200]).children(|col| {
            col.checkbox("All", true)
                .mixed(true)
                .on_change(|state, on| state.set("all", if on { "1" } else { "0" }));
            col.checkbox("None", false).mixed(false);
        });
        ui.mixed(true, |ui| {
            ui.check([0, 90, 100, 30], "Some", Action::none(), false);
            ui.switch([0, 130, 100, 30], "Sync", Action::none(), false);
        });
        assert_eq!(ui.items[0].kind, crate::Kind::Check(true));
        assert!(ui.is_mixed(0) && !ui.is_mixed(1));
        assert!(ui.is_mixed(2) && !ui.is_mixed(3), "only check boxes");
        let mut state = State::default();
        ui.items[0].event().run(&mut state);
        assert_eq!(state.get("all"), "1");
    }
    #[test]
    fn column_obeys_padding_gap_and_bounds() {
        let mut ui = Ui::default();
        ui.column([10, 20, 300, 100])
            .padding(10)
            .gap(5)
            .children(|c| {
                c.heading("Title");
                c.field("Name", "name");
                c.button("Save").primary();
            });
        assert_eq!(ui.items.len(), 2);
        assert_eq!(ui.items[0].rect, [20, 30, 280, 30]);
        assert_eq!(ui.items[1].rect, [20, 65, 280, 40]);
    }
    #[test]
    fn row_wraps_and_clips_to_bounds() {
        let mut ui = Ui::default();
        ui.row([0, 0, 300, 110]).padding(10).gap(10).children(|r| {
            r.button("A");
            r.button("B");
            r.button("C");
        });
        assert_eq!(ui.items.len(), 2);
        assert_eq!(ui.items[0].rect, [10, 10, 140, 40]);
        assert_eq!(ui.items[1].rect, [10, 60, 140, 40]);
    }
    #[test]
    fn independent_horizontal_and_vertical_padding_control_height() {
        let mut ui = Ui::default();
        ui.column([0, 0, 300, 100]).px(60).py(5).children(|c| {
            c.field("Name", "name");
            c.button("Save");
        });
        assert_eq!(ui.items.len(), 2);
        assert_eq!(ui.items[1].rect, [60, 45, 180, 40]);
    }
}

/// A local coordinate system for overlapping parts of a composite control.
#[derive(Clone, Copy)]
pub struct LayerBounds([i32; 4]);
impl LayerBounds {
    pub fn rect(self) -> [i32; 4] {
        self.0
    }
    pub fn at(self, x: i32, y: i32, width: i32, height: i32) -> [i32; 4] {
        [
            self.0[0].saturating_add(x),
            self.0[1].saturating_add(y),
            width,
            height,
        ]
    }
}
impl Layout<'_> {
    /// Lay out a stack of overlapping parts relative to the padded content box.
    pub fn layers(self, render: impl FnOnce(&mut Ui, LayerBounds)) {
        self.children(|layout| {
            let [x, y, w, h] = layout.rect;
            let w = w.saturating_sub(layout.padding.saturating_mul(2));
            let h = h.saturating_sub(layout.padding_y.saturating_mul(2));
            if w > 0 && h > 0 {
                render(
                    layout.ui,
                    LayerBounds([
                        x.saturating_add(layout.padding),
                        y.saturating_add(layout.padding_y),
                        w,
                        h,
                    ]),
                );
            }
        });
    }
}
