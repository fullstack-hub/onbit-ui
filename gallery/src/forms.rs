use crate::Demo;
use naru_ui::{
    forms::{Date, EditHistory, SliderRange},
    *,
};
const SOURCE: &str = include_str!("forms.rs");
pub const DEMOS: &[Demo] = &[
    demo!("ui.radio", "Radio Button", "Choose one option.", radio),
    demo!("ui.switch", "Switch", "Toggle a setting.", switch),
    demo!("ui.rating", "Rating", "Choose a rating.", rating),
    demo!("ui.slider", "Slider", "Adjust a continuous value.", slider),
    demo!("ui.number", "Number Input", "Edit a number.", number),
    demo!(
        "ui.stepper",
        "Stepper",
        "Increase or decrease a value.",
        stepper
    ),
    demo!(
        "ui.select",
        "Select",
        "Set a delivery frequency. Use the arrow keys and Enter to choose.",
        select
    ),
    demo!(
        "ui.combo",
        "Combo Box",
        "Type a frequency and open the list to filter the options.",
        combo
    ),
    demo!("ui.calendar", "Calendar", "Choose a date.", calendar),
    demo!("ui.time", "Time Picker", "Enter a time.", time),
    demo!("ui.color", "Color Picker", "Choose a color.", color),
    demo!(
        "ui.lines",
        "Text Area",
        "Edit multiple lines of text.",
        lines
    ),
    demo!("ui.form", "Form", "Submit a form.", form),
    demo!(
        "ui.setting",
        "Setting Row",
        "Display a setting description.",
        setting
    ),
];
pub const CASES: &[&str] = &[
    "ui.radio|forms.radio:two",
    "ui.switch|forms.switch",
    "ui.rating|forms.rating:3",
    "ui.select|forms.select:toggle",
    "ui.combo|forms.combo:toggle",
    "ui.calendar|forms.calendar:2024-02-29",
    "ui.stepper|forms.step:up",
    "ui.color|forms.color:008050",
    "ui.form|forms.submit",
];
fn radio(ui: &mut Ui, s: &State) {
    let current = if s.get("forms.radio").is_empty() {
        "one"
    } else {
        s.get("forms.radio")
    };
    ui.flow()
        .col()
        .w(540)
        .h(if s.on("alternate") { 172 } else { 78 })
        .center()
        .children(|col| {
            col.text("Send a summary");
            let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
            if s.on("alternate") {
                col.radio_group_vertical(choices, "forms.radio", current);
            } else {
                col.radio_group(choices, "forms.radio", current);
            }
        });
}
fn switch(ui: &mut Ui, s: &State) {
    ui.flow().col().w(300).h(42).center().children(|col| {
        if s.on("alternate") {
            col.switch_label_first("Allow notifications", "forms.switch", s.on("forms.switch"));
        } else {
            col.switch("Allow notifications", "forms.switch", s.on("forms.switch"));
        }
    });
}
fn rating(ui: &mut Ui, s: &State) {
    use naru_ui::forms::RatingStyle;
    let current = s.get("forms.rating").parse().unwrap_or(3);
    ui.flow().w(530).h(122).center().gap(14).children(|col| {
        for (label, key, style) in [
            ("Filled", "forms.rating", RatingStyle::Filled),
            ("Outline", "forms.outline", RatingStyle::Outline),
        ] {
            col.slot(530, 54, |ui, [x, y, _, h]| {
                ui.text([x, y, 96, h], label, Style::Body);
                ui.text([x + 464, y, 64, h], format!("{current} / 5"), Style::Accent);
                ui.rating_with_style([x + 100, y, 350, h], 5, key, current, style);
            });
        }
    });
}
fn slider(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("alternate") { 300 } else { 540 })
        .h(112)
        .center()
        .gap(4)
        .children(|col| {
            let level = s
                .get("forms.slider")
                .parse::<i32>()
                .unwrap_or(50)
                .clamp(0, 100);
            col.slot(540, 30, |ui, [x, y, w, h]| {
                ui.text([x, y, w - 80, h], "Volume", Style::Heading);
                ui.text([x + w - 55, y, 55, h], format!("{level}%"), Style::Accent);
            });
            col.slider(
                "Volume",
                "forms.slider",
                SliderRange::new(0, 100, 50).unwrap(),
            );
            col.slot(540, 22, |ui, [x, y, w, h]| {
                ui.text([x, y, 70, h], "Mute", Style::Muted);
                ui.text([x + w - 41, y, 41, h], "Max", Style::Muted);
            });
        });
}
fn number(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("alternate") { 246 } else { 360 })
        .h(104)
        .center()
        .layers(|ui, b| {
            ui.text(
                b.at(0, 0, b.rect()[2], 30),
                "Quantity (whole units)",
                Style::Body,
            );
            ui.panel(b.at(0, 38, b.rect()[2], 62), Fill::Tint, 12);
            ui.number_input(
                b.at(10, 49, b.rect()[2] - 20, 40),
                "forms.number",
                "forms.number",
            );
        });
}
fn stepper(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("alternate") { 220 } else { 360 })
        .h(82)
        .gap(8)
        .center()
        .children(|col| {
            col.text("Guests");
            col.stepper(s.get("forms.step").parse().unwrap_or(0), "forms.step");
        });
}
fn select(ui: &mut Ui, s: &State) {
    let current = if s.get("forms.select").is_empty() {
        "Weekly"
    } else {
        s.get("forms.select")
    };
    ui.flow()
        .col()
        .w(if s.on("alternate") { 220 } else { 300 })
        .h(198)
        .gap(6)
        .center()
        .children(|col| {
            col.text("Delivery frequency");
            col.select(
                current,
                s.on("forms.select.open"),
                "forms.select",
                &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")],
            )
        });
}
fn combo(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("alternate") { 240 } else { 340 })
        .h(198)
        .gap(6)
        .center()
        .children(|col| {
            col.text("Delivery frequency");
            col.combobox(
                "forms.query",
                "forms.combo",
                &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")],
                s.get("forms.query"),
                s.on("forms.combo.open"),
            )
        });
}
fn calendar(ui: &mut Ui, s: &State) {
    let selected = s
        .get("forms.calendar")
        .parse()
        .unwrap_or(Date::new(2026, 12, 20).unwrap());
    ui.flow().w(560).h(244).center().layers(|ui, bounds| {
        ui.panel(bounds.at(0, 12, 200, 220), Fill::Tint, 16);
        ui.text(bounds.at(22, 32, 160, 24), "Selected date", Style::Muted);
        let weekday = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ][selected.weekday() as usize];
        ui.text(bounds.at(22, 68, 170, 40), weekday, Style::Title);
        ui.text(
            bounds.at(22, 108, 160, 28),
            selected.to_string(),
            Style::Mono,
        );
        ui.panel(bounds.at(22, 151, 156, 1), Fill::Line, 0);
        ui.button(
            bounds.at(16, 166, 168, 38),
            "Reset date",
            "calendar.reset",
            Button::Plain,
        );
        let r = bounds.at(232, 2, 328, 240);
        if s.on("alternate") {
            let month = s.get("visible.month").parse().unwrap_or(selected);
            ui.month_grid(r, "calendar", month, selected);
        } else {
            ui.calendar(r, "Calendar", "forms.calendar", selected);
        }
    });
}
fn time(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("alternate") { 316 } else { 420 })
        .h(104)
        .center()
        .layers(|ui, b| {
            ui.text(
                b.at(0, 0, b.rect()[2], 30),
                "Reminder time (HH:MM)",
                Style::Body,
            );
            ui.panel(b.at(0, 38, b.rect()[2], 62), Fill::Tint, 12);
            ui.time_picker(
                b.at(10, 49, b.rect()[2] - 20, 40),
                "forms.time",
                "forms.time",
            );
        });
}
fn color(ui: &mut Ui, s: &State) {
    let current = if s.get("forms.color").is_empty() {
        "0078D4"
    } else {
        s.get("forms.color")
    };
    ui.flow()
        .col()
        .w(if s.on("alternate") { 414 } else { 560 })
        .h(194)
        .center()
        .gap(12)
        .children(|col| {
            col.slot(560, 52, |ui, [x, y, w, h]| {
                let rgb = u32::from_str_radix(current, 16).unwrap_or(0x0078D4);
                ui.panel([x, y, 52, h], Fill::Rgb(rgb), 10);
                ui.text([x + 68, y, w - 68, 26], "Accent color", Style::Heading);
                ui.text(
                    [x + 68, y + 26, w - 68, 24],
                    format!("#{current}"),
                    Style::Mono,
                );
            });
            col.color_picker(
                &[("0078D4", "Blue"), ("008050", "Green"), ("BA2048", "Red")],
                "forms.color",
                current,
            );
            col.color_picker(
                &[
                    ("7352A8", "Purple"),
                    ("AD520B", "Orange"),
                    ("007878", "Teal"),
                ],
                "forms.color",
                current,
            )
        });
}
fn lines(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("alternate") { 480 } else { 580 })
        .h(240)
        .center()
        .gap(9)
        .children(|col| {
            col.heading("Notes");
            col.text_area("Notes", "forms.lines");
            col.slot(480, 40, |ui, bounds| {
                ui.row(bounds).gap(10).children(|row| {
                    row.button("Apply", "forms.lines:apply").primary();
                    row.button("Undo", "forms.lines:undo");
                    row.button("Redo", "forms.lines:redo");
                });
            });
        });
}
fn form(ui: &mut Ui, s: &State) {
    ui.flow().w(380).h(126).center().gap(9).children(|col| {
        col.heading("Display name");
        col.slot(560, 40, |ui, bounds| {
            ui.row(bounds).gap(20).children(|row| {
                row.field("Enter a name", "forms.name");
                row.button("Submit", "forms.submit").primary();
            });
        });
        col.slot(560, 32, |ui, bounds| {
            ui.form_error(bounds, s.get("forms.error"))
        });
    });
}
fn setting(ui: &mut Ui, _: &State) {
    ui.flow().w(540).h(68).center().children(|col| {
        col.slot(540, 68, |ui, bounds| {
            ui.setting_row(bounds, "Notifications", "Choose when to receive alerts.");
        });
    });
}
pub fn action(s: &mut State, a: &str) -> bool {
    if a == "calendar.reset" {
        s.set("forms.calendar", "");
        s.set("visible.month", "");
        return true;
    }
    if let Some(value) = a
        .strip_prefix("calendar:month:")
        .and_then(|v| v.parse::<Date>().ok())
    {
        s.set("visible.month", value.to_string());
        return true;
    }
    if let Some(value) = a
        .strip_prefix("calendar:day:")
        .and_then(|v| v.parse::<Date>().ok())
    {
        s.set("forms.calendar", value.to_string());
        return true;
    }
    if a == "change:forms.calendar" {
        s.set("visible.month", "");
        return true;
    }
    if let Some((key, value)) = a.split_once(':') {
        let key = if key == "forms.outline" {
            "forms.rating"
        } else {
            key
        };
        if matches!(key, "forms.radio" | "forms.rating" | "forms.color") {
            s.set(key, value);
            if key == "forms.rating" {
                s.status = format!("Rating   {value} / 5");
            }
            return true;
        }
        if key == "forms.select" || key == "forms.combo" {
            let open = format!("{key}.open");
            if value == "toggle" {
                s.toggle(&open);
            } else if let Some(id) = value.strip_prefix("pick:") {
                let label = match id {
                    "one" => "Daily",
                    "two" => "Weekly",
                    "three" => "Monthly",
                    _ => return false,
                };
                s.set(key, label);
                if key == "forms.combo" {
                    s.set("forms.query", label);
                }
                s.set(&open, "0");
            } else {
                return false;
            }
            return true;
        }
        if key == "forms.step" || key == "forms.number" {
            let current: i64 = s.get(key).parse().unwrap_or(0);
            s.set(
                key,
                current
                    .saturating_add(if value == "up" { 1 } else { -1 })
                    .to_string(),
            );
            return true;
        }
        if key == "forms.calendar" {
            if let Ok(date) = value.parse::<Date>() {
                s.set(key, date.to_string());
                return true;
            }
            return false;
        }
        if key == "forms.lines" {
            let history = EditHistory::new("forms.history");
            match value {
                "apply" => history.commit(s, s.get("forms.lines").to_owned()),
                "undo" | "redo" => {
                    history.shift(s, value == "redo");
                    s.set("forms.lines", history.current(s).to_owned());
                }
                _ => return false,
            }
            return true;
        }
        if key == "forms.time" {
            let input = s.get("forms.time");
            let time = if input.is_empty() {
                Some(naru_ui::forms::ClockTime::new(12, 0).unwrap())
            } else {
                input.parse().ok()
            };
            if let Some(time) = time {
                s.set(
                    "forms.time",
                    time.shifted_minutes(if value == "next" { 1 } else { -1 })
                        .to_string(),
                );
                s.status.clear();
            } else {
                s.status = "Enter a time from 00:00 to 23:59".into();
            }
            return true;
        }
    }
    match a {
        "submit:forms.time" => {
            s.status = match s.get("forms.time").parse::<naru_ui::forms::ClockTime>() {
                Ok(t) => format!("Time   {t}"),
                Err(_) => "Enter a time from 00:00 to 23:59".into(),
            }
        }
        "submit:forms.number" => {
            s.status = match s.get("forms.number").parse::<i64>() {
                Ok(t) => format!("Value   {t}"),
                Err(_) => "Enter a whole number".into(),
            }
        }
        "submit:forms.query" => s.set("forms.combo.open", "1"),
        "submit:forms.name" => return action(s, "forms.submit"),
        "forms.switch" => s.toggle(a),
        "forms.submit" => {
            s.set(
                "forms.error",
                if s.get("forms.name").trim().is_empty() {
                    "Enter a name."
                } else {
                    ""
                },
            );
            if s.get("forms.error").is_empty() {
                s.status = "Submitted".into();
            }
        }
        _ => return false,
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_calendar_preserves_iso_date_selection() {
        let mut state = State::default();
        assert!(action(&mut state, "forms.calendar:2024-02-29"));
        assert!(!action(&mut state, "forms.calendar:2023-02-29"));
        let mut ui = Ui::default();
        calendar(&mut ui, &state);
        let picker = ui
            .items
            .iter()
            .find(|it| it.event() == "change:forms.calendar")
            .unwrap();
        assert_eq!(picker.kind, Kind::Calendar(Date::new(2024, 2, 29).unwrap()));
    }
    #[test]
    fn rendered_choices_and_history_work() {
        let mut state = State::default();
        action(&mut state, "forms.select:toggle");
        let mut ui = Ui::default();
        select(&mut ui, &state);
        let event = ui
            .items
            .iter()
            .find(|item| item.action == "forms.select:pick:one")
            .unwrap()
            .action
            .clone();
        assert!(action(&mut state, &event));
        assert_eq!(state.get("forms.select"), "Daily");
        assert!(!state.on("forms.select.open"));
        state.set("forms.lines", "first");
        action(&mut state, "forms.lines:apply");
        state.set("forms.lines", "second");
        action(&mut state, "forms.lines:apply");
        action(&mut state, "forms.lines:undo");
        assert_eq!(state.get("forms.lines"), "first");
        action(&mut state, "forms.lines:redo");
        assert_eq!(state.get("forms.lines"), "second");
    }
    #[test]
    fn options_and_steps_update_state() {
        let mut s = State::default();
        assert!(action(&mut s, "forms.radio:two"));
        assert_eq!(s.get("forms.radio"), "two");
        action(&mut s, "forms.step:up");
        assert_eq!(s.get("forms.step"), "1");
        action(&mut s, "forms.select:toggle");
        assert!(s.on("forms.select.open"));
    }
}
