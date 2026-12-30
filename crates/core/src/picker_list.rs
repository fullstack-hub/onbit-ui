//! Open picker lists with a look. They are placed after the render, over
//! everything else in the window, because only then the window's size and the
//! scroll positions are known.
use crate::{Action, Fill, Gesture, Look, ScrollAxes, Shade, Shadow, Style, Ui, theme};

type Rect = [i32; 4];

/// Room between a list and the edge of the window.
const EDGE: i32 = 8;
/// Room between the trigger and its list.
const GAP: i32 = 6;
/// Above and below the rows inside the box.
const INSET: i32 = 5;
const HEADING: i32 = 22;
/// Before and after the label of a trigger, the chevron included.
const TRIGGER_PADDING: [i32; 2] = [10, 30];
/// Between the box of a list and the buttons of its rows, on both sides.
const ROWS: i32 = 12;

/// How a picker and its open list look. Set with [`Ui::picker_look`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PickerLook {
    /// The button that opens the list, and the field of a combo box.
    pub trigger: Look,
    /// The box around the choices: its fill, border and corners.
    pub list: Look,
    pub option: Look,
    /// The current choice.
    pub chosen: Look,
    pub shadow: Option<Shadow>,
    /// A longer list scrolls. It never leaves the window in any case.
    pub max_height: Option<i32>,
}

impl PickerLook {
    /// The width that the trigger of [`Ui::select`] needs beside its label:
    /// the padding of [`PickerLook::trigger`] and the room of the chevron. A
    /// trigger as wide as the measured label plus this shows the whole label.
    pub fn trigger_extra_width(&self) -> i32 {
        let [before, after] = self.trigger.padding.unwrap_or(TRIGGER_PADDING);
        // One unit for the rounding of the two edges to pixels.
        before + after + 1
    }
}

/// An open list that waits for its place.
#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct PendingList {
    prefix: String,
    /// The key of the scroll area with the trigger.
    owner: Option<String>,
    trigger: Rect,
    items: Vec<(String, String)>,
    filter: String,
    current: Option<String>,
    look: PickerLook,
}

impl PendingList {
    /// The list of a view that is shown inside another one, this far from its
    /// top left corner.
    pub fn moved(mut self, [x, y]: [i32; 2]) -> Self {
        self.trigger[0] += x;
        self.trigger[1] += y;
        self
    }
}

/// A list that has been placed.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedList {
    pub trigger: String,
    pub owner: Option<String>,
    /// The size of the window that the place was chosen for.
    pub window: (i32, i32),
}

impl Ui {
    /// Colors and corners for the pickers that `content` adds, and a list that
    /// stays in the window: it opens upwards when there is more room, and
    /// scrolls when it is too long. It lies over scroll areas instead of being
    /// clipped by them, and closes when the area of its trigger scrolls or the
    /// window changes its size.
    pub fn picker_look(&mut self, look: PickerLook, content: impl FnOnce(&mut Ui)) {
        let outer = self.picker.replace(look);
        content(self);
        self.picker = outer;
    }

    pub(crate) fn defer_list(
        &mut self,
        prefix: &str,
        trigger: Rect,
        items: &[(&str, &str)],
        filter: &str,
        current: &str,
        look: PickerLook,
    ) {
        self.lists.push(PendingList {
            prefix: prefix.to_owned(),
            owner: self.open_area().map(str::to_owned),
            trigger,
            items: items
                .iter()
                .map(|&(id, label)| (id.to_owned(), label.to_owned()))
                .collect(),
            filter: filter.to_owned(),
            current: Some(current.to_owned()),
            look,
        });
    }

    /// Add the open lists that have a look, for a window of this size that
    /// shows `old`. Backends call this after `Application::render`, and a test
    /// can call it to see the choices.
    pub fn place_lists(&mut self, old: &Ui, window: (i32, i32)) {
        self.place_lists_measured(old, window, &|_, _| 0);
    }

