use onbit_ui::{
    Ui,
    forms::{Flow, NumberInput, Rating, RatingStyle, SettingRow, Stepper},
};

#[test]
fn stepper_uses_value_and_step_independently() {
    let mut ui = Ui::default();
    Stepper::new("guests")
        .value(17)
        .step(5)
        .show(&mut ui, [0, 0, 300, 40]);
    assert!(ui.items.iter().any(|item| item.text == "17"));
    assert!(ui.items.iter().any(|item| item.text == "+5"));
    assert!(ui.items.iter().any(|item| item.action == "guests:up"));
}

#[test]
fn number_input_uses_step_and_binding() {
    let mut ui = Ui::default();
    NumberInput::new("quantity")
        .step(10)
        .show(&mut ui, [0, 0, 300, 40]);
    assert!(ui.items.iter().any(|item| item.text == "+10"));
    assert!(ui.items.iter().any(|item| item.action == "quantity:up"));
}

#[test]
fn setting_row_uses_supplied_text() {
    let mut ui = Ui::default();
    SettingRow::new("Alerts")
        .description("Weekly digest")
        .show(&mut ui, [0, 0, 400, 68]);
    assert!(ui.items.iter().any(|item| item.text == "Alerts"));
    assert!(ui.items.iter().any(|item| item.text == "Weekly digest"));
}

#[test]
fn rating_and_flow_accept_independent_options() {
    let mut ui = Ui::default();
    Rating::new("score")
        .maximum(3)
        .current(2)
        .style(RatingStyle::Outline)
        .show(&mut ui, [0, 0, 350, 54]);
    assert!(
        ui.action_labels
            .iter()
            .any(|(_, label)| label == "2 of 3 stars, selected")
    );
    let mut ui = Ui::default();
    Flow::new(400, 200)
        .padding_x(20)
        .padding_y(10)
        .gap(15)
        .horizontal(true)
        .show(&mut ui, |row| {
            row.text("A");
            row.text("B");
        });
    let a = ui.items.iter().find(|item| item.text == "A").unwrap();
    let b = ui.items.iter().find(|item| item.text == "B").unwrap();
    assert_eq!(a.rect[0], 20);
    assert_eq!(a.rect[1], 10);
    assert!(b.rect[1] > a.rect[1]);
}

#[test]
fn combo_filters_and_limits_choices() {
    use onbit_ui::{
        State,
        forms::{ComboBox, SearchMatch},
    };
    let choices = [("a", "Apple"), ("b", "Pineapple"), ("c", "Apricot")];
    let mut state = State::default();
    state.set("fruit.open", "1");
    state.set("fruit", "app");
    let mut ui = Ui::default();
    ui.flow().children(|layout| {
        ComboBox::new("fruit", &choices)
            .limit(2)
            .search_match(SearchMatch::StartsWith)
            .show(layout, &state)
    });
    assert!(ui.items.iter().any(|item| item.text == "Apple"));
    assert!(!ui.items.iter().any(|item| item.text == "Pineapple"));
    let mut ui = Ui::default();
    ui.flow().children(|layout| {
        ComboBox::new("fruit", &choices)
            .limit(2)
            .search_match(SearchMatch::Contains)
            .show(layout, &state)
    });
    assert!(ui.items.iter().any(|item| item.text == "Pineapple"));
    assert!(!ui.items.iter().any(|item| item.text == "Apricot"));
}

#[test]
fn calendar_reset_clears_both_bindings() {
    use onbit_ui::{
        State,
        forms::{Calendar, Date},
    };
    let mut ui = Ui::default();
    Calendar::new("Date", "date", Date::new(2026, 12, 20).unwrap()).reset_button(
        &mut ui,
        [0, 0, 160, 40],
        "Reset",
        Some("month"),
    );
    let mut state = State::default();
    state.set("date", "2026-01-01");
    state.set("month", "2026-01-01");
    ui.items
        .iter()
        .find(|item| item.text == "Reset")
        .unwrap()
        .handler
        .run(&mut state);
    assert_eq!(state.get("date"), "");
    assert_eq!(state.get("month"), "");
}

#[test]
fn stepper_clamps_interactive_changes_to_range() {
    use onbit_ui::State;
    let mut ui = Ui::default();
    Stepper::new("guests")
        .value(9)
        .step(5)
        .range(0, 10)
        .show(&mut ui, [0, 0, 300, 40]);
    let mut state = State::default();
    state.set("guests", "9");
    ui.items
        .iter()
        .find(|item| item.action == "guests:up")
        .unwrap()
        .handler
        .run(&mut state);
    assert_eq!(state.get("guests"), "10");
    state.set("guests", "1");
    ui.items
        .iter()
        .find(|item| item.action == "guests:down")
        .unwrap()
        .handler
        .run(&mut state);
    assert_eq!(state.get("guests"), "0");
}
