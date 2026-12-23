fn radio(ui: &mut Ui, s: &State) {
    let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let choices = if s.on("setting.0") {
        &all[..2]
    } else {
        &all[..]
    };
    let current = match s.get("forms.radio") {
        "" => "one",
        v => v,
    };
    ui.flow().children(|col| {
        onbit_ui::forms::RadioGroup::new("forms.radio", choices)
            .current(current)
            .vertical(false)
            .show(col);
    });
}

fn radio_alt(ui: &mut Ui, s: &State) {
    let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let choices = if s.on("setting.0") {
        &all[..2]
    } else {
        &all[..]
    };
    let current = match s.get("forms.radio") {
        "" => "one",
        v => v,
    };
    ui.flow().children(|col| {
        onbit_ui::forms::RadioGroup::new("forms.radio", choices)
            .current(current)
            .vertical(true)
            .show(col);
    });
}

fn switch(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("setting.0") { 72 } else { 300 })
        .children(|col| {
            onbit_ui::forms::Switch::new("Allow notifications")
                .checked(s.on("forms.switch"))
                .label_first(false)
                .show(col)
                .on_change(|s, checked| {
                    s.set("forms.switch", if checked { "1" } else { "0" })
                });
        });
}

fn switch_alt(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("setting.0") { 72 } else { 300 })
        .children(|col| {
            onbit_ui::forms::Switch::new("Allow notifications")
                .checked(s.on("forms.switch"))
                .label_first(true)
                .show(col)
                .on_change(|s, checked| {
                    s.set("forms.switch", if checked { "1" } else { "0" })
                });
        });
}

fn rating(ui: &mut Ui, s: &State) {
    let current = s.get("forms.rating").parse().unwrap_or(3);
    onbit_ui::forms::Rating::new("forms.rating")
        .maximum(5)
        .current(current)
        .style(RatingStyle::Filled)
        .show(ui, [0, 0, 350, 54]);
    if !s.on("setting.0") {
        onbit_ui::forms::Rating::new("forms.rating")
            .maximum(5)
            .current(current)
            .style(RatingStyle::Outline)
            .show(ui, [0, 54, 350, 54]);
    }
}

fn slider(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(540, 300)).children(|col| {
        onbit_ui::forms::Slider::new(
            "Volume",
            "forms.slider",
            SliderRange::new(0, if s.on("setting.1") { 200 } else { 100 }, 50)
                .unwrap(),
        )
        .show_value(!s.on("setting.0"))
        .suffix("%")
        .show_labeled(col, s);
    });
}

fn number(ui: &mut Ui, s: &State) {
    let w = pick!(360, 246);
    onbit_ui::forms::NumberInput::new("forms.number")
        .step(if s.on("setting.0") { 10 } else { 1 })
        .width(w - 20)
        .show(ui, [10, 49, w - 20, 40]);
}

