fn radio(ui: &mut Ui, s: &State) {
    let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let choices = if s.on("setting.0") { &all[..2] } else { &all[..] };
    let current = match s.get("forms.radio") { "" => "one", v => v };
    ui.flow().children(|col| {
        col.radio_group(choices, "forms.radio", current);
    });
}

fn radio_alt(ui: &mut Ui, s: &State) {
    let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let choices = if s.on("setting.0") { &all[..2] } else { &all[..] };
    let current = match s.get("forms.radio") { "" => "one", v => v };
    ui.flow().children(|col| {
        col.radio_group_vertical(choices, "forms.radio", current);
    });
}

fn switch(ui: &mut Ui, s: &State) {
    ui.flow().w(if s.on("setting.0") { 72 } else { 300 }).children(|col| {
        col.switch("Allow notifications", s.on("forms.switch"))
            .on_change(|s, checked| s.set("forms.switch", if checked { "1" } else { "0" }));
    });
}

fn switch_alt(ui: &mut Ui, s: &State) {
    ui.flow().w(if s.on("setting.0") { 72 } else { 300 }).children(|col| {
        col.switch_label_first("Allow notifications", s.on("forms.switch"))
            .on_change(|s, checked| s.set("forms.switch", if checked { "1" } else { "0" }));
    });
}

fn rating(ui: &mut Ui, s: &State) {
    let current = s.get("forms.rating").parse().unwrap_or(3);
    ui.rating_with_style([0, 0, 350, 54], 5, "forms.rating", current, RatingStyle::Filled);
    if !s.on("setting.0") { ui.rating_with_style([0, 54, 350, 54], 5, "forms.rating", current, RatingStyle::Outline); }
}

fn slider(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(540, 300)).children(|col| {
        if !s.on("setting.0") { col.text(&format!("{}%", s.get("forms.slider").parse::<i32>().unwrap_or(50))); }
        col.slider("Volume", "forms.slider", SliderRange::new(0, if s.on("setting.1") { 200 } else { 100 }, 50).unwrap());
    });
}

fn number(ui: &mut Ui, s: &State) {
    let w = pick!(360, 246);
    ui.number_input_by([10, 49, w - 20, 40], "forms.number", if s.on("setting.0") { 10 } else { 1 });
}

fn stepper(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(360, 220)).children(|col| {
        col.slot(360, 40, |ui, bounds| ui.stepper_by(bounds, s.get("forms.step").parse().unwrap_or(0), "forms.step", if s.on("setting.0") { 5 } else { 1 }));
    });
}

fn select(ui: &mut Ui, s: &State) {
    let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    ui.flow().col().w(pick!(300, 220)).h(198).gap(6).center().children(|col| {
        col.text("Delivery frequency");
        if s.on("setting.0") {
            col.clearable_dropdown(s, "forms.select", "Choose frequency", choices, "Clear");
        } else {
            col.dropdown(s, "forms.select", "Weekly", choices);
        }
    });
}

fn combo(ui: &mut Ui, s: &State) {
    let all = [("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let choices = if s.on("setting.0") { &all[..2] } else { &all[..] };
    ui.flow().w(pick!(340, 240)).h(198).gap(6).center().children(|col| {
        col.searchable_dropdown(s, "forms.combo", choices);
    });
}

fn calendar(ui: &mut Ui, s: &State) {
    let fallback = Date::new(2026, 12, 20).unwrap();
    let selected = s.get("forms.calendar").parse().unwrap_or(fallback);
    ui.calendar([0, 0, 328, 240], "Calendar", "forms.calendar", selected);
    if !s.on("setting.0") { ui.button([0, 245, 168, 38], "Reset date", Action::new(|s| { s.set("forms.calendar", ""); s.set("visible.month", ""); }), Button::Plain); }
}

fn calendar_alt(ui: &mut Ui, s: &State) {
    let fallback = Date::new(2026, 12, 20).unwrap();
    let selected = s.get("forms.calendar").parse().unwrap_or(fallback);
    let month = s.get("visible.month").parse().unwrap_or(selected);
    ui.month_grid([0, 0, 328, 240], month, selected, |s, date| s.set("visible.month", date.to_string()), |s, date| s.set("forms.calendar", date.to_string()));
    if !s.on("setting.0") { ui.button([0, 245, 168, 38], "Reset date", Action::new(|s| { s.set("forms.calendar", ""); s.set("visible.month", ""); }), Button::Plain); }
}

fn time(ui: &mut Ui, s: &State) {
    let w = pick!(420, 316);
    ui.time_picker_by([10, 49, w - 20, 40], "forms.time", if s.on("setting.0") { 15 } else { 1 });
}

fn color(ui: &mut Ui, s: &State) {
    let current = match s.get("forms.color") { "" => "0078D4", v => v };
    ui.flow().w(pick!(560, 414)).children(|col| {
        col.color_picker(&[("0078D4", "Blue"), ("008050", "Green"), ("BA2048", "Red")], "forms.color", current);
        if !s.on("setting.0") { col.color_picker(&[("7352A8", "Purple"), ("AD520B", "Orange"), ("007878", "Teal")], "forms.color", current); }
    });
}

fn lines(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(580, 480)).children(|col| {
        col.text_area("Notes", "forms.lines");
        if !s.on("setting.0") { col.button("Apply").primary().on_click(|s| onbit_ui::forms::EditHistory::new("forms.history").commit(s, s.get("forms.lines").to_owned()));
        col.button("Undo").on_click(|s| { let h = onbit_ui::forms::EditHistory::new("forms.history"); h.shift(s, false); s.set("forms.lines", h.current(s).to_owned()); });
        col.button("Redo").on_click(|s| { let h = onbit_ui::forms::EditHistory::new("forms.history"); h.shift(s, true); s.set("forms.lines", h.current(s).to_owned()); }); }
    });
}

fn form(ui: &mut Ui, s: &State) {
    ui.flow().children(|col| {
        col.field("Enter a name", "forms.name").on_submit(|s| { let error = if s.get("forms.name").trim().is_empty() { "Enter a name." } else { "" }; s.set("forms.error", error); if error.is_empty() { s.status = "Submitted".into(); } });
        if !s.on("setting.0") { col.button("Submit").primary().on_click(|s| { let error = if s.get("forms.name").trim().is_empty() { "Enter a name." } else { "" }; s.set("forms.error", error); if error.is_empty() { s.status = "Submitted".into(); } }); }
        col.slot(560, 32, |ui, bounds| ui.form_error(bounds, s.get("forms.error")));
    });
}

fn setting(ui: &mut Ui, s: &State) {
    ui.setting_row([0, 0, 540, 68], "Notifications", if s.on("setting.0") { "" } else { "Choose when to receive alerts." });
}

fn column(ui: &mut Ui, s: &State) {
    ui.flow().col().w(400).h(232).py(16).px(if s.on("setting.0") { 32 } else { 16 }).gap(pick!(12, 4)).children(|col| {
        col.heading("Profile");
        col.body("Update your display name.");
        col.field("Display name", "layout.name");
        col.button("Save").primary().action(Action::status("Saved"));
    });
}

fn row(ui: &mut Ui, s: &State) {
    ui.flow().row().w(540).h(155).py(16).px(if s.on("setting.0") { 32 } else { 16 }).gap(pick!(12, 4)).children(|row| {
        row.button("Back").action(Action::status("One"));
        row.button("Save draft").action(Action::status("Two"));
        row.button("Continue").primary().action(Action::status("Three"));
        row.button("Cancel").action(Action::status("Four"));
    });
}
