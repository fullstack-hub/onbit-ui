//! Reusable form controls and value validation for the shared Rust UI model.
use crate::{Action, Button, Fill, Kind, State, Style, Ui};

type Rect = [i32; 4];

/// Visual style for a rating control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RatingStyle {
    #[default]
    Filled,
    Outline,
}

fn selected(is_selected: bool) -> Button {
    if is_selected {
        Button::Selected
    } else {
        Button::Normal
    }
}

fn set_choice(key: &str, value: &str, id: String) -> Action {
    let key = key.to_owned();
    let value = value.to_owned();
    Action::new(move |state| state.set(&key, value.clone())).id(id)
}
fn step_action(key: &str, step: i64, id: String) -> Action {
    let key = key.to_owned();
    Action::new(move |state| {
        let value = state
            .get(&key)
            .parse::<i64>()
            .unwrap_or(0)
            .saturating_add(step);
        state.set(&key, value.to_string());
    })
    .id(id)
}
fn time_action(key: &str, step: i32, id: String) -> Action {
    let key = key.to_owned();
    Action::new(move |state| {
        let input = state.get(&key);
        let value = if input.is_empty() {
            ClockTime::new(12, 0)
        } else {
            input.parse().ok()
        };
        if let Some(time) = value {
            state.set(&key, time.shifted_minutes(step).to_string());
            state.status.clear();
        } else {
            state.status = "Enter a time from 00:00 to 23:59".into();
        }
    })
    .id(id)
}
fn choice_button(u: &mut Ui, rect: Rect, label: &str, prefix: &str, value: &str, active: bool) {
    u.button(
        rect,
        label,
        set_choice(prefix, value, format!("{prefix}:{value}")),
        selected(active),
    );
}

/// Integer values selected by a native, keyboard-accessible slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderRange {
    min: i32,
    max: i32,
    initial: i32,
}

impl SliderRange {
    pub fn new(min: i32, max: i32, initial: i32) -> Option<Self> {
        (min < max && max.checked_sub(min).is_some() && (min..=max).contains(&initial))
            .then_some(Self { min, max, initial })
    }

    pub fn min(self) -> i32 {
        self.min
    }

    pub fn max(self) -> i32 {
        self.max
    }

    pub fn value(self, input: &str) -> i32 {
        input
            .parse::<i32>()
            .map_or(self.initial, |value| value.clamp(self.min, self.max))
    }

    pub fn sample(self, input: &str) -> i32 {
        if self.value(input) == self.max {
            self.min
        } else {
            self.max
        }
    }
}

impl Ui {
    /// A native two-state toggle with an accessible label.
    pub fn switch(&mut self, [x, y, width, height]: Rect, label: &str, action: Action, on: bool) {
        let size = width.clamp(1, 72);
        self.add([x, y, size, height], label, action, Kind::Switch(on));
        if width > size + 8 {
            self.text(
                [x + size + 8, y, width - size - 8, height],
                label,
                Style::Body,
            );
        }
    }

    /// Places the switch after its visible label, keeping its accessible name.
    pub fn switch_label_first(
        &mut self,
        [x, y, width, height]: Rect,
        label: &str,
        action: Action,
        on: bool,
    ) {
        let size = width.clamp(1, 72);
        let label_width = (width - size - 8).max(0);
        if label_width > 0 {
            self.text([x, y, label_width, height], label, Style::Body);
        }
        self.add(
            [x + width - size, y, size, height],
            label,
            action,
            Kind::Switch(on),
        );
    }

    /// Displays the choices in a vertical column.
    pub fn radio_group_vertical(
        &mut self,
        [x, y, w, h]: Rect,
        choices: &[(&str, &str)],
        prefix: &str,
        current: &str,
    ) {
        let count = choices.len().max(1) as i32;
        for (index, &(value, label)) in choices.iter().enumerate() {
            let top = h * index as i32 / count;
            let bottom = h * (index as i32 + 1) / count;
            self.add(
                [x, y + top, w, (bottom - top).max(1)],
                label,
                set_choice(prefix, value, format!("{prefix}:{value}")),
                Kind::Radio {
                    group: prefix.to_owned(),
                    on: current == value,
                },
            );
        }
    }

    /// The first, or with `last` the last, enabled member of the focused radio
    /// group. Home and End go there.
    pub fn end_radio(&self, focus: usize, last: bool) -> Option<usize> {
        let Kind::Radio { ref group, .. } = self.items.get(focus)?.kind else {
            return None;
        };
        let peer = |&index: &usize| {
            matches!(&self.items[index].kind, Kind::Radio { group: other, .. } if group == other)
                && !self.items[index].action.is_empty()
                && self.is_enabled(index)
        };
        let mut all = 0..self.items.len();
        if last {
            all.rfind(peer)
        } else {
            all.find(peer)
        }
    }