fn stepper(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(360, 220)).children(|col| {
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
    let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    ui.flow()
        .col()
        .w(pick!(300, 220))
        .h(198)
        .gap(6)
        .center()
        .children(|col| {
            col.text("Delivery frequency");
            if s.on("setting.0") {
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
    let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    ui.flow()
        .w(pick!(340, 240))
        .h(198)
        .gap(6)
        .center()
        .children(|col| {
            onbit_ui::forms::ComboBox::new("forms.combo", &all)
                .limit(if s.on("setting.0") { 2 } else { 3 })
                .search_match(if s.on("setting.1") {
                    onbit_ui::forms::SearchMatch::StartsWith
                } else {
                    onbit_ui::forms::SearchMatch::Contains
                })
                .show(col, s);
        });
}

fn calendar(ui: &mut Ui, s: &State) {
    let fallback = Date::new(2026, 12, 20).unwrap();
    let selected = s.get("forms.calendar").parse().unwrap_or(fallback);
    onbit_ui::forms::Calendar::new("Calendar", "forms.calendar", selected)
        .show(ui, [0, 0, 328, 240]);
    if !s.on("setting.0") {
        onbit_ui::forms::Calendar::new("Calendar", "forms.calendar", selected)
            .reset_button(
                ui,
                [0, 245, 168, 38],
                "Reset date",
                Some("visible.month"),
            );
    }
}

fn calendar_alt(ui: &mut Ui, s: &State) {
    let fallback = Date::new(2026, 12, 20).unwrap();
    let selected = s.get("forms.calendar").parse().unwrap_or(fallback);
    let month = s.get("visible.month").parse().unwrap_or(selected);
    onbit_ui::forms::Calendar::new("Calendar", "forms.calendar", selected)
        .show_month(
            ui,
            [0, 0, 328, 240],
            month,
            |s, date| s.set("visible.month", date.to_string()),
            |s, date| s.set("forms.calendar", date.to_string()),
        );
    if !s.on("setting.0") {
        onbit_ui::forms::Calendar::new("Calendar", "forms.calendar", selected)
            .reset_button(
                ui,
                [0, 245, 168, 38],
                "Reset date",
                Some("visible.month"),
            );
    }
}

fn time(ui: &mut Ui, s: &State) {
    let w = pick!(420, 316);
    onbit_ui::forms::TimePicker::new("forms.time")
        .minutes(if s.on("setting.0") { 15 } else { 1 })
        .width(w - 20)
        .show(ui, [10, 49, w - 20, 40]);
}

fn color(ui: &mut Ui, s: &State) {
    let current = match s.get("forms.color") {
        "" => "0078D4",
        v => v,
    };
    ui.flow().w(pick!(560, 414)).children(|col| {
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
    ui.flow().w(pick!(580, 480)).children(|col| {
        onbit_ui::forms::TextArea::new("Notes", "forms.lines")
            .size(pick!(580, 480), if s.on("setting.1") { 110 } else { 150 })
            .history((!s.on("setting.0")).then_some("forms.history"))
            .history_labels(["Apply", "Undo", "Redo"])
            .edit_while_typing(s.on("setting.1"))
            .show(col);
        if s.on("setting.1") {
            col.text(&format!("Characters: {}", s.get("forms.lines").chars().count()));
        }
    });
}

fn form(ui: &mut Ui, s: &State) {
    let keys = s.on("setting.1");
    ui.flow().children(|col| {
        let field = onbit_ui::forms::Form::new("forms.name")
            .placeholder("Enter a name")
            .field(col);
        // Escape and the arrows reach Application::field_key.
        let field = if keys { field.field_events() } else { field };
        field.on_submit(|s| {
                let error = if s.get("forms.name").trim().is_empty() {
                    "Enter a name."
                } else {
                    ""
                };
                s.set("forms.error", error);
                if error.is_empty() {
                    s.status = "Submitted".into();
                }
            });
        if !s.on("setting.0") {
            col.button("Submit").primary().on_click(|s| {
                let error = if s.get("forms.name").trim().is_empty() {
                    "Enter a name."
                } else {
                    ""
                };
                s.set("forms.error", error);
                if error.is_empty() {
                    s.status = "Submitted".into();
                }
            });
        }
        col.slot(560, 32, |ui, bounds| {
            onbit_ui::forms::Form::new("forms.name")
                .error(s.get("forms.error"))
                .show_error(ui, bounds)
        });
        if keys {
            // Draw it from Application::native_surface. A press moves the
            // keyboard here from the field.
            col.slot(380, 90, |ui, bounds| {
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
    onbit_ui::forms::SettingRow::new("Notifications")
        .divider(true)
        .label_style(Style::Heading)
        .description(if s.on("setting.0") {
            ""
        } else {
            "Choose when to receive alerts."
        })
        .show(ui, [0, 0, 540, 68]);
}

fn column(ui: &mut Ui, s: &State) {
    onbit_ui::forms::Flow::new(400, 232)
        .padding_y(16)
        .padding_x(if s.on("setting.0") { 32 } else { 16 })
        .gap(pick!(12, 4))
        .show(ui, |col| {
            col.heading("Profile");
            col.body("Update your display name.");
            col.field("Display name", "layout.name");
            col.button("Save").primary().action(Action::status("Saved"));
        });
}

fn row(ui: &mut Ui, s: &State) {
    onbit_ui::forms::Flow::new(540, 155)
        .horizontal(true)
        .padding_y(16)
        .padding_x(if s.on("setting.0") { 32 } else { 16 })
        .gap(pick!(12, 4))
        .show(ui, |row| {
            row.button("Back").action(Action::status("One"));
            row.button("Save draft").action(Action::status("Two"));
            row.button("Continue")
                .primary()
                .action(Action::status("Three"));
            row.button("Cancel").action(Action::status("Four"));
        });
}
