//! Flow layout for composing ordinary controls within a rectangle.
use crate::{Button, Style, Ui};

pub struct Layout<'a> {
    ui: &'a mut Ui,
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
        let index = self.take(220, 40).map(|r| {
            let i = self.ui.items.len();
            self.ui.field(r, placeholder, key, false);
            i
        });
        Control { ui: self.ui, index }
    }
    pub fn checkbox(&mut self, label: &str, action: &str, checked: bool) {
        if let Some(r) = self.take(220, 40) {
            self.ui.check(r, label, action, checked);
        }
    }
    pub fn progress(&mut self, fraction: f64) {
        if let Some(r) = self.take(220, 24) {
            self.ui.progress(r, fraction);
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
    pub fn switch_label_first(&mut self, label: &str, action: &str, on: bool) {
        self.slot(300, 42, |ui, r| ui.switch_label_first(r, label, action, on));
    }
    pub fn switch(&mut self, label: &str, action: &str, on: bool) {
        self.slot(300, 42, |ui, r| ui.switch(r, label, action, on));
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
    pub fn number_input(&mut self, field: &str, prefix: &str) {
        self.slot(360, 45, |ui, r| ui.number_input(r, field, prefix));
    }
    pub fn stepper(&mut self, value: i64, prefix: &str) {
        self.slot(360, 45, |ui, r| ui.stepper(r, value, prefix));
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
    pub fn time_picker(&mut self, field: &str, prefix: &str) {
        self.slot(400, 45, |ui, r| ui.time_picker(r, field, prefix));
    }
    pub fn color_picker(&mut self, colors: &[(&str, &str)], prefix: &str, current: &str) {
        self.slot(560, 45, |ui, r| ui.color_picker(r, colors, prefix, current));
    }
    pub fn text_area(&mut self, label: &str, key: &str) {
        self.slot(580, 150, |ui, r| ui.text_area(r, label, key));
    }
    pub fn button(&mut self, label: &str, action: &str) -> Control<'_> {
        self.button_width(label, action, 140)
    }
    /// Add a button with a preferred width in a horizontal layout.
    pub fn button_width(&mut self, label: &str, action: &str, width: i32) -> Control<'_> {
        let index = self.take(width, 40).map(|r| {
            let i = self.ui.items.len();
            self.ui.button(r, label, action, Button::Normal);
            i
        });
        Control { ui: self.ui, index }
    }
}
pub struct Control<'a> {
    ui: &'a mut Ui,
    index: Option<usize>,
}
impl Control<'_> {
    /// Style a button while retaining its native action target.
    pub fn variant(self, style: crate::Variant) {
        let Some(i) = self.index else { return };
        if !matches!(self.ui.items[i].kind, crate::Kind::Btn(_)) {
            return;
        }
        match style {
            crate::Variant::Default => (),
            crate::Variant::Filled => self.primary(),
            _ => {
                let mut item = self.ui.items.remove(i);
                item.kind = crate::Kind::Btn(Button::Plain);
                self.ui.variant(style, |ui| ui.decoration(item.rect, 8));
                self.ui.items.push(item);
            }
        }
    }
    pub fn outline(self) {
        self.variant(crate::Variant::Outline)
    }
    pub fn soft(self) {
        self.variant(crate::Variant::Soft)
    }
    pub fn plain(self) {
        if let Some(i) = self.index
            && matches!(self.ui.items[i].kind, crate::Kind::Btn(_))
        {
            self.ui.items[i].kind = crate::Kind::Btn(Button::Plain);
        }
    }

    pub fn primary(self) {
        if let Some(i) = self.index {
            self.ui.items[i].kind = crate::Kind::Btn(Button::Primary);
        }
    }
    pub fn danger(self) {
        if let Some(i) = self.index {
            self.ui.items[i].kind = crate::Kind::Btn(Button::Danger);
        }
    }
    pub fn secret(self) {
        if let Some(i) = self.index {
            self.ui.items[i].kind = crate::Kind::Field(true);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn column_obeys_padding_gap_and_bounds() {
        let mut ui = Ui::default();
        ui.column([10, 20, 300, 100])
            .padding(10)
            .gap(5)
            .children(|c| {
                c.heading("Title");
                c.field("Name", "name");
                c.button("Save", "save").primary();
            });
        assert_eq!(ui.items.len(), 2);
        assert_eq!(ui.items[0].rect, [20, 30, 280, 30]);
        assert_eq!(ui.items[1].rect, [20, 65, 280, 40]);
    }
    #[test]
    fn row_wraps_and_clips_to_bounds() {
        let mut ui = Ui::default();
        ui.row([0, 0, 300, 110]).padding(10).gap(10).children(|r| {
            r.button("A", "a");
            r.button("B", "b");
            r.button("C", "c");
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
            c.button("Save", "save");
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