    /// Locate the next or previous enabled member of the focused radio group.
    pub fn adjacent_radio(&self, focus: usize, forward: bool) -> Option<usize> {
        let Kind::Radio { ref group, .. } = self.items.get(focus)?.kind else {
            return None;
        };
        let peers = |index: usize| {
            matches!(&self.items[index].kind, Kind::Radio { group: other, .. } if group == other)
                && !self.items[index].action.is_empty()
                && self.is_enabled(index)
        };
        let len = self.items.len();
        (1..len)
            .map(|offset| {
                if forward {
                    (focus + offset) % len
                } else {
                    (focus + len - offset) % len
                }
            })
            .find(|&index| peers(index))
    }

    /// Whether Tab may stop at an item on its way from `from`. A radio group is
    /// one stop, its chosen button or else its first; the arrow keys move
    /// inside it.
    pub fn tab_stops_at(&self, index: usize, from: Option<usize>) -> bool {
        let Some(Kind::Radio { group, on }) = self.items.get(index).map(|item| &item.kind) else {
            return true;
        };
        if from == Some(index) {
            return true;
        }
        let peer = |at: usize| match &self.items[at].kind {
            Kind::Radio { group: other, on } if other == group => Some(*on),
            _ => None,
        };
        if from.is_some_and(|from| peer(from).is_some()) {
            return false;
        }
        let open = |at: usize| !self.items[at].action.is_empty() && self.is_enabled(at);
        *on || !(0..self.items.len())
            .any(|at| open(at) && (peer(at) == Some(true) || (at < index && peer(at).is_some())))
    }

    /// Lays out a group of mutually exclusive choices. Pass the selected value
    /// back after handling the action with the selected choice ID.
    pub fn radio_group(
        &mut self,
        [x, y, w, h]: Rect,
        choices: &[(&str, &str)],
        prefix: &str,
        current: &str,
    ) {
        let count = choices.len().max(1) as i32;
        for (index, &(value, label)) in choices.iter().enumerate() {
            let left = w * index as i32 / count;
            let right = w * (index as i32 + 1) / count;
            self.add(
                [x + left, y, (right - left - 6).max(1), h],
                label,
                set_choice(prefix, value, format!("{prefix}:{value}")),
                Kind::Radio {
                    group: prefix.to_owned(),
                    on: current == value,
                },
            );
        }
    }

    /// Slider with equally spaced, focusable stops. Each stop can be activated
    /// with the pointer or keyboard. Applications choose the available stops.
    pub fn slider(&mut self, [x, y, w, h]: Rect, stops: &[i64], prefix: &str, current: i64) {
        self.gestures.push(crate::Gesture::Slider(
            stops
                .iter()
                .map(|stop| format!("{prefix}:{stop}"))
                .collect(),
        ));
        let min = stops.first().copied().unwrap_or(0);
        let max = stops.last().copied().unwrap_or(0);
        let ratio = if max <= min {
            0.0
        } else {
            ((current as f64 - min as f64) / (max as f64 - min as f64)).clamp(0.0, 1.0)
        };
        self.progress([x, y, w, 8], ratio);
        let width = w / stops.len().max(1) as i32;
        for (index, &stop) in stops.iter().enumerate() {
            let label = stop.to_string();
            choice_button(
                self,
                [
                    x + index as i32 * width,
                    y + 16,
                    (width - 5).max(1),
                    (h - 16).max(1),
                ],
                &label,
                prefix,
                &label,
                stop == current,
            );
        }
    }

    pub fn rating(&mut self, rect: Rect, maximum: u8, prefix: &str, current: u8) {
        self.rating_with_style(rect, maximum, prefix, current, RatingStyle::Filled);
    }

    pub fn rating_with_style(
        &mut self,
        rect: Rect,
        maximum: u8,
        prefix: &str,
        current: u8,
        style: RatingStyle,
    ) {
        let [x, y, w, h] = rect;
        if maximum == 0 || w <= 0 || h <= 0 {
            return;
        }
        let group = format!("rating-{}", self.items.len());
        let clear = if w >= 270 { 68 } else { 0 };
        let stride = ((w - clear) / i32::from(maximum)).min(48);
        let start = x + (w - clear - stride * i32::from(maximum)) / 2;
        let size = (stride - 8).min(h - 6).min(26);
        if size <= 0 {
            return;
        }
        for value in 1..=maximum {
            let left = start + (i32::from(value) - 1) * stride;
            let selected = if current == value { ", selected" } else { "" };
            self.label_action(
                format!("{group}:{value}"),
                format!("{value} of {maximum} stars{selected}"),
            );
            self.button(
                [left, y, stride - 2, h],
                "",
                set_choice(prefix, &value.to_string(), format!("{group}:{value}")),
                Button::Plain,
            );
            self.icon(
                [
                    left + (stride - size) / 2 - 1,
                    y + (h - size) / 2,
                    size,
                    size,
                ],
                if value <= current && style == RatingStyle::Filled {
                    crate::Icon::StarFilled
                } else {
                    crate::Icon::Star
                },
                if value <= current {
                    Style::Accent
                } else {
                    Style::Muted
                },
            );
        }
        if clear > 0 {
            self.button(
                [start + stride * i32::from(maximum), y, clear, h],
                "Clear",
                set_choice(prefix, "0", format!("{group}:0")),
                Button::Plain,
            );
        }
    }