    /// As [`Ui::place_lists`], with lists that grow to their longest label.
    /// `measure` gives the width of a text in a style.
    #[doc(hidden)]
    pub fn place_lists_measured(
        &mut self,
        old: &Ui,
        window: (i32, i32),
        measure: &dyn Fn(&str, Style) -> i32,
    ) {
        for list in std::mem::take(&mut self.lists) {
            let mut trigger = list.trigger;
            if let Some(owner) = &list.owner {
                let position = |ui: &Ui| ui.scrolls.iter().position(|area| area.key == *owner);
                if let (Some(here), Some(there)) = (position(self), position(old)) {
                    let offset = self.scrolls[here].clamp(old.scrolls[there].offset);
                    trigger[0] -= offset[0].round() as i32;
                    trigger[1] -= offset[1].round() as i32;
                }
            }
            let start = self.items.len();
            self.show_list(&list, trigger, window, measure);
            // The theme was applied to the items of the render.
            for index in start..self.items.len() {
                theme::resolve(&mut self.items[index].kind, self.theme);
            }
            self.placed.push(PlacedList {
                trigger: format!("{}:toggle", list.prefix),
                owner: list.owner,
                window,
            });
        }
    }

    fn show_list(
        &mut self,
        list: &PendingList,
        trigger: Rect,
        (window_w, window): (i32, i32),
        measure: &dyn Fn(&str, Style) -> i32,
    ) {
        let items: Vec<_> = list
            .items
            .iter()
            .map(|(id, label)| (id.as_str(), label.as_str()))
            .collect();
        let rows = self.list_rows(&list.prefix, &items, &list.filter);
        let [x, y, w, h] = trigger;
        let pitch = (h - 2).max(24);
        let natural = rows.height(pitch);
        let wanted = natural.min(list.look.max_height.unwrap_or(natural));
        let below = window - EDGE - (y + h + GAP);
        let above = y - GAP - EDGE;
        let up = wanted > below && above > below;
        // One choice stays reachable in a very small window.
        let height = wanted
            .min(if up { above } else { below })
            .max((pitch + 2 * INSET).min(natural));
        let top = if up { y - GAP - height } else { y + h + GAP };
        // As wide as the longest label, never narrower than the trigger and
        // inside the window.
        let width = rows
            .width(&list.look, measure)
            .min(window_w - 2 * EDGE)
            .max(w);
        // Without room to the right, the list ends where the trigger ends.
        let left = if width > w && x + width > window_w - EDGE {
            (x + w - width).max(EDGE)
        } else {
            x
        };
        self.draw_list(
            [left, top, width, height],
            pitch,
            &rows,
            &list.prefix,
            list.current.as_deref(),
            Some(&list.look),
        );
    }

    /// The choices that match the filter, with the titles of their groups.
    pub(crate) fn list_rows(&self, prefix: &str, items: &[(&str, &str)], filter: &str) -> ListRows {
        let query = filter.trim().to_lowercase();
        let mut groups = Vec::new();
        let titles = self.group_titles(prefix, items, &mut groups);
        let mut shown = None;
        let mut rows = Vec::new();
        for (&(id, label), title) in items.iter().zip(titles) {
            if !query.is_empty() && !label.to_lowercase().contains(&query) {
                continue;
            }
            if let Some(title) = title
                && shown.replace(title) != Some(title)
            {
                rows.push(ListRow::Title(title.to_owned()));
            }
            rows.push(ListRow::Choice(id.to_owned(), label.to_owned()));
        }
        ListRows(rows)
    }

