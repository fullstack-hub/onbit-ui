//! Per-item opacity, stored beside the items.

use crate::{Ui, layout::Control};

impl Ui {
    /// Draw everything that `content` adds with this opacity, from 0 to 1.
    /// Each item is blended on its own, not the content as one group. Nested
    /// calls multiply. Opacity does not change what receives input.
    /// Platform limits are listed in COMPONENTS.md.
    pub fn opacity(&mut self, opacity: f64, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        for index in start..self.items.len() {
            self.fade(index, opacity);
        }
    }

    /// The opacity of an item, 1 unless set.
    pub fn item_opacity(&self, index: usize) -> f64 {
        self.opacities.get(&index).copied().unwrap_or(1.)
    }

    fn fade(&mut self, index: usize, opacity: f64) {
        // Not a number counts as opaque.
        let value = self.item_opacity(index) * if opacity < 1. { opacity.max(0.) } else { 1. };
        if value < 1. {
            self.opacities.insert(index, value);
        }
    }
}

impl Control<'_> {
    /// The opacity of this control, as [`Ui::opacity`].
    pub fn opacity(self, opacity: f64) -> Self {
        if let Some(index) = self.index {
            self.ui.fade(index, opacity);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::{Action, Button, Style, Ui};

    #[test]
    fn opacity_covers_its_content_and_multiplies() {
        let mut ui = Ui::default();
        let r = [0, 0, 100, 30];
        ui.text(r, "before", Style::Body);
        ui.opacity(0.5, |ui| {
            ui.text(r, "a", Style::Body);
            ui.opacity(0.5, |ui| ui.button(r, "b", Action::none(), Button::Normal));
            ui.opacity(7., |ui| ui.text(r, "c", Style::Body));
        });
        ui.opacity(-1., |ui| ui.text(r, "gone", Style::Body));
        ui.opacity(f64::NAN, |ui| ui.text(r, "kept", Style::Body));
        let values: Vec<_> = (0..ui.items.len()).map(|i| ui.item_opacity(i)).collect();
        assert_eq!(values, [1., 0.5, 0.25, 0.5, 0., 1.]);
    }

    #[test]
    fn opacity_works_on_flow_controls_and_in_scroll_areas() {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 200, 100],
            "list",
            crate::ScrollAxes::Vertical,
            [200, 300],
            |ui, [x, y, w, _]| {
                ui.opacity(0.4, |ui| ui.text([x, y + 200, w, 30], "row", Style::Body));
            },
        );
        ui.flow().w(200).h(100).children(|col| {
            col.button("Save").opacity(0.3);
        });
        assert_eq!(ui.item_opacity(0), 0.4);
        assert_eq!(ui.item_opacity(ui.items.len() - 1), 0.3);
    }
}