    /// Edit a value and commit with Enter or one of the step buttons.
    pub fn number_input(&mut self, [x, y, w, h]: Rect, field: &str) {
        self.number_input_by([x, y, w, h], field, 1);
    }

    pub fn number_input_by(&mut self, [x, y, w, h]: Rect, field: &str, step: i64) {
        let step = step.max(1);
        self.button(
            [x, y, 56, h],
            if step == 1 {
                "−".into()
            } else {
                format!("−{step}")
            },
            step_action(field, -step, format!("{field}:down")),
            Button::Normal,
        );
        let key = field.to_owned();
        self.field([x + 64, y, (w - 128).max(1), h], "Number", field, false)
            .on_submit(move |s| {
                s.status = match s.get(&key).parse::<i64>() {
                    Ok(n) => format!("Value   {n}"),
                    Err(_) => "Enter a whole number".into(),
                }
            });
        self.button(
            [x + (w - 56).max(0), y, 56, h],
            if step == 1 {
                "+".into()
            } else {
                format!("+{step}")
            },
            step_action(field, step, format!("{field}:up")),
            Button::Normal,
        );
        self.label_action(format!("{field}:down"), "Decrease number");
        self.label_action(format!("{field}:up"), "Increase number");
    }

    pub fn stepper(&mut self, [x, y, w, h]: Rect, value: i64, prefix: &str) {
        self.stepper_by([x, y, w, h], value, prefix, 1);
    }

    pub fn stepper_by(&mut self, [x, y, w, h]: Rect, value: i64, prefix: &str, step: i64) {
        let step = step.max(1);
        let label = value.to_string();
        let width = w.min((label.len() as i32 * 11 + 140).max(184));
        let left = x + (w - width) / 2;
        let side = (width / 3).clamp(1, 52);
        let inset = ((width - label.len() as i32 * 10) / 2).max(side + 4);
        self.button(
            [left, y, side, h],
            if step == 1 {
                "−".into()
            } else {
                format!("−{step}")
            },
            step_action(prefix, -step, format!("{prefix}:down")),
            Button::Normal,
        );
        self.text(
            [left + inset, y, (width - side - inset).max(1), h],
            label,
            Style::Heading,
        );
        self.button(
            [left + width - side, y, side, h],
            if step == 1 {
                "+".into()
            } else {
                format!("+{step}")
            },
            step_action(prefix, step, format!("{prefix}:up")),
            Button::Normal,
        );
        self.label_action(
            format!("{prefix}:down"),
            format!("Decrease value, currently {value}"),
        );
        self.label_action(
            format!("{prefix}:up"),
            format!("Increase value, currently {value}"),
        );
    }

    /// Custom select. The caller stores whether the menu is open, and can
    /// combine this with an editable filter by using `choice_rows` directly.
    pub fn select(
        &mut self,
        [x, y, w, h]: Rect,
        current: &str,
        open: bool,
        prefix: &str,
        items: &[(&str, &str)],
    ) {
        // A disabled picker does not open.
        let open = open && !self.disabling;
        self.picker_trigger([x, y, w, h], current, open, prefix, None);
        if let Some(look) = self.picker.filter(|_| open) {
            self.defer_list(prefix, [x, y, w, h], items, "", current, look);
        } else if open {
            self.popup([x, y + h + 6, w, h], prefix, items, "", Some(current));
        }
    }

    fn picker_trigger(
        &mut self,
        [x, y, w, h]: Rect,
        current: &str,
        open: bool,
        prefix: &str,
        editor: Option<&str>,
    ) {
        let trigger = format!("{prefix}:toggle");
        self.gestures.push(crate::Gesture::Choice {
            trigger: trigger.clone(),
            editor: editor.map(str::to_owned),
            open,
            options: Vec::new(),
        });
        let look = self
            .picker
            .map(|look| crate::picker_list::trigger_look(&look, open));
        if let Some(look) = look {
            let key = format!("{prefix}.open");
            let action = Action::new(move |s| s.toggle(&key)).id(trigger);
            self.button([x, y, w, h], current, action, Button::Row);
            self.dress(self.items.len() - 1, look);
            let ink = match look.rest.ink {
                _ if self.disabling => Style::Muted,
                Some(ink) => ink,
                None => Style::Accent,
            };
            self.chevron([x + w - 26, y + (h - 16) / 2, 16, 16], open, ink);
            return;
        }
        self.panel([x, y, w, h], if open { Fill::Blue } else { Fill::Line }, 9);
        let edge = if open { 2 } else { 1 };
        let inner = [x + edge, y + edge, w - edge * 2, h - edge * 2];
        self.panel(inner, Fill::Card, 9 - edge);
        self.button(
            [x + 6, y + edge, (w - 12).max(1), h - 2 * edge],
            current,
            {
                let key = format!("{prefix}.open");
                Action::new(move |s| s.toggle(&key)).id(trigger)
            },
            Button::Row,
        );
        let ink = if self.disabling {
            Style::Muted
        } else {
            Style::Accent
        };
        self.chevron([x + w - 26, y + (h - 16) / 2, 16, 16], open, ink);
    }