    /// The box and its rows. Rows that do not fit scroll.
    pub(crate) fn draw_list(
        &mut self,
        [x, y, w, height]: Rect,
        pitch: i32,
        rows: &ListRows,
        prefix: &str,
        current: Option<&str>,
        look: Option<&PickerLook>,
    ) {
        let first = self.items.len();
        let radius = look.and_then(|look| look.list.radius).unwrap_or(11);
        let shade = look.map(|look| look.list.rest).unwrap_or_default();
        // The list covers the page: a click between its rows stays with it.
        self.blocking_panel(
            [x, y, w, height],
            shade.border.unwrap_or(Fill::Line),
            radius,
        );
        if let Some(shadow) = look.and_then(|look| look.shadow) {
            self.shadows.insert(first, shadow);
        }
        self.panel(
            [x + 1, y + 1, w - 2, height - 2],
            shade.fill.unwrap_or(Fill::Card),
            (radius - 1).max(0),
        );
        let natural = rows.height(pitch);
        if height >= natural {
            self.draw_rows([x, y, w, natural], pitch, rows, prefix, current, look);
        } else {
            let inset = INSET - 1;
            let area = [x + 1, y + inset, w - 2, height - 2 * inset];
            let content = [w - 2, natural - 2 * inset];
            let key = format!("{prefix}:list");
            self.scroll_area(area, key, ScrollAxes::Vertical, content, |ui, _| {
                ui.draw_rows([x, y, w, natural], pitch, rows, prefix, current, look);
            });
            // Begin with the current choice in the middle.
            let id = |row: &ListRow| match row {
                ListRow::Choice(id, label) if current == Some(label) => {
                    Some(format!("{prefix}:pick:{id}"))
                }
                _ => None,
            };
            if let Some(chosen) = rows.0.iter().find_map(id)
                && let Some(item) = self.items.iter().find(|item| item.action == chosen)
            {
                let middle = item.rect[1] + item.rect[3] / 2 - area[1] - area[3] / 2;
                let area = self.scrolls.last_mut().expect("the list's own area");
                area.offset = area.clamp([0., f64::from(middle)]);
            }
        }
        self.record_popup(first);
    }

    fn draw_rows(
        &mut self,
        [x, y, w, _]: Rect,
        pitch: i32,
        rows: &ListRows,
        prefix: &str,
        current: Option<&str>,
        look: Option<&PickerLook>,
    ) {
        let mut top = y + INSET + 1;
        if !rows.0.iter().any(|row| matches!(row, ListRow::Choice(..))) {
            self.text(
                [x + 14, y + INSET, w - 28, pitch],
                "No matches",
                Style::Muted,
            );
        }
        let trigger = format!("{prefix}:toggle");
        for row in &rows.0 {
            let (id, label) = match row {
                ListRow::Title(title) => {
                    let rect = [x + 14, top + 1, w - 28, HEADING - 2];
                    self.text(rect, title, Style::Muted);
                    top += HEADING;
                    continue;
                }
                ListRow::Choice(id, label) => (id, label),
            };
            let chosen = current == Some(label);
            let option_id = format!("{prefix}:pick:{id}");
            let gesture = self
                .gestures
                .iter_mut()
                .rev()
                .find_map(|gesture| match gesture {
                    Gesture::Choice {
                        trigger: other,
                        options,
                        editor,
                        ..
                    } if *other == trigger => Some((options, editor)),
                    _ => None,
                });
            let editor = gesture.and_then(|(options, editor)| {
                options.push(option_id.clone());
                editor.clone()
            });
            let key = prefix.to_owned();
            let value = label.clone();
            let action = Action::new(move |s| {
                s.set(&key, &value);
                if let Some(field) = &editor {
                    s.set(field, &value)
                }
                s.set(&format!("{key}.open"), "0");
            })
            .id(option_id);
            self.button(
                [x + 6, top, w - 12, pitch - 2],
                label,
                action,
                if chosen {
                    crate::Button::ActiveRow
                } else {
                    crate::Button::Row
                },
            );
            let mut mark = Style::Accent;
            if let Some(look) = look {
                let look = if chosen { look.chosen } else { look.option };
                if chosen {
                    mark = look.rest.ink.unwrap_or(Style::OnSelected);
                }
                self.dress(self.items.len() - 1, option_look(look, chosen));
            }
            if chosen {
                self.icon(
                    [x + w - 30, top + (pitch - 18) / 2, 16, 16],
                    crate::Icon::Checkmark,
                    mark,
                );
            }
            // These rows are placed after `render`, where an application can no
            // longer give them a shape.
            if look.is_some() {
                self.cursor([x + 6, top, w - 12, pitch - 2], crate::Cursor::Pointer);
            }
            top += pitch;
        }
    }

