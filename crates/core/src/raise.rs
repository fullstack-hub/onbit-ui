//! Draw an open picker list over content that was added after it.
use crate::{Kind, Style, Ui};
use std::{collections::BTreeMap, ops::Range};

impl Ui {
    /// Move each open picker list that later items or scroll areas overlap to
    /// the end of the items, or of its own scroll area, which draws it on top.
    /// A view whose lists are not overlapped is left as it is. Backends call
    /// this after `Application::render`.
    #[doc(hidden)]
    pub fn raise_popups(&mut self) {
        for n in 0..self.popups.len() {
            let popup = self.popups[n].clone();
            let owner = self.scroll_of(popup.start);
            let end = owner.map_or(self.items.len(), |area| self.scrolls[area].items.end);
            if popup.start >= popup.end || !self.overlapped(n, owner, end) {
                continue;
            }
            self.move_to(popup, end);
        }
    }

    /// The view to mount in a window of this size that shows `old`: with its
    /// open lists in place, above what they cover.
    #[doc(hidden)]
    pub fn settled(
        mut self,
        old: &Ui,
        window: (i32, i32),
        measure: &dyn Fn(&str, Style) -> i32,
    ) -> Self {
        self.place_lists_measured(old, window, measure);
        self.raised()
    }

    /// As [`Ui::raise_popups`], by value.
    #[doc(hidden)]
    pub fn raised(mut self) -> Self {
        self.raise_popups();
        self
    }

    fn overlapped(&self, n: usize, owner: Option<usize>, end: usize) -> bool {
        let popup = &self.popups[n];
        // The first item of a list is its outer box.
        let [x, y, w, h] = self.items[popup.start].rect;
        let meets = |[a, b, c, d]: [i32; 4]| a < x + w && b < y + h && a + c > x && b + d > y;
        let later_list = |i| self.popups[n + 1..].iter().any(|other| other.contains(&i));
        let items = (popup.end..end)
            .any(|i| !later_list(i) && self.scroll_of(i) == owner && meets(self.items[i].rect));
        items
            || owner.is_none()
                && self
                    .scrolls
                    .iter()
                    .any(|area| area.items.start >= popup.end && meets(area.rect))
    }

    /// Move the items of `range` so that they end at `end`, and follow them in
    /// everything that names items by index.
    fn move_to(&mut self, range: Range<usize>, end: usize) {
        let (start, stop, len) = (range.start, range.end, range.len());
        if stop >= end {
            return;
        }
        let to = |i: usize| {
            if range.contains(&i) {
                i + end - stop
            } else if (stop..end).contains(&i) {
                i - len
            } else {
                i
            }
        };
        // A region declared after the list now lies below it.
        let below = |above: usize| {
            if above >= stop && above <= end {
                above - len
            } else {
                above
            }
        };
        self.items[start..end].rotate_left(len);
        remap(&mut self.tooltips, to);
        remap(&mut self.opacities, to);
        remap(&mut self.descriptions, to);
        remap(&mut self.looks, to);
        remap(&mut self.shadows, to);
        remap(&mut self.selections, to);
        remap(&mut self.placeholders, to);
        self.disabled = std::mem::take(&mut self.disabled)
            .into_iter()
            .map(to)
            .collect();
        self.blockers = std::mem::take(&mut self.blockers)
            .into_iter()
            .map(to)
            .collect();
        self.mixed = std::mem::take(&mut self.mixed)
            .into_iter()
            .map(to)
            .collect();
        self.segments = std::mem::take(&mut self.segments)
            .into_iter()
            .map(to)
            .collect();
        self.read_only = std::mem::take(&mut self.read_only)
            .into_iter()
            .map(to)
            .collect();
        for (index, _) in &mut self.original_kinds {
            *index = to(*index);
        }
        for slide in &mut self.slides {
            slide.item = to(slide.item);
        }
        for region in &mut self.cursors {
            region.above = below(region.above);
        }
        for region in &mut self.drag_regions {
            region.above = below(region.above);
        }
        for area in &mut self.scrolls {
            if area.items.start >= stop && area.items.end <= end {
                area.items = area.items.start - len..area.items.end - len;
            }
        }
        for popup in &mut self.popups {
            if popup.start < popup.end {
                let first = to(popup.start);
                *popup = first..first + popup.len();
            }
        }
    }