    fn chevron(&mut self, rect: Rect, open: bool, ink: Style) {
        let icon = if open {
            crate::Icon::ChevronUp
        } else {
            crate::Icon::ChevronDown
        };
        self.icon(rect, icon, ink);
    }

    pub fn choice_rows(&mut self, rect: Rect, prefix: &str, items: &[(&str, &str)], filter: &str) {
        self.popup(rect, prefix, items, filter, None);
    }
    fn popup(
        &mut self,
        [x, y, w, h]: Rect,
        prefix: &str,
        items: &[(&str, &str)],
        filter: &str,
        current: Option<&str>,
    ) {
        let rows = self.list_rows(prefix, items, filter);
        let pitch = (h - 2).max(24);
        let height = rows.height(pitch);
        self.draw_list([x, y, w, height], pitch, &rows, prefix, current, None);
    }

    pub fn combobox(
        &mut self,
        [x, y, w, h]: Rect,
        field: &str,
        prefix: &str,
        items: &[(&str, &str)],
        query: &str,
        open: bool,
    ) {
        let open_key = format!("{prefix}.open");
        let field_key = field;
        self.field([x, y, (w - 88).max(1), h], "Filter options", field, false)
            .on_submit(move |s| s.set(&open_key, "1"));
        let open = open && !self.disabling;
        self.picker_trigger(
            [x + w - 84, y, 84, h],
            if open { "Close" } else { "List" },
            open,
            prefix,
            Some(field),
        );
        if let Some(look) = self.picker {
            let field = crate::Look {
                padding: None,
                ..crate::picker_list::trigger_look(&look, false)
            };
            let at = self
                .items
                .iter()
                .rposition(|item| item.action == field_key && matches!(item.kind, Kind::Field(_)));
            self.dress(at.expect("the field was added"), field);
        }
        if let Some(look) = self.picker.filter(|_| open) {
            self.defer_list(prefix, [x, y, w, h], items, query, query, look);
        } else if open {
            self.popup([x, y + h + 4, w, h], prefix, items, query, Some(query));
        }
    }

    /// A row of palette choices sharing the current RGB value.
    pub fn color_picker(
        &mut self,
        rect: Rect,
        colors: &[(&str, &str)],
        prefix: &str,
        current_hex: &str,
    ) {
        let [x, y, w, h] = rect;
        let stride = w / colors.len().max(1) as i32;
        for (i, &(hex, label)) in colors.iter().enumerate() {
            let left = x + i as i32 * stride;
            let swatch = (h - 8).clamp(0, 24).min((stride - 36).max(0));
            if let Some(rgb) = parse_rgb(hex).filter(|_| swatch > 0) {
                self.panel(
                    [left, y + (h - swatch) / 2, swatch, swatch],
                    crate::Fill::Rgb(rgb),
                    swatch / 2,
                );
            }
            self.add(
                [left + swatch + 7, y, (stride - swatch - 12).max(1), h],
                label,
                set_choice(prefix, hex, format!("{prefix}:{hex}")),
                Kind::Radio {
                    group: prefix.to_owned(),
                    on: current_hex.eq_ignore_ascii_case(hex),
                },
            );
        }
    }

    /// A line editor whose rows use the platform text input controls.
    /// Native multiline editor. Read the draft in the handler for an Apply button.
    /// Shared models should store line breaks as LF.
    pub fn text_area(&mut self, rect: Rect, label: &str, key: &str) {
        self.add(rect, label, Action::none().id(key), Kind::TextArea);
    }

    /// Native slider. The new value is passed to `Application::edit` before
    /// dispatching the attached callback.
    pub fn range_slider(&mut self, rect: Rect, label: &str, key: &str, range: SliderRange) {
        self.add(rect, label, Action::none().id(key), Kind::Range(range));
    }

    /// A single-date system calendar. Native changes call `Application::edit`
    /// with an ISO 8601 date before dispatch.
    /// Dates before 1753 display as January 1, 1753 on all platforms.
    pub fn calendar(&mut self, rect: Rect, label: &str, key: &str, selected: Date) {
        self.add(
            rect,
            label,
            Action::none().id(key),
            Kind::Calendar(selected.max(Date::CALENDAR_MIN)),
        );
    }

    pub fn time_picker(&mut self, [x, y, w, h]: Rect, field: &str) {
        self.time_picker_by([x, y, w, h], field, 1);
    }