    /// The trigger of a list that no longer fits its place: the area around the
    /// trigger moved, or the window has another size.
    #[doc(hidden)]
    pub fn stale_list(&self, before: &[PlacedList], moved: Option<&str>) -> Option<&str> {
        let list = self.placed.iter().find(|list| {
            moved.is_some() && list.owner.as_deref() == moved
                || before
                    .iter()
                    .any(|old| old.trigger == list.trigger && old.window != list.window)
        })?;
        Some(&list.trigger)
    }

    pub(crate) fn scrolls_in_list(&self, item: usize) -> bool {
        self.scroll_of(item).is_some() && self.popups.iter().any(|list| list.contains(&item))
    }

    /// Whether a point lies on an open list that scrolls. A press there, such
    /// as one on its scroll bar, does not close the list.
    #[doc(hidden)]
    pub fn on_scrolling_list(&self, x: i32, y: i32) -> bool {
        self.popups.iter().any(|list| {
            let scrolls = |area: &crate::ScrollArea| {
                area.items.start >= list.start && area.items.end <= list.end
            };
            !list.is_empty()
                && self.item_contains(list.start, x, y)
                && self.scrolls.iter().any(scrolls)
        })
    }
}

/// The current choice looks chosen, and one that the keyboard reaches has an
/// edge inside the row, where the list cannot clip it.
fn option_look(mut look: Look, chosen: bool) -> Look {
    if look.hovered.fill.is_none() && look.rest.fill.is_none() && !chosen {
        look.hovered.fill = Some(Fill::Sidebar);
    }
    look.focused.border = look.focused.border.or(Some(Fill::Blue));
    look.padding = look.padding.or(Some(option_padding(chosen)));
    look
}

/// The chosen row keeps room for its checkmark.
fn option_padding(chosen: bool) -> [i32; 2] {
    [9, if chosen { 28 } else { 9 }]
}

/// The trigger with what the look leaves open. An open one has the edge of the
/// keyboard focus.
pub(crate) fn trigger_look(look: &PickerLook, open: bool) -> Look {
    let mut look = look.trigger;
    let shade = look.rest;
    look.rest.fill = shade.fill.or(Some(Fill::Card));
    look.rest.border = shade.border.or(Some(Fill::Line));
    look.radius = look.radius.or(Some(9));
    look.padding = look.padding.or(Some(TRIGGER_PADDING));
    look.focused.border = look.focused.border.or(Some(Fill::Blue));
    if open {
        look.rest.border = look.focused.border;
        look.hovered = Shade {
            border: None,
            ..look.hovered
        };
    }
    look
}

pub(crate) enum ListRow {
    Title(String),
    Choice(String, String),
}
pub(crate) struct ListRows(Vec<ListRow>);

impl ListRows {
    /// The width that shows every label. Every row counts with the wider of the
    /// two paddings, so the width does not depend on the current choice.
    fn width(&self, look: &PickerLook, measure: &dyn Fn(&str, Style) -> i32) -> i32 {
        let padding = [(look.option, false), (look.chosen, true)].map(|(look, chosen)| {
            let [before, after] = look.padding.unwrap_or(option_padding(chosen));
            before + after
        });
        let fonts = [look.option, look.chosen].map(|look| look.rest.ink.unwrap_or(Style::Body));
        let width = |row: &ListRow| match row {
            ListRow::Title(title) => match measure(title, Style::Muted) {
                0 => 0,
                text => text + 28,
            },
            ListRow::Choice(_, label) => {
                let text = measure(label, fonts[0]).max(measure(label, fonts[1]));
                match text {
                    0 => 0,
                    text => text + ROWS + padding[0].max(padding[1]),
                }
            }
        };
        self.0.iter().map(width).max().unwrap_or(0)
    }

