use crate::Demo;
#[cfg(test)]
use onbit_ui::forms::EditHistory;
use onbit_ui::{
    forms::{Date, SliderRange},
    *,
};
const SOURCE: &str = include_str!("forms.rs");
pub const DEMOS: &[Demo] = &[
    demo!("ui.radio", "Radio Button", "Choose one option.", radio),
    demo!(
        "ui.look",
        "Control Look",
        "Choose colors, corners and shadows for native controls.",
        look
    ),
    demo!(
        "ui.states",
        "Control States",
        "Disable controls, group choices and describe them.",
        states
    ),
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
        .h(if s.on("alternate") { 212 } else { 118 } + if s.on("setting.1") { 30 } else { 0 })
        .center()
        .children(|col| {
            col.text("Send a summary");
            let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
            let choices = if s.on("setting.0") {
                &all[..2]
            } else {
                &all[..]
            };
            macro_rules! group {
                ($col:expr) => {
                    onbit_ui::forms::RadioGroup::new("forms.radio", choices)
                        .current(current)
                        .vertical(s.on("alternate"))
                        .show($col)
                };
            }
            if s.on("setting.2") {
                // Still radio buttons, with the keys and the roles of a group.
                let option = Look::new()
                    .fill(Fill::Card)
                    .border(Fill::Outline)
                    .hovered(Shade::new().fill(Fill::Tint))
                    .radius(8);
                let chosen = option.fill(Fill::Blue).ink(Style::OnPrimary);
                col.segments(SegmentLook { option, chosen }, |col| group!(col));
            } else {
                group!(col);
            }
            // A second group keeps its own choice.
            onbit_ui::forms::RadioGroup::new("forms.reply", &[("mail", "Email"), ("chat", "Chat")])
                .current(match s.get("forms.reply") {
                    "" => "mail",
                    reply => reply,
                })
                .vertical(false)
                .show(col);
            if s.on("setting.1") {
                col.text("Theme::with_colors sets the accent");
            }
        });
}
fn look(ui: &mut Ui, s: &State) {
    let radius = if s.on("setting.0") { 3 } else { 10 };
    let shadow = Shadow {
        opacity: if s.on("setting.1") { 0. } else { 0.28 },
        ..Shadow::default()
    };
    // The hovered and pressed fills follow from the usual one, and the system
    // draws its own focus ring.
    let main = Look::new()
        .fill(Fill::Blue)
        .ink(Style::OnPrimary)
        .radius(radius);
    let quiet = Look::new()
        .fill(Fill::Card)
        .border(Fill::Outline)
        .hovered(Shade::new().fill(Fill::Tint).border(Fill::Blue))
        .focused(Shade::new().border(Fill::Blue))
        .accent(Fill::Green, Fill::Card)
        .radius(radius);
    let row = ui.flow().row().w(720).h(224).px(0).py(0).gap(24).center();
    row.children(|row| {
        row.slot(224, 224, |ui, [x, y, w, h]| {
            ui.shadow(shadow, |ui| ui.panel([x, y, w, h], Fill::Card, radius + 4));
            let (left, width) = (x + 16, w - 32);
            ui.text([left, y + 12, width, 28], "Backups", Style::Heading);
            ui.text([left, y + 40, width, 22], "Copied last night", Style::Muted);
            ui.look(quiet, |ui| {
                let toggle = Action::new(|s| s.toggle("look.daily")).id("look-daily");
                let on = s.on("look.daily");
                ui.switch([left, y + 74, width, 32], "Every night", toggle, on);
                let keep = Action::new(|s| s.toggle("look.keep")).id("look-keep");
                let on = s.on("look.keep");
                ui.check([left, y + 106, width, 20], "Keep old copies", keep, on);
                let history = Action::status("History").id("look-history");
                let below = [left, y + h - 52, width, 36];
                ui.button(below, "View history", history, Button::Normal);
            });
            ui.look(main, |ui| {
                let copy = Action::status("Copied").id("look-copy");
                let above = [left, y + h - 96, width, 36];
                ui.button(above, "Back up now", copy, Button::Primary);
            });
        });
        row.slot(224, 224, |ui, [x, y, w, h]| {
            ui.look(quiet, |ui| {
                ui.field([x, y, w, 36], "Name", "look.name", false);
                ui.placeholder("What changed in this copy?", |ui| {
                    ui.text_area([x, y + 48, w, h - 48], "Notes", "look.notes")
                });
            });
        });
        row.slot(224, 224, |ui, area| {
            controls::ScrollArea::new().show(ui, area, "look.page", [0, 344], |ui, rect| {
                places(ui, s, rect, quiet, shadow);
            });
        });
    });
}
// The list is longer than the area with its button. It opens over the area,
// scrolls by itself and closes when the area scrolls.
fn places(ui: &mut Ui, s: &State, [x, y, w, _]: [i32; 4], look: Look, shadow: Shadow) {
    let cities = [
        "Amsterdam",
        "Athens",
        "Berlin",
        "Busan",
        "Chicago",
        "Dublin",
        "Geneva",
        "Helsinki",
        "Lisbon",
        "London",
        "Madrid",
        "Oslo",
        "Paris",
        "Seoul",
        "Tokyo",
        "Vienna",
    ];
    let cities = cities.map(|city| (city, city));
    for (index, name) in ["Desktop", "Documents", "Music", "Pictures", "Videos"]
        .into_iter()
        .enumerate()
    {
        // The picker takes the place of the second row.
        let top = y + (index as i32 + i32::from(index > 0)) * 56;
        ui.panel([x, top, w, 48], Fill::Tint, 8);
        ui.text([x + 12, top + 12, w - 24, 24], name, Style::Body);
    }
    let picker = PickerLook {
        trigger: look,
        list: look,
        option: Look::new().radius(6),
        chosen: Look::new().fill(Fill::Selected).radius(6),
        shadow: Some(shadow),
        max_height: Some(212),
    };
    let current = match s.get("look.city") {
        "" => "Seoul",
        city => city,
    };
    ui.picker_look(picker, |ui| {
        let open = s.on("look.city.open");
        ui.select([x, y + 62, w, 36], current, open, "look.city", &cities);
    });
}
fn states(ui: &mut Ui, s: &State) {
    let enabled = !s.on("setting.0");
    let layout = ui.flow().row().w(720).h(236).px(0).py(0).gap(20).center();
    layout.children(|row| {
        row.slot(240, 236, |ui, r| {
            ui.column(r).px(0).py(0).gap(8).children(|col| {
                col.button("Save changes")
                    .primary()
                    .enabled(enabled)
                    .on_click(|s| s.status = "Saved".into());
                onbit_ui::controls::TextInput::new()
                    .show_label(false)
                    .enabled(enabled)
                    .show(col, "Name", "Name", "states.name");
                onbit_ui::controls::PasswordInput::new()
                    .show_label(false)
                    .enabled(enabled)
                    .show(col, "Password", "Password", "states.secret");
                onbit_ui::forms::Switch::new("Sync")
                    .checked(s.on("states.sync"))
                    .description(if s.on("setting.2") {
                        "Uses mobile data"
                    } else {
                        ""
                    })
                    .enabled(enabled)
                    .show(col)
                    .on_change(|s, checked| s.set("states.sync", if checked { "1" } else { "0" }));
            });
        });
        row.slot(220, 236, |ui, r| {
            ui.column(r).px(0).py(0).gap(8).children(|col| {
                onbit_ui::forms::Select::new(
                    "states.zone",
                    &[("kr", "Seoul"), ("jp", "Tokyo"), ("fr", "Paris")],
                )
                .initial("Seoul")
                .groups(if s.on("setting.1") {
                    &[("kr", "Asia"), ("fr", "Europe")]
                } else {
                    &[]
                })
                .enabled(enabled)
                .show(col, s);
                // Added after the list, which still opens above them.
                col.button("Below the list")
                    .on_click(|s| s.status = "Below the list".into());
                onbit_ui::controls::Progress::new()
                    .show_label(false)
                    .accessibility_label(String::from("Upload progress"))
                    .show(col, "Upload progress", 60.);
            });
        });
        row.slot(220, 236, |ui, r| {
            ui.column(r).px(0).py(0).gap(8).children(|col| {
                onbit_ui::forms::ComboBox::new(
                    "states.combo",
                    &[("one", "Daily"), ("two", "Weekly")],
                )
                .enabled(enabled)
                .show(col, s);
                onbit_ui::forms::TextArea::new("Notes", "states.notes")
                    .size(220, 90)
                    .history(None)
                    .enabled(enabled)
                    .show(col);
            });
        });
    });
}
fn switch(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("setting.0") { 72 } else { 300 })
        .h(if s.on("setting.1") { 72 } else { 42 })
        .center()
        .children(|col| {
            if s.on("alternate") {
                onbit_ui::forms::Switch::new("Allow notifications")
                    .checked(s.on("forms.switch"))
                    .label_first(true)
                    .show(col)
                    .on_change(|s, checked| s.set("forms.switch", if checked { "1" } else { "0" }));
            } else {
                onbit_ui::forms::Switch::new("Allow notifications")
                    .checked(s.on("forms.switch"))
                    .label_first(false)
                    .show(col)
                    .on_change(|s, checked| s.set("forms.switch", if checked { "1" } else { "0" }));
            }
            if s.on("setting.1") {
                col.text("App accent");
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
                onbit_ui::forms::Rating::new(key)
                    .maximum(5)
                    .current(current)
                    .style(style)
                    .show(ui, [x + 100, y, 350, h]);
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
            onbit_ui::forms::Slider::new(
                "Volume",
                "forms.slider",
                SliderRange::new(0, if s.on("setting.1") { 200 } else { 100 }, 50).unwrap(),
            )
            .show_value(!s.on("setting.0"))
            .suffix("%")
            .show_labeled(col, s);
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
            onbit_ui::forms::NumberInput::new("forms.number")
                .step(if s.on("setting.0") { 10 } else { 1 })
                .width(b.rect()[2] - 20)
                .show(ui, b.at(10, 49, b.rect()[2] - 20, 40));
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
            col.text(if s.on("setting.1") {
                "Guests (0 to 10)"
            } else {
                "Guests"
            });
            col.slot(360, 40, |ui, bounds| {
                onbit_ui::forms::Stepper::new("forms.step")
                    .value(s.get("forms.step").parse().unwrap_or(0))
                    .step(if s.on("setting.0") { 5 } else { 1 })
                    .range(
                        if s.on("setting.1") { 0 } else { i64::MIN },
                        if s.on("setting.1") { 10 } else { i64::MAX },
                    )
                    .show(ui, bounds)
            });
        });
}
fn select(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(if s.on("setting.1") {
            140
        } else if s.on("alternate") {
            220
        } else {
            300
        })
        .h(198)
        .gap(6)
        .center()
        .children(|col| {
            col.text("Delivery frequency");
            let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
            if s.on("setting.1") {
                // The list grows to its longest label, the trigger stays.
                let long = &[("one", "Daily"), ("two", "Once on the first working day")];
                col.picker_look(PickerLook::default(), |col| {
                    onbit_ui::forms::Select::new("forms.select", long)
                        .initial("Daily")
                        .show(col, s);
                });
            } else if s.on("setting.0") {
                onbit_ui::forms::Select::new("forms.select", choices)
                    .initial("Choose frequency")
                    .clear_label(Some("Clear"))
                    .show(col, s);
            } else {
                onbit_ui::forms::Select::new("forms.select", choices)
                    .initial("Weekly")
                    .show(col, s);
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
            let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
            onbit_ui::forms::ComboBox::new("forms.combo", choices)
                .limit(if s.on("setting.0") { 2 } else { 3 })
                .search_match(if s.on("setting.1") {
                    onbit_ui::forms::SearchMatch::StartsWith
                } else {
                    onbit_ui::forms::SearchMatch::Contains
                })
                .show(col, s)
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
            onbit_ui::forms::Calendar::new("Calendar", "forms.calendar", selected).reset_button(
                ui,
                bounds.at(16, 166, 168, 38),
                "Reset date",
                Some("visible.month"),
            );
        }
        let r = bounds.at(232, 2, 328, 240);
        if s.on("alternate") {
            let month = s.get("visible.month").parse().unwrap_or(selected);
            onbit_ui::forms::Calendar::new("Calendar", "forms.calendar", selected).show_month(
                ui,
                r,
                month,
                |s, date| s.set("visible.month", date.to_string()),
                |s, date| s.set("forms.calendar", date.to_string()),
            );
        } else {
            onbit_ui::forms::Calendar::new("Calendar", "forms.calendar", selected).show(ui, r);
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
            onbit_ui::forms::TimePicker::new("forms.time")
                .minutes(if s.on("setting.0") { 15 } else { 1 })
                .width(b.rect()[2] - 20)
                .show(ui, b.at(10, 49, b.rect()[2] - 20, 40));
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
            onbit_ui::forms::ColorPicker::new(
                "forms.color",
                &[("0078D4", "Blue"), ("008050", "Green"), ("BA2048", "Red")],
            )
            .current(current)
            .show(col);
            if !s.on("setting.0") {
                onbit_ui::forms::ColorPicker::new(
                    "forms.color",
                    &[
                        ("7352A8", "Purple"),
                        ("AD520B", "Orange"),
                        ("007878", "Teal"),
                    ],
                )
                .current(current)
                .show(col);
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
            onbit_ui::forms::TextArea::new("Notes", "forms.lines")
                .size(
                    if s.on("alternate") { 480 } else { 580 },
                    if s.on("setting.1") { 110 } else { 150 },
                )
                .history((!s.on("setting.0")).then_some("forms.history"))
                .history_labels(["Apply", "Undo", "Redo"])
                .edit_while_typing(s.on("setting.1"))
                .show(col);
            if s.on("setting.1") {
                col.text(&format!(
                    "Characters: {}",
                    s.get("forms.lines").chars().count()
                ));
            }
        });
}

fn form(ui: &mut Ui, s: &State) {
    let keys = s.on("setting.1");
    let height = if keys { 240 } else { 126 };
    ui.flow().w(380).h(height).center().gap(9).children(|col| {
        col.heading("Display name");
        col.slot(560, 40, |ui, bounds| {
            ui.row(bounds).gap(20).children(|row| {
                let field = onbit_ui::forms::Form::new("forms.name")
                    .placeholder("Enter a name")
                    .field(row);
                // Escape, the arrows and Backspace in an empty field reach
                // Application::field_key.
                let field = if keys { field.field_events() } else { field };
                let field = field.read_only(s.on("setting.2"));
                field.on_submit(submit);
                if !s.on("setting.0") {
                    row.button("Submit").primary().on_click(submit);
                }
            });
        });
        col.slot(560, 32, |ui, bounds| {
            onbit_ui::forms::Form::new("forms.name")
                .error(s.get("forms.error"))
                .show_error(ui, bounds)
        });
        if keys {
            // Draw it from Application::native_surface. A press moves the
            // keyboard here from the field.
            col.slot(380, 56, |ui, bounds| {
                controls::NativeSurface::new()
                    .focusable(true)
                    .label("Picture that takes the keyboard".into())
                    .show(ui, bounds, "keys");
            });
            let request = Action::message(FocusRequest::new("keys")).id("focus-picture");
            col.button("Focus picture").action(request);
        }
    });
}
fn setting(ui: &mut Ui, s: &State) {
    ui.flow().w(540).h(68).center().children(|col| {
        col.slot(540, 68, |ui, bounds| {
            onbit_ui::forms::SettingRow::new("Notifications")
                .divider(true)
                .label_style(Style::Heading)
                .description(if s.on("setting.0") {
                    ""
                } else {
                    "Choose when to receive alerts."
                })
                .show(ui, bounds);
        });
    });
}
#[cfg(test)]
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
        "ui.radio" => &["Two choices", "App accent", "Segments"],
        "ui.switch" => &["Hide label", "App accent"],
        "ui.look" => &["Square corners", "Hide shadow"],
        "ui.states" => &["Disabled", "Groups", "Describe"],
        "ui.rating" => &["Filled only"],
        "ui.number" => &["Step by 10"],
        "ui.stepper" => &["Step by 5", "Limit 0 to 10"],
        "ui.combo" => &["Two choices", "Starts with"],
        "ui.calendar" => &["Hide reset"],
        "ui.time" => &["15 min steps"],
        "ui.form" => &["Enter to submit", "Keys and focus", "Read only"],
        "ui.setting" => &["Hide description"],
        "ui.slider" => &["Hide value", "Extended range"],
        "ui.select" => &["Allow clear", "Long choices"],
        "ui.color" => &["Basic colors"],
        "ui.lines" => &["Hide history", "Edit while typing"],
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