    pub fn time_picker_by(&mut self, [x, y, w, h]: Rect, field: &str, minutes: i32) {
        let minutes = minutes.clamp(1, 1439);
        self.button(
            [x, y, 88, h],
            format!("−{minutes} min"),
            time_action(field, -minutes, format!("{field}:previous")),
            Button::Normal,
        );
        let key = field.to_owned();
        self.field([x + 96, y, (w - 192).max(1), h], "HH:MM", field, false)
            .on_submit(move |s| {
                s.status = match s.get(&key).parse::<ClockTime>() {
                    Ok(n) => format!("Time   {n}"),
                    Err(_) => "Enter a time from 00:00 to 23:59".into(),
                }
            });
        self.button(
            [x + (w - 88).max(0), y, 88, h],
            format!("+{minutes} min"),
            time_action(field, minutes, format!("{field}:next")),
            Button::Normal,
        );
        self.label_action(
            format!("{field}:previous"),
            format!("Subtract {minutes} minutes"),
        );
        self.label_action(format!("{field}:next"), format!("Add {minutes} minutes"));
    }

    pub fn form_error(&mut self, rect: Rect, error: &str) {
        if !error.is_empty() {
            self.text(rect, error, Style::Red);
        }
    }

    pub fn setting_row(&mut self, [x, y, w, h]: Rect, label: &str, description: &str) {
        self.text([x, y, w, 29], label, Style::Heading);
        self.text([x, y + 30, w, (h - 30).max(1)], description, Style::Muted);
        self.panel([x, y + h, w, 1], Fill::Line, 0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberRange {
    low: i64,
    high: i64,
    step: i64,
}

impl NumberRange {
    pub fn new(low: i64, high: i64, step: i64) -> Option<Self> {
        (low <= high && step > 0).then_some(Self { low, high, step })
    }
    pub fn parse(self, input: &str) -> Option<i64> {
        input
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|value| (self.low..=self.high).contains(value))
    }
    pub fn shift(self, value: i64, increase: bool) -> i64 {
        let value = value.clamp(self.low, self.high);
        if increase {
            value.saturating_add(self.step).min(self.high)
        } else {
            value.saturating_sub(self.step).max(self.low)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    /// Minimum Gregorian date offered by the shared native calendar.
    pub const CALENDAR_MIN: Self = Self {
        year: 1753,
        month: 1,
        day: 1,
    };
    pub const CALENDAR_MAX: Self = Self {
        year: 9999,
        month: 12,
        day: 31,
    };

    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        ((1..=9999).contains(&year) && day > 0 && day <= Self::days_in_month(year, month))
            .then_some(Self { year, month, day })
    }
    pub fn year(self) -> u16 {
        self.year
    }
    pub fn month(self) -> u8 {
        self.month
    }
    pub fn day(self) -> u8 {
        self.day
    }
    pub fn days_in_month(year: u16, month: u8) -> u8 {
        match month {
            2 if year.is_multiple_of(4)
                && (!year.is_multiple_of(100) || year.is_multiple_of(400)) =>
            {
                29
            }
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            _ => 0,
        }
    }
    /// Monday is zero.
    pub fn weekday(self) -> u8 {
        let year = u32::from(self.year) - 1;
        let days = 365 * year + year / 4 - year / 100 + year / 400;
        let before_month: u32 = (1..self.month)
            .map(|month| u32::from(Self::days_in_month(self.year, month)))
            .sum();
        ((days + before_month + u32::from(self.day) - 1) % 7) as u8
    }
    pub fn shifted_month(self, offset: i32) -> Self {
        let index = i32::from(self.year - 1) * 12 + i32::from(self.month - 1);
        let next = index.saturating_add(offset).clamp(0, 9999 * 12 - 1);
        let year = (next / 12 + 1) as u16;
        let month = (next % 12 + 1) as u8;
        Self {
            year,
            month,
            day: self.day.min(Self::days_in_month(year, month)),
        }
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl std::str::FromStr for Date {
    type Err = ();
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let (year, rest) = input.trim().split_once('-').ok_or(())?;
        let (month, day) = rest.split_once('-').ok_or(())?;
        if [year, month, day]
            .into_iter()
            .zip([4, 2, 2])
            .any(|(part, width)| {
                part.len() != width || !part.bytes().all(|byte| byte.is_ascii_digit())
            })
        {
            return Err(());
        }
        Self::new(
            year.parse().map_err(|_| ())?,
            month.parse().map_err(|_| ())?,
            day.parse().map_err(|_| ())?,
        )
        .ok_or(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ClockTime(u16);

impl ClockTime {
    pub fn new(hour: u8, minute: u8) -> Option<Self> {
        (hour < 24 && minute < 60).then_some(Self(u16::from(hour) * 60 + u16::from(minute)))
    }
    pub fn shifted_minutes(self, offset: i32) -> Self {
        Self(((i32::from(self.0) + offset.rem_euclid(1440)) % 1440) as u16)
    }
}

impl std::fmt::Display for ClockTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl std::str::FromStr for ClockTime {
    type Err = ();
    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let (hour, minute) = input.trim().split_once(':').ok_or(())?;
        if [hour, minute]
            .into_iter()
            .any(|part| part.len() != 2 || !part.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(());
        }
        Self::new(
            hour.parse().map_err(|_| ())?,
            minute.parse().map_err(|_| ())?,
        )
        .ok_or(())
    }
}

pub fn parse_rgb(input: &str) -> Option<u32> {
    let trimmed = input.trim();
    let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
    (digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

pub fn required_text(value: &str, maximum_chars: usize) -> bool {
    !value.trim().is_empty() && value.trim().chars().count() <= maximum_chars
}

/// Stores committed edits in a bounded State history. New edits after undo
/// truncate future edits. Keystrokes remain drafts until the caller commits.
pub struct EditHistory<'a> {
    key: &'a str,
}

impl<'a> EditHistory<'a> {
    pub const MAX_EDITS: usize = 64;

    pub fn new(key: &'a str) -> Self {
        Self { key }
    }

    fn metadata(&self, state: &State) -> (usize, usize) {
        let parse = |key| {
            state
                .get(&format!("{}.{}", self.key, key))
                .parse::<usize>()
                .unwrap_or_default()
                .min(Self::MAX_EDITS)
        };
        let end = parse("end");
        (parse("index").min(end), end)
    }

    fn slot(&self, index: usize) -> String {
        format!("{}.value.{index}", self.key)
    }

    pub fn current<'s>(&self, state: &'s State) -> &'s str {
        state.get(&self.slot(self.metadata(state).0))
    }

    pub fn position(&self, state: &State) -> (usize, usize) {
        self.metadata(state)
    }

    pub fn commit(&self, state: &mut State, value: String) {
        if self.current(state) == value {
            return;
        }
        let (index, _) = self.metadata(state);
        let next_index = if index == Self::MAX_EDITS {
            for i in 0..Self::MAX_EDITS {
                let next = state.get(&self.slot(i + 1)).to_owned();
                state.set(&self.slot(i), next);
            }
            index
        } else {
            index + 1
        };
        state.set(&self.slot(next_index), value);
        state.set(&format!("{}.index", self.key), next_index.to_string());
        state.set(&format!("{}.end", self.key), next_index.to_string());
    }

    pub fn shift(&self, state: &mut State, forward: bool) {
        let (index, end) = self.metadata(state);
        let next = if forward {
            (index + 1).min(end)
        } else {
            index.saturating_sub(1)
        };
        state.set(&format!("{}.index", self.key), next.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_reject_impossible_days_and_saturate_year_bounds() {
        assert!("1900-02-29".parse::<Date>().is_err());
        assert!("2000-02-29".parse::<Date>().is_ok());
        assert!("2026-+1-01".parse::<Date>().is_err());
        let monday = Date::new(2024, 1, 1).unwrap();
        assert_eq!(monday.weekday(), 0);
        let end = Date::new(2024, 1, 31).unwrap();
        assert_eq!(end.shifted_month(1).to_string(), "2024-02-29");
        assert_eq!(end.shifted_month(i32::MAX).to_string(), "9999-12-31");
    }

    #[test]
    fn wraps_time_and_clamps_numbers_without_overflow() {
        let time = ClockTime::new(23, 59).unwrap();
        assert_eq!(time.shifted_minutes(1).to_string(), "00:00");
        assert_eq!(ClockTime::default().shifted_minutes(-1), time);
        assert!("24:00".parse::<ClockTime>().is_err());
        assert!("+1:30".parse::<ClockTime>().is_err());
        let limits = NumberRange::new(0, i64::MAX, 3).unwrap();
        assert_eq!(limits.shift(i64::MAX - 1, true), i64::MAX);
        assert_eq!(limits.shift(1, false), 0);
        assert_eq!(limits.parse("-1"), None);
        assert_eq!(parse_rgb("#00ffA4"), Some(0x00ffa4));
        assert_eq!(parse_rgb("12345"), None);
    }

    #[test]
    fn follows_commits_and_prunes_redo_after_a_new_edit() {
        let mut state = State::default();
        let history = EditHistory::new("edit");
        history.commit(&mut state, "가".into());
        history.commit(&mut state, "나".into());
        history.shift(&mut state, false);
        assert_eq!(history.current(&state), "가");
        history.shift(&mut state, true);
        assert_eq!(history.current(&state), "나");
        history.shift(&mut state, false);
        history.commit(&mut state, "다".into());
        history.shift(&mut state, true);
        assert_eq!(history.current(&state), "다");
        for i in 0..128 {
            history.commit(&mut state, i.to_string());
        }
        assert_eq!(history.position(&state), (64, 64));
        assert_eq!(history.current(&state), "127");
    }
}

/// Keyboard navigation for custom single-select and filtered lists.
#[derive(Clone, Copy)]
pub enum ChoiceKey {
    Up,
    Down,
    Confirm,
    Dismiss,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerPart {
    Trigger(bool),
    Option(bool),
}
impl PickerPart {
    pub fn description(self) -> &'static str {
        match self {
            Self::Trigger(true) => "Expanded",
            Self::Trigger(false) => "Collapsed",
            Self::Option(true) => "Selected",
            Self::Option(false) => "Not selected",
        }
    }
}
impl Ui {
    pub fn picker_part(&self, index: usize) -> Option<PickerPart> {
        let item = self.items.get(index)?;
        if !matches!(item.kind, Kind::Btn(_)) {
            return None;
        }
        for gesture in &self.gestures {
            if let crate::Gesture::Choice {
                trigger,
                open,
                options,
                ..
            } = gesture
            {
                if trigger == &item.action {
                    return Some(PickerPart::Trigger(*open));
                }
                if *open && options.contains(&item.action) {
                    return Some(PickerPart::Option(matches!(
                        item.kind,
                        Kind::Btn(Button::ActiveRow)
                    )));
                }
            }
        }
        None
    }
    /// Only an open editable picker needs to refresh results on each edit.
    pub fn filtering_choice(&self, field: &str) -> bool {
        self.gestures.iter().any(|gesture| {
            matches!(gesture,
                crate::Gesture::Choice { editor: Some(key), open: true, .. } if key == field
            )
        })
    }

    /// Capture the stable trigger before dispatch removes the option rows.
    /// The next frame may have a different item order or no picker at all.
    pub fn choice_trigger(&self, control_id: &str) -> Option<String> {
        let index = self.choice_focus(control_id)?;
        Some(self.items[index].action.clone())
    }

    pub fn choice_focus(&self, control_id: &str) -> Option<usize> {
        let trigger = self.gestures.iter().find_map(|gesture| match gesture {
            crate::Gesture::Choice {
                trigger, options, ..
            } if trigger == control_id || options.iter().any(|id| id == control_id) => {
                Some(trigger)
            }
            _ => None,
        })?;
        self.items.iter().position(|item| &item.action == trigger)
    }
    pub fn choice_key(&self, key: ChoiceKey, focused: Option<usize>) -> Option<usize> {
        let focused_id = focused
            .and_then(|index| self.items.get(index))
            .map(|item| &item.action);
        let (trigger, options) = self.gestures.iter().find_map(|gesture| match gesture {
            crate::Gesture::Choice {
                trigger,
                open: true,
                options,
                ..
            } if focused_id.is_some_and(|id| id == trigger || options.contains(id))
                || (focused_id.is_none() && matches!(key, ChoiceKey::Dismiss)) =>
            {
                Some((trigger, options))
            }
            _ => None,
        })?;
        if matches!(key, ChoiceKey::Dismiss) {
            return self.items.iter().position(|item| &item.action == trigger);
        }
        let items: Vec<_> = options
            .iter()
            .filter_map(|id| self.items.iter().position(|item| &item.action == id))
            .collect();
        let active = items.iter().position(|&i| Some(i) == focused);
        let len = items.len();
        if len == 0 {
            return None;
        }
        let chosen = items
            .iter()
            .copied()
            .find(|&i| matches!(self.items[i].kind, Kind::Btn(Button::ActiveRow)));
        match key {
            ChoiceKey::Confirm => active.map(|i| items[i]),
            // The keys start at the current choice. A list that scrolls without
            // one starts at its top, which is what it shows.
            ChoiceKey::Up | ChoiceKey::Down
                if active.is_none()
                    && (chosen.is_some() || items.iter().any(|&i| self.scrolls_in_list(i))) =>
            {
                chosen.or(Some(items[0]))
            }
            ChoiceKey::Up => Some(items[active.map_or(len - 1, |i| (i + len - 1) % len)]),
            ChoiceKey::Down => Some(items[active.map_or(0, |i| (i + 1) % len)]),
            ChoiceKey::Dismiss => None,
        }
    }
}
#[test]
fn picker_keys_wrap() {
    let mut u = Ui::default();
    u.select(
        [0, 0, 110, 30],
        "팀",
        true,
        "team",
        &[("1", "첫째"), ("2", "둘째")],
    );
    u.select([200, 0, 100, 30], "Empty", true, "empty", &[]);
    let idx = |a: &str| u.items.iter().position(|i| i.action == a).unwrap();
    let empty = idx("empty:toggle");
    assert_eq!(u.picker_part(empty), Some(PickerPart::Trigger(true)));
    assert_eq!(u.choice_key(ChoiceKey::Dismiss, Some(empty)), Some(empty));
    assert_eq!(u.choice_key(ChoiceKey::Down, Some(empty)), None);
    assert_eq!(u.choice_key(ChoiceKey::Down, None), None);
    let (first, last) = (idx("team:pick:1"), idx("team:pick:2"));
    assert_eq!(u.choice_key(ChoiceKey::Up, Some(first)), Some(last));
    assert_eq!(u.choice_key(ChoiceKey::Down, Some(last)), Some(first));
    assert_eq!(
        u.choice_key(ChoiceKey::Dismiss, Some(last)),
        Some(idx("team:toggle"))
    );
    assert_eq!(u.choice_key(ChoiceKey::Confirm, Some(last)), Some(last));
    assert_eq!(u.choice_focus("team:pick:2"), Some(idx("team:toggle")));
}

#[test]
fn picker_keys_start_at_the_current_choice() {
    let options = [("1", "First"), ("2", "Second"), ("3", "Third")];
    let mut u = Ui::default();
    u.select([0, 0, 110, 30], "Second", true, "team", &options);
    let idx = |a: &str| u.items.iter().position(|i| i.action == a).unwrap();
    let (trigger, second) = (idx("team:toggle"), idx("team:pick:2"));
    for key in [ChoiceKey::Down, ChoiceKey::Up] {
        assert_eq!(u.choice_key(key, Some(trigger)), Some(second));
    }
    let mut u = Ui::default();
    u.select([0, 0, 110, 30], "None", true, "team", &options);
    let idx = |a: &str| u.items.iter().position(|i| i.action == a).unwrap();
    let trigger = Some(idx("team:toggle"));
    assert_eq!(
        u.choice_key(ChoiceKey::Down, trigger),
        Some(idx("team:pick:1"))
    );
    assert_eq!(
        u.choice_key(ChoiceKey::Up, trigger),
        Some(idx("team:pick:3"))
    );
}

#[test]
fn radio_navigation_wraps_inside_its_group() {
    let mut ui = Ui::default();
    ui.radio_group(
        [0, 0, 150, 24],
        &[("a", "A"), ("b", "B"), ("c", "C")],
        "first",
        "b",
    );
    ui.radio_group([0, 25, 150, 24], &[("a", "A"), ("b", "B")], "second", "");
    assert!(matches!(ui.items[1].kind, Kind::Radio { on: true, .. }));
    assert_eq!(ui.adjacent_radio(2, true), Some(0));
    assert_eq!(ui.adjacent_radio(0, false), Some(2));
    assert_eq!(ui.adjacent_radio(4, true), Some(3));
}

#[test]
fn tab_stops_once_in_a_radio_group() {
    let mut ui = Ui::default();
    let choices = [("a", "A"), ("b", "B"), ("c", "C")];
    ui.radio_group([0, 0, 150, 24], &choices, "first", "b");
    ui.radio_group([0, 25, 150, 24], &choices, "second", "");
    ui.button(
        [0, 50, 50, 24],
        "Save",
        Action::none().id("save"),
        Button::Plain,
    );
    let stops = |ui: &Ui, from| {
        (0..ui.items.len())
            .filter(|&index| ui.tab_stops_at(index, from))
            .collect::<Vec<_>>()
    };
    assert_eq!(stops(&ui, None), [1, 3, 6]);
    assert_eq!(stops(&ui, Some(6)), [1, 3, 6]);
    // Tab leaves the group from any of its buttons.
    assert_eq!(stops(&ui, Some(1)), [1, 3, 6]);
    assert_eq!(stops(&ui, Some(2)), [2, 3, 6]);
    assert_eq!(stops(&ui, Some(5)), [1, 5, 6]);
}

#[test]
fn stepper_centers_short_and_signed_values() {
    for width in [220, 360] {
        for value in [-123, 0, 7, 100] {
            let mut ui = Ui::default();
            ui.stepper([0, 0, width, 40], value, "count");
            let [x, _, _, _] = ui.items[1].rect;
            let center = x + value.to_string().len() as i32 * 5;
            assert!((center - width / 2).abs() <= 1);
            assert!(x >= ui.items[0].rect[0] + ui.items[0].rect[2]);
            assert_eq!(ui.items[2].action, "count:up");
        }
    }
}

#[test]
fn selection_restores_only_the_original_trigger_after_rerender() {
    let mut open = Ui::default();
    open.select([0, 0, 180, 32], "Daily", true, "period", &[("w", "Weekly")]);
    let trigger = open.choice_trigger("period:pick:w").unwrap();
    let mut closed = Ui::default();
    closed.select([0, 0, 180, 32], "Other", false, "other", &[]);
    assert_eq!(closed.choice_focus(&trigger), None);
    closed.select([0, 50, 180, 32], "Weekly", false, "period", &[]);
    let index = closed.choice_focus(&trigger).unwrap();
    assert_eq!(closed.items[index].action, "period:toggle");
    assert_eq!(closed.choice_trigger("unrelated"), None);
}

#[test]
fn home_and_end_reach_the_ends_of_the_focused_group() {
    let mut ui = Ui::default();
    let choices = [("a", "A"), ("b", "B"), ("c", "C")];
    ui.radio_group([0, 0, 150, 24], &choices, "first", "b");
    ui.radio_group([0, 25, 150, 24], &choices, "second", "");
    ui.enabled(false, |ui| {
        ui.radio_group([0, 50, 150, 24], &[("d", "D")], "off", "");
    });
    assert_eq!(ui.end_radio(1, false), Some(0));
    assert_eq!(ui.end_radio(1, true), Some(2));
    assert_eq!(ui.end_radio(4, false), Some(3));
    assert_eq!(ui.end_radio(3, true), Some(5));
    assert_eq!(ui.end_radio(6, true), None);
}
