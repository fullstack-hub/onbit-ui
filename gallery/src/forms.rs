use crate::Demo;
use onbit_ui::{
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
            let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
            let choices = if s.on("setting.0") {
                &all[..2]
            } else {
                &all[..]
            };
            if s.on("alternate") {
                col.radio_group_vertical(choices, "forms.radio", current);
            } else {
                col.radio_group(choices, "forms.radio", current);
            }
        });
}
fn switch(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("setting.0") { 72 } else { 300 })
        .h(42)
        .center()
        .children(|col| {
            if s.on("alternate") {
                col.switch_label_first("Allow notifications", s.on("forms.switch"))
                    .on_change(|s, checked| s.set("forms.switch", if checked { "1" } else { "0" }));
            } else {
                col.switch("Allow notifications", s.on("forms.switch"))
                    .on_change(|s, checked| s.set("forms.switch", if checked { "1" } else { "0" }));
            }
        });
}
fn rating(ui: &mut Ui, s: &State) {
    use onbit_ui::forms::RatingStyle;
    let current = s.get("forms.rating").parse().unwrap_or(3);
    ui.flow().w(530).h(122).center().gap(14).children(|col| {
        for (label, key, style) in [
            ("Filled", "forms.rating", RatingStyle::Filled),
            ("Outline", "forms.rating", RatingStyle::Outline),
        ] {
            if s.on("setting.0") && style == RatingStyle::Outline {
                continue;
            }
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
                .clamp(0, if s.on("setting.1") { 200 } else { 100 });
            col.slot(540, 30, |ui, [x, y, w, h]| {
                ui.text([x, y, w - 80, h], "Volume", Style::Heading);
                if !s.on("setting.0") {
                    ui.text([x + w - 55, y, 55, h], format!("{level}%"), Style::Accent);
                }
            });
            col.slider(
                "Volume",
                "forms.slider",
                SliderRange::new(0, if s.on("setting.1") { 200 } else { 100 }, 50).unwrap(),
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
            ui.number_input_by(
                b.at(10, 49, b.rect()[2] - 20, 40),
                "forms.number",
                if s.on("setting.0") { 10 } else { 1 },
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
            col.slot(360, 40, |ui, bounds| {
                ui.stepper_by(
                    bounds,
                    s.get("forms.step").parse().unwrap_or(0),
                    "forms.step",
                    if s.on("setting.0") { 5 } else { 1 },
                )
            });
        });
}
fn select(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("alternate") { 220 } else { 300 })
        .h(198)
        .gap(6)
        .center()
        .children(|col| {
            col.text("Delivery frequency");
            col.dropdown(
                s,
                "forms.select",
                if s.on("setting.0") {
                    "Choose frequency"
                } else {
                    "Weekly"
                },
                &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")],
            );
            if s.on("setting.0") {
                col.button("Clear").on_click(|s| s.set("forms.select", ""));
            }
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
            col.searchable_dropdown(
                s,
                "forms.combo",
                if s.on("setting.0") {
                    &[("one", "Daily"), ("two", "Weekly")][..]
                } else {
                    &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")][..]
                },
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
        if !s.on("setting.0") {
            ui.button(
                bounds.at(16, 166, 168, 38),
                "Reset date",
                Action::new(|s| {
                    s.set("forms.calendar", "");
                    s.set("visible.month", "");
                }),
                Button::Plain,
            );
        }
        let r = bounds.at(232, 2, 328, 240);
        if s.on("alternate") {
            let month = s.get("visible.month").parse().unwrap_or(selected);
            ui.month_grid(
                r,
                month,
                selected,
                |s, date| s.set("visible.month", date.to_string()),
                |s, date| s.set("forms.calendar", date.to_string()),
            );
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
            ui.time_picker_by(
                b.at(10, 49, b.rect()[2] - 20, 40),
                "forms.time",
                if s.on("setting.0") { 15 } else { 1 },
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
            if !s.on("setting.0") {
                col.color_picker(
                    &[
                        ("7352A8", "Purple"),
                        ("AD520B", "Orange"),
                        ("007878", "Teal"),
                    ],
                    "forms.color",
                    current,
                );
            }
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
            if !s.on("setting.0") {
                col.slot(480, 40, |ui, bounds| {
                    ui.row(bounds).gap(10).children(|row| {
                        row.button("Apply").primary().on_click(|s| {
                            EditHistory::new("forms.history")
                                .commit(s, s.get("forms.lines").to_owned())
                        });
                        row.button("Undo").on_click(|s| shift_history(s, false));
                        row.button("Redo").on_click(|s| shift_history(s, true));
                    });
                });
            }
        });
}
fn form(ui: &mut Ui, s: &State) {
    ui.flow().w(380).h(126).center().gap(9).children(|col| {
        col.heading("Display name");
        col.slot(560, 40, |ui, bounds| {
            ui.row(bounds).gap(20).children(|row| {
                row.field("Enter a name", "forms.name").on_submit(submit);
                if !s.on("setting.0") {
                    row.button("Submit").primary().on_click(submit);
                }
            });
        });
        col.slot(560, 32, |ui, bounds| {
            ui.form_error(bounds, s.get("forms.error"))
        });
    });
}
fn setting(ui: &mut Ui, s: &State) {
    ui.flow().w(540).h(68).center().children(|col| {
        col.slot(540, 68, |ui, bounds| {
            ui.setting_row(
                bounds,
                "Notifications",
                if s.on("setting.0") {
                    ""
                } else {
                    "Choose when to receive alerts."
                },
            );
        });
    });
}
fn shift_history(s: &mut State, forward: bool) {
    let history = EditHistory::new("forms.history");
    history.shift(s, forward);
    s.set("forms.lines", history.current(s).to_owned());
}

fn submit(s: &mut State) {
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

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.radio" => &["Two choices"],
        "ui.switch" => &["Hide label"],
        "ui.rating" => &["Filled only"],
        "ui.number" => &["Step by 10"],
        "ui.stepper" => &["Step by 5"],
        "ui.combo" => &["Two choices"],
        "ui.calendar" => &["Hide reset"],
        "ui.time" => &["15 min steps"],
        "ui.form" => &["Enter to submit"],
        "ui.setting" => &["Hide description"],
        "ui.slider" => &["Hide value", "Extended range"],
        "ui.select" => &["Allow clear"],
        "ui.color" => &["Basic colors"],
        "ui.lines" => &["Hide history"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn submission_validates_name() {
        let mut state = State::default();
        submit(&mut state);
        assert_eq!(state.get("forms.error"), "Enter a name.");
        state.set("forms.name", "Ada");
        submit(&mut state);
        assert_eq!(state.status, "Submitted");
    }
    #[test]
    fn history_restores_saved_lines() {
        let mut state = State::default();
        let history = EditHistory::new("forms.history");
        history.commit(&mut state, "first".to_owned());
        history.commit(&mut state, "second".to_owned());
        shift_history(&mut state, false);
        assert_eq!(state.get("forms.lines"), "first");
        shift_history(&mut state, true);
        assert_eq!(state.get("forms.lines"), "second");
    }
}
