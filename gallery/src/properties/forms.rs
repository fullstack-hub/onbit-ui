fn radio(ui: &mut Ui, s: &State) {
    let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let current = match s.get("forms.radio") { "" => "one", v => v };
    ui.flow().children(|col| {
        col.radio_group(choices, "forms.radio", current);
    });
}

fn radio_alt(ui: &mut Ui, s: &State) {
    let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let current = match s.get("forms.radio") { "" => "one", v => v };
    ui.flow().children(|col| {
        col.radio_group_vertical(choices, "forms.radio", current);
    });
}

fn switch(ui: &mut Ui, s: &State) {
    ui.flow().children(|col| {
        col.switch("Allow notifications", "forms.switch", s.on("forms.switch"));
    });
}

fn switch_alt(ui: &mut Ui, s: &State) {
    ui.flow().children(|col| {
        col.switch_label_first("Allow notifications", "forms.switch", s.on("forms.switch"));
    });
}

fn rating(ui: &mut Ui, s: &State) {
    let current = s.get("forms.rating").parse().unwrap_or(3);
    ui.rating_with_style([0, 0, 350, 54], 5, "forms.rating", current, RatingStyle::Filled);
    ui.rating_with_style([0, 54, 350, 54], 5, "forms.outline", current, RatingStyle::Outline);
}

fn slider(ui: &mut Ui, _: &State) {
    ui.flow().w(pick!(540, 300)).children(|col| {
        col.slider("Volume", "forms.slider", SliderRange::new(0, 100, 50).unwrap());
    });
}

fn number(ui: &mut Ui, _: &State) {
    let w = pick!(360, 246);
    ui.number_input([10, 49, w - 20, 40], "forms.number", "forms.number");
}

fn stepper(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(360, 220)).children(|col| {
        col.stepper(s.get("forms.step").parse().unwrap_or(0), "forms.step");
    });
}

fn select(ui: &mut Ui, s: &State) {
    let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let current = match s.get("forms.select") { "" => "Weekly", v => v };
    let open = s.on("forms.select.open");
    ui.flow().col().w(pick!(300, 220)).h(198).gap(6).center().children(|col| {
        col.text("Delivery frequency");
        col.select(current, open, "forms.select", choices);
    });
}

fn combo(ui: &mut Ui, s: &State) {
    let choices = &[("one", "Daily"), ("two", "Weekly"), ("three", "Monthly")];
    let query = s.get("forms.query");
    let open = s.on("forms.combo.open");
    ui.flow().w(pick!(340, 240)).h(198).gap(6).center().children(|col| {
        col.combobox("forms.query", "forms.combo", choices, query, open);
    });
}

fn calendar(ui: &mut Ui, s: &State) {
    let fallback = Date::new(2026, 12, 20).unwrap();
    let selected = s.get("forms.calendar").parse().unwrap_or(fallback);
    ui.calendar([0, 0, 328, 240], "Calendar", "forms.calendar", selected);
}

fn calendar_alt(ui: &mut Ui, s: &State) {
    let fallback = Date::new(2026, 12, 20).unwrap();
    let selected = s.get("forms.calendar").parse().unwrap_or(fallback);
    let month = s.get("visible.month").parse().unwrap_or(selected);
    ui.month_grid([0, 0, 328, 240], "calendar", month, selected);
}

fn time(ui: &mut Ui, _: &State) {
    let w = pick!(420, 316);
    ui.time_picker([10, 49, w - 20, 40], "forms.time", "forms.time");
}

fn color(ui: &mut Ui, s: &State) {
    let current = match s.get("forms.color") { "" => "0078D4", v => v };
    ui.flow().w(pick!(560, 414)).children(|col| {
        col.color_picker(&[("0078D4", "Blue"), ("008050", "Green"), ("BA2048", "Red")], "forms.color", current);
        col.color_picker(&[("7352A8", "Purple"), ("AD520B", "Orange"), ("007878", "Teal")], "forms.color", current);
    });
}

fn lines(ui: &mut Ui, _: &State) {
    ui.flow().w(pick!(580, 480)).children(|col| {
        col.text_area("Notes", "forms.lines");
        col.button("Apply", "forms.lines:apply").primary();
        col.button("Undo", "forms.lines:undo");
        col.button("Redo", "forms.lines:redo");
    });
}

fn form(ui: &mut Ui, s: &State) {
    ui.flow().children(|col| {
        col.field("Enter a name", "forms.name");
        col.button("Submit", "forms.submit").primary();
        col.slot(560, 32, |ui, bounds| ui.form_error(bounds, s.get("forms.error")));
    });
}

fn setting(ui: &mut Ui, _: &State) {
    ui.setting_row([0, 0, 540, 68], "Notifications", "Choose when to receive alerts.");
}

fn column(ui: &mut Ui, _: &State) {
    ui.flow().col().w(400).h(232).p(16).gap(pick!(12, 4)).children(|col| {
        col.heading("Profile");
        col.body("Update your display name.");
        col.field("Display name", "layout.name");
        col.button("Save", "show:Saved").primary();
    });
}

fn row(ui: &mut Ui, _: &State) {
    ui.flow().row().w(540).h(155).p(16).gap(pick!(12, 4)).children(|row| {
        row.button("Back", "show:One");
        row.button("Save draft", "show:Two");
        row.button("Continue", "show:Three").primary();
        row.button("Cancel", "show:Four");
    });
}
