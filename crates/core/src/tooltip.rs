//! Hover help, stored beside the items.
use crate::{Kind, Ui, layout::Control};

/// How far a decoration may reach outside the control it belongs to.
const SLACK: i32 = 2;

impl Ui {
    /// Show `text` as the system's tooltip over everything that `content` adds.
    /// An inner call wins over an outer one, and empty text does nothing. The
    /// text also describes a control to assistive technology, unless it repeats
    /// the control's accessible name.
    pub fn tooltip(&mut self, text: impl Into<String>, content: impl FnOnce(&mut Ui)) {
        let start = self.items.len();
        content(self);
        let text = text.into();
        for index in start..self.items.len() {
            self.hint(index, &text);
        }
    }

    /// The tooltip set on an item.
    pub fn item_tooltip(&self, index: usize) -> Option<&str> {
        self.tooltips.get(&index).map(String::as_str)
    }

    /// The tooltip of a control: its own, or that of the topmost label, icon or
    /// box drawn inside it, which the control covers for the pointer. What is
    /// drawn inside another control on top belongs to that control.
    #[doc(hidden)]
    pub fn control_tooltip(&self, index: usize) -> Option<&str> {
        self.item_tooltip(index).or_else(|| {
            self.tooltips.iter().rev().find_map(|(&at, text)| {
                (at > index
                    && self.items[at].action.is_empty()
                    && self.scroll_of(at) == self.scroll_of(index)
                    && within(self.items[at].rect, self.items[index].rect)
                    && !(index + 1..at).any(|above| {
                        !self.items[above].action.is_empty()
                            && self.scroll_of(above) == self.scroll_of(index)
                            && within(self.items[at].rect, self.items[above].rect)
                    }))
                .then_some(text.as_str())
            })
        })
    }

    /// Whether something that was drawn later hides the middle of an item, such
    /// as a dialog or a list. A tooltip that is still open for it has to close.
    #[doc(hidden)]
    pub fn is_covered(&self, index: usize) -> bool {
        let Some([x, y, w, h]) = self.visible_rect(index) else {
            return true;
        };
        let rect = self.items[index].rect;
        (index + 1..self.items.len()).any(|above| {
            !matches!(self.items[above].kind, Kind::Text(_) | Kind::Icon(..))
                && self.item_contains(above, x + w / 2, y + h / 2)
                && !within(self.items[above].rect, rect)
        })
    }

    /// The tooltip to show at a window point. A control without a tooltip
    /// hides what lies under it, as does anything that is not drawn inside the
    /// item with the tooltip.
    #[doc(hidden)]
    pub fn tooltip_at(&self, x: i32, y: i32) -> Option<&str> {
        if self.tooltips.is_empty() {
            return None;
        }
        let mut above = Vec::new();
        for index in (0..self.items.len()).rev() {
            if !self.item_contains(index, x, y) {
                continue;
            }
            if let Some(text) = self.item_tooltip(index) {
                let rect = self.items[index].rect;
                return above
                    .iter()
                    .all(|&at: &usize| within(self.items[at].rect, rect))
                    .then_some(text);
            }
            let item = &self.items[index];
            if !item.action.is_empty() || matches!(item.kind, Kind::NativeSurface(_)) {
                return None;
            }
            above.push(index);
        }
        None
    }

    fn hint(&mut self, index: usize, text: &str) {
        if !text.is_empty() {
            self.tooltips
                .entry(index)
                .or_insert_with(|| text.to_owned());
        }
    }
}

fn within([x, y, w, h]: [i32; 4], [a, b, c, d]: [i32; 4]) -> bool {
    x >= a - SLACK && y >= b - SLACK && x + w <= a + c + SLACK && y + h <= b + d + SLACK
}