    pub(crate) fn height(&self, pitch: i32) -> i32 {
        let titles = self.0.iter().filter(|row| matches!(row, ListRow::Title(_)));
        let titles = titles.count();
        let choices = (self.0.len() - titles).max(1);
        2 * INSET + pitch * choices as i32 + HEADING * titles as i32
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_rows_of_a_styled_list_have_the_hand() {
        let mut ui = crate::Ui::default();
        ui.picker_look(Default::default(), |ui| {
            ui.select([10, 10, 100, 28], "A", true, "k", &[("a", "A")])
        });
        ui.place_lists(&crate::Ui::default(), (400, 300));
        let row = ui
            .items
            .iter()
            .find(|item| item.action == "k:pick:a")
            .unwrap()
            .rect;
        assert_eq!(
            ui.cursor_at(row[0] + 4, row[1] + 4),
            Some(crate::Cursor::Pointer)
        );
    }

    use super::*;
    use crate::{Kind, forms::ChoiceKey};

    const SIZE: (i32, i32) = (400, 300);

    fn items(count: usize) -> Vec<(String, String)> {
        (0..count)
            .map(|n| (n.to_string(), format!("Item {n}")))
            .collect()
    }
    fn select(ui: &mut Ui, rect: Rect, count: usize, look: PickerLook) {
        let items = items(count);
        let items: Vec<_> = items.iter().map(|(a, b)| (&**a, &**b)).collect();
        ui.picker_look(look, |ui| ui.select(rect, "Item 7", true, "p", &items));
    }
    fn at(ui: &Ui, id: &str) -> usize {
        ui.items.iter().position(|item| item.action == id).unwrap()
    }
    fn box_of(ui: &Ui) -> Rect {
        ui.items[ui.popups[0].start].rect
    }

    #[test]
    fn a_short_list_opens_down_and_a_low_trigger_opens_up() {
        let mut ui = Ui::default();
        select(&mut ui, [20, 10, 180, 32], 3, PickerLook::default());
        assert!(ui.popups.is_empty());
        ui.place_lists(&Ui::default(), SIZE);
        assert_eq!(box_of(&ui), [20, 48, 180, 100]);
        assert!(ui.scrolls.is_empty());

        let mut ui = Ui::default();
        select(&mut ui, [20, 250, 180, 32], 3, PickerLook::default());
        ui.place_lists(&Ui::default(), SIZE);
        assert_eq!(box_of(&ui), [20, 144, 180, 100]);
    }

    #[test]
    fn a_long_list_scrolls_within_the_limit_and_the_window() {
        let mut ui = Ui::default();
        let look = PickerLook {
            max_height: Some(120),
            shadow: Some(Shadow::default()),
            ..PickerLook::default()
        };
        select(&mut ui, [20, 10, 180, 32], 20, look);
        ui.place_lists(&Ui::default(), SIZE);
        assert_eq!(box_of(&ui), [20, 48, 180, 120]);
        assert_eq!(ui.shadows.len(), 1);
        let area = &ui.scrolls[0];
        assert_eq!(area.rect, [21, 52, 178, 112]);
        assert_eq!(area.content[1], 602);
        // The current choice is in view, and its neighbours follow the keys.
        let chosen = at(&ui, "p:pick:7");
        assert_eq!(ui.visible_rect(chosen).map(|rect| rect[3]), Some(28));
        let trigger = at(&ui, "p:toggle");
        assert_eq!(ui.choice_key(ChoiceKey::Down, Some(trigger)), Some(chosen));
        assert_eq!(
            ui.choice_key(ChoiceKey::Down, Some(chosen)),
            Some(at(&ui, "p:pick:8"))
        );
        assert!(ui.on_scrolling_list(195, 60) && !ui.on_scrolling_list(210, 60));

        let mut ui = Ui::default();
        select(&mut ui, [20, 10, 180, 32], 20, PickerLook::default());
        ui.place_lists(&Ui::default(), SIZE);
        assert_eq!(box_of(&ui), [20, 48, 180, 244]);
    }

    #[test]
    fn a_list_in_a_scroll_area_lies_over_it_at_the_shown_place() {
        let build = || {
            let mut ui = Ui::default();
            ui.scroll_area(
                [0, 20, 400, 200],
                "page",
                ScrollAxes::Vertical,
                [400, 900],
                |ui, _| select(ui, [20, 420, 180, 32], 20, PickerLook::default()),
            );
            ui.text([0, 0, 400, 20], "Title", Style::Heading);
            ui.apply_theme(crate::Theme::Dark);
            ui
        };
        let mut old = build();
        old.scrolls[0].offset = [0., 380.];
        let mut ui = build();
        ui.place_lists(&old, SIZE);
        // The trigger shows at 40, and the list below it.
        assert_eq!(box_of(&ui), [20, 78, 180, 214]);
        assert_eq!(ui.scroll_of(ui.popups[0].start), None);
        assert_eq!(ui.popups[0].end, ui.items.len());
        assert_eq!(ui.scrolls[1].key, "p:list");
        assert_eq!(ui.scroll_at(100, 100), Some(1));
        let Kind::Box(Fill::Rgb(border), _) = ui.items[ui.popups[0].start].kind else {
            panic!("the theme resolves the list")
        };
        assert_eq!(border, crate::Theme::Dark.fill(Fill::Line));
        assert_eq!(ui.stale_list(&ui.placed, None), None);
        assert_eq!(ui.stale_list(&ui.placed, Some("p:list")), None);
        assert_eq!(ui.stale_list(&ui.placed, Some("page")), Some("p:toggle"));
        let mut resized = build();
        resized.place_lists(&old, (400, 280));
        assert_eq!(resized.stale_list(&ui.placed, None), Some("p:toggle"));
    }

    #[test]
    fn a_list_grows_to_its_longest_label_and_stays_in_the_window() {
        let long = [("a", "A"), ("b", "A much longer choice than the trigger")];
        // Ten units a letter.
        let measure = |text: &str, _: Style| text.len() as i32 * 10;
        let open = |x: i32, w: i32, window: i32| {
            let mut ui = Ui::default();
            ui.picker_look(PickerLook::default(), |ui| {
                ui.select([x, 10, w, 32], "A", true, "p", &long)
            });
            ui.place_lists_measured(&Ui::default(), (window, 300), &measure);
            let [left, _, width, _] = box_of(&ui);
            (left, width)
        };
        // 370 for the label, 9 and 28 around it, 12 for the box.
        assert_eq!(open(20, 100, 800), (20, 419));
        // No room to the right: the list ends where the trigger ends.
        assert_eq!(open(690, 100, 800), (371, 419));
        // No room on either side: it lies inside the window.
        assert_eq!(open(200, 100, 440), (8, 419));
        // A window that is too narrow keeps its margins, and the label ends
        // with an ellipsis there.
        assert_eq!(open(20, 100, 300), (8, 284));
        // Never narrower than the trigger.
        assert_eq!(open(20, 500, 800), (20, 500));
    }

    #[test]
    fn a_trigger_of_the_label_and_the_extra_width_fits_the_label() {
        let mut look = PickerLook::default();
        assert_eq!(look.trigger_extra_width(), 41);
        look.trigger = look.trigger.padding(6, 34);
        assert_eq!(look.trigger_extra_width(), 41);
        let padding = trigger_look(&PickerLook::default(), false).padding;
        assert_eq!(padding, Some([10, 30]));
    }

    #[test]
    fn a_picker_without_a_look_is_unchanged() {
        let mut ui = Ui::default();
        ui.select([0, 0, 180, 32], "A", true, "p", &[("a", "A"), ("b", "B")]);
        assert!(ui.lists.is_empty() && ui.looks.is_empty());
        assert_eq!(box_of(&ui), [0, 38, 180, 70]);
        assert_eq!(ui.items[at(&ui, "p:toggle")].rect, [6, 2, 168, 28]);
    }
}

#[cfg(test)]
#[test]
fn only_what_floats_over_the_page_blocks_the_pointer() {
    let mut ui = Ui::default();
    ui.panel([0, 0, 200, 40], Fill::Card, 0);
    ui.choice_rows([0, 50, 120, 36], "pick", &[("a", "A")], "");
    let framed: Vec<_> = ui.blockers.iter().copied().collect();
    ui.blocking_panel([0, 0, 200, 200], Fill::Card, 0);
    assert!(!ui.blockers.contains(&0), "a drawn panel blocks nothing");
    assert_eq!(framed, [ui.popups.first().map_or(usize::MAX, |p| p.start)]);
    assert_eq!(ui.blockers.len(), framed.len() + 1);
}