    pub(crate) fn record_popup(&mut self, start: usize) {
        debug_assert!(matches!(
            self.items.get(start).map(|item| &item.kind),
            Some(Kind::Box(..))
        ));
        self.popups.push(start..self.items.len());
    }
}

fn remap<T>(map: &mut BTreeMap<usize, T>, to: impl Fn(usize) -> usize) {
    *map = std::mem::take(map)
        .into_iter()
        .map(|(index, value)| (to(index), value))
        .collect();
}

#[cfg(test)]
mod tests {
    use crate::{Action, Button, Cursor, Fill, ScrollAxes, Style, Ui};

    const DAYS: &[(&str, &str)] = &[("d", "Daily"), ("w", "Weekly")];

    fn text(ui: &Ui, index: usize) -> &str {
        &ui.items[index].text
    }

    #[test]
    fn a_list_that_nothing_overlaps_stays_where_it_is() {
        let mut ui = Ui::default();
        ui.select([0, 0, 180, 32], "Daily", true, "p", DAYS);
        ui.text([300, 40, 80, 20], "Aside", Style::Body);
        let before = ui.items.clone();
        ui.raise_popups();
        assert_eq!(ui.items, before);
    }

    #[test]
    fn an_overlapped_list_moves_above_later_items_and_areas() {
        let mut ui = Ui::default();
        ui.select([0, 0, 180, 32], "Daily", true, "p", DAYS);
        let list = ui.popups[0].clone();
        ui.tooltip("below", |ui| {
            ui.button(
                [0, 50, 180, 32],
                "Next",
                Action::none().id("n"),
                Button::Normal,
            )
        });
        ui.cursor([0, 50, 180, 32], Cursor::Pointer);
        ui.enabled(false, |ui| {
            ui.scroll_area(
                [0, 90, 180, 100],
                "a",
                ScrollAxes::Vertical,
                [180, 200],
                |ui, _| ui.text([0, 90, 180, 20], "Row", Style::Body),
            );
        });
        let count = ui.items.len();
        ui.raise_popups();
        assert_eq!(ui.items.len(), count);
        let start = count - list.len();
        assert_eq!(ui.popups[0], start..count);
        assert_eq!(text(&ui, list.start), "Next");
        assert_eq!(ui.item_tooltip(list.start), Some("below"));
        assert_eq!(ui.scrolls[0].items, list.start + 1..list.start + 2);
        assert_eq!(text(&ui, list.start + 1), "Row");
        assert!(!ui.is_enabled(list.start + 1) && ui.is_enabled(start));
        assert!(ui.items[start + 1..].iter().any(|i| i.action == "p:pick:d"));
        // The list covers the pointer region and the wheel of the area.
        assert_eq!(ui.cursor_at(20, 60), None);
        assert_eq!(ui.scroll_at(20, 95), None);
        let again = ui.items.clone();
        ui.raise_popups();
        assert_eq!(ui.items, again);
    }

    #[test]
    fn a_list_inside_an_area_moves_to_the_end_of_that_area() {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 200, 100],
            "a",
            ScrollAxes::Vertical,
            [200, 300],
            |ui, _| {
                ui.select([0, 0, 180, 32], "Daily", true, "p", DAYS);
                ui.panel([0, 40, 180, 60], Fill::Card, 8);
            },
        );
        ui.text([0, 40, 100, 20], "Footer", Style::Body);
        ui.raise_popups();
        assert_eq!(ui.popups[0].end, ui.scrolls[0].items.end);
        assert_eq!(text(&ui, ui.items.len() - 1), "Footer");
    }
}