impl Control<'_> {
    /// The tooltip of this control, as [`Ui::tooltip`].
    pub fn tooltip(self, text: impl AsRef<str>) -> Self {
        if let Some(index) = self.index {
            self.ui.hint(index, text.as_ref());
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::{Action, Button, Fill, Style, Ui};

    #[test]
    fn the_inner_tooltip_wins_and_flow_controls_take_one() {
        let mut ui = Ui::default();
        let r = [0, 0, 100, 30];
        ui.tooltip("outer", |ui| {
            ui.tooltip("inner", |ui| ui.text(r, "a", Style::Body));
            ui.text(r, "b", Style::Body);
        });
        ui.tooltip("", |ui| ui.text(r, "c", Style::Body));
        ui.flow().w(200).h(100).children(|col| {
            col.button("Save").tooltip("Saves");
        });
        let tips: Vec<_> = (0..ui.items.len()).map(|i| ui.item_tooltip(i)).collect();
        assert_eq!(tips[..3], [Some("inner"), Some("outer"), None]);
        assert_eq!(tips.last(), Some(&Some("Saves")));
    }

    #[test]
    fn a_row_keeps_its_tooltip_under_its_labels_but_not_under_other_controls() {
        let mut ui = Ui::default();
        let row = [0, 0, 200, 40];
        ui.tooltip("Open the file", |ui| {
            ui.button(row, "", Action::none().id("open"), Button::Row)
        });
        ui.text([10, 10, 100, 20], "report", Style::Body);
        ui.button([160, 8, 30, 24], "x", Action::none().id("x"), Button::Plain);
        assert_eq!(ui.tooltip_at(20, 20), Some("Open the file"));
        assert_eq!(ui.tooltip_at(5, 5), Some("Open the file"));
        assert_eq!(ui.tooltip_at(170, 20), None);
        assert_eq!(ui.tooltip_at(300, 20), None);
        // A card over the row hides its tooltip.
        ui.panel([0, 0, 400, 300], Fill::Card, 8);
        assert_eq!(ui.tooltip_at(20, 20), None);
    }

    #[test]
    fn a_control_takes_the_tooltip_of_a_label_inside_it() {
        let mut ui = Ui::default();
        ui.button([0, 0, 200, 40], "", Action::none().id("a"), Button::Row);
        ui.tooltip("Full path", |ui| {
            ui.text([10, 10, 100, 20], "name", Style::Body)
        });
        assert_eq!(ui.item_tooltip(0), None);
        assert_eq!(ui.control_tooltip(0), Some("Full path"));
    }

    #[test]
    fn a_control_does_not_take_the_tooltip_of_a_control_on_top() {
        let mut ui = Ui::default();
        ui.button([0, 0, 200, 40], "", Action::none().id("tab"), Button::Row);
        ui.text([10, 10, 100, 20], "Report", Style::Body);
        ui.tooltip("Close", |ui| {
            let close = Action::none().id("close");
            ui.button([170, 10, 20, 20], "", close, Button::Plain);
            ui.icon([172, 12, 16, 16], crate::Icon::Close, Style::Secondary);
        });
        assert_eq!(ui.control_tooltip(0), None);
        assert_eq!(ui.control_tooltip(2), Some("Close"));
        assert_eq!(ui.tooltip_at(30, 20), None);
        assert_eq!(ui.tooltip_at(180, 20), Some("Close"));
    }

    #[test]
    fn tooltips_follow_scrolled_content() {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 100, 50],
            "list",
            crate::ScrollAxes::Vertical,
            [100, 200],
            |ui, _| {
                ui.tooltip("far", |ui| ui.text([0, 120, 100, 30], "row", Style::Body));
            },
        );
        assert_eq!(ui.tooltip_at(10, 20), None);
        ui.scrolls[0].offset = [0., 110.];
        assert_eq!(ui.tooltip_at(10, 20), Some("far"));
    }
}

#[cfg(test)]
mod covered_tests {
    use crate::{Action, Button, Fill, Kind, Ui};

    #[test]
    fn a_box_drawn_later_covers_and_one_inside_does_not() {
        let mut ui = Ui::default();
        ui.button(
            [10, 10, 100, 30],
            "Edit",
            Action::none().id("e"),
            Button::Plain,
        );
        ui.add(
            [12, 12, 20, 20],
            "",
            Action::none(),
            Kind::Box(Fill::Card, 4),
        );
        assert!(!ui.is_covered(0));
        ui.add(
            [0, 0, 400, 300],
            "",
            Action::none(),
            Kind::Box(Fill::Card, 0),
        );
        assert!(ui.is_covered(0));
        assert!(!ui.is_covered(2));
    }
}
