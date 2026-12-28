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
        if s.on("setting.2") {
            let option = Look::new().fill(Fill::Card).border(Fill::Outline);
            let chosen = option.fill(Fill::Blue).ink(Style::OnPrimary);
            col.segments(SegmentLook { option, chosen }, |col| {
                onbit_ui::forms::RadioGroup::new("forms.radio", choices)
                    .current(current)
                    .vertical(false)
                    .show(col);
            });
        } else {
            onbit_ui::forms::RadioGroup::new("forms.radio", choices)
                .current(current)
                .vertical(false)
                .show(col);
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
        if s.on("setting.2") {
            let option = Look::new().fill(Fill::Card).border(Fill::Outline);
            let chosen = option.fill(Fill::Blue).ink(Style::OnPrimary);
            col.segments(SegmentLook { option, chosen }, |col| {
                onbit_ui::forms::RadioGroup::new("forms.radio", choices)
                    .current(current)
                    .vertical(true)
                    .show(col);
            });
        } else {
            onbit_ui::forms::RadioGroup::new("forms.radio", choices)
                .current(current)
                .vertical(true)
                .show(col);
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
    let look = Look::new()
        .fill(Fill::Card)
        .border(Fill::Outline)
        .hovered(Shade::new().fill(Fill::Tint).border(Fill::Blue))
        .focused(Shade::new().border(Fill::Blue))
        .radius(if s.on("setting.0") { 3 } else { 10 });
    let picker = PickerLook {
        trigger: look,
        list: look,
        chosen: Look::new().fill(Fill::Selected),
        shadow: (!s.on("setting.1")).then(Shadow::default),
        max_height: Some(212),
        ..PickerLook::default()
    };
    ui.flow().children(|col| {
        col.button("View history").look(look);
        col.look(look, |col| {
            onbit_ui::forms::TextArea::new("Notes", "look.notes")
                .placeholder("What changed in this copy?")
                .show(col);
        });
        col.picker_look(picker, |col| {
            onbit_ui::forms::Select::new("look.city", &[("oslo", "Oslo"), ("seoul", "Seoul")])
                .initial("Seoul")
                .show(col, s);
        });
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
            .description(if s.on("setting.2") { "Uses mobile data" } else { "" })
            .enabled(enabled)
            .show(col)
            .on_change(|s, checked| s.set("states.sync", if checked { "1" } else { "0" }));
    });
    });
    row.slot(220, 236, |ui, r| {
 ui.column(r).px(0).py(0).gap(8).children(|col| {
        onbit_ui::forms::Select::new("states.zone", &[("kr", "Seoul"), ("jp", "Tokyo"), ("fr", "Paris")])
            .initial("Seoul")
            .groups(if s.on("setting.1") { &[("kr", "Asia"), ("fr", "Europe")] } else { &[] })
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
        onbit_ui::forms::ComboBox::new("states.combo", &[("one", "Daily"), ("two", "Weekly")])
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
        .w(if s.on("setting.0") { 72 } else { 300 })
        .children(|col| {
            onbit_ui::forms::Switch::new("Allow notifications")
                .checked(s.on("forms.switch"))
                .label_first(false)
                .show(col)
                .on_change(|s, checked| {
                    s.set("forms.switch", if checked { "1" } else { "0" })
                });
            if s.on("setting.1") {
                col.text("App accent");
            }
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
            if s.on("setting.1") {
                col.text("App accent");
            }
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
    let long = &[("one", "Daily"), ("two", "Once on the first working day")];
    ui.flow()
        .col()
        .w(if s.on("setting.1") { 140 } else { pick!(300, 220) })
        .h(198)
        .gap(6)
        .center()
        .children(|col| {
            col.text("Delivery frequency");
            if s.on("setting.1") {
                // The list grows to its longest label, the trigger stays.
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
        // Escape, the arrows and Backspace in an empty field reach
        // Application::field_key.
        let field = if keys { field.field_events() } else { field };
        let field = field.read_only(s.on("setting.2"));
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
