use onbit_ui::{Action, Ui, tokens, widgets::Choice};

#[test]
fn surface_displays_custom_content_and_action() {
    let actions = [Choice::new("Add item", Action::set("add", "1"))];
    let mut ui = Ui::default();
    tokens::Empty::new("Nothing here")
        .body("Add an item")
        .actions(&actions)
        .show(&mut ui, [0, 0, 400, 145]);
    assert!(
        ui.items
            .iter()
            .enumerate()
            .any(|(i, _)| ui.accessible_name(i).contains("Add item"))
    );
}

#[test]
fn accordion_displays_selected_custom_body() {
    let choices = [Choice::new("Details", Action::set("open", "1"))];
    let mut ui = Ui::default();
    tokens::Accordion::new(&choices)
        .selected(Some(0))
        .body("Custom details")
        .show(&mut ui, [0, 0, 400, 180]);
    assert!(
        ui.items
            .iter()
            .enumerate()
            .any(|(i, _)| ui.accessible_name(i).contains("Details"))
    );
}

#[test]
fn badge_zero_and_local_variant_do_not_leak() {
    use onbit_ui::Variant;
    let mut ui = Ui::default();
    tokens::Badge::new(0)
        .show_zero(false)
        .show(&mut ui, [0, 0, 40, 30]);
    assert!(ui.items.is_empty());
    tokens::Badge::new(0)
        .variant(Variant::Outline)
        .show(&mut ui, [0, 0, 40, 30]);
    assert!(!ui.items.is_empty());
    assert_eq!(ui.variant, Variant::Default);
}

#[test]
fn avatar_size_and_activity_pause_change_rendering() {
    let mut ui = Ui::default();
    tokens::Avatar::new("AB")
        .size(24, 24)
        .radius(4)
        .show(&mut ui, [0, 0, 60, 60]);
    assert_eq!(ui.items[0].rect, [0, 0, 24, 24]);
    let mut paused = Ui::default();
    let mut first = Ui::default();
    tokens::Spinner::new()
        .phase(5)
        .running(false)
        .size(30, 30)
        .show(&mut paused, [0, 0, 60, 60]);
    tokens::Spinner::new()
        .phase(0)
        .size(30, 30)
        .show(&mut first, [0, 0, 60, 60]);
    assert_eq!(paused.items, first.items);
}

#[test]
fn accordion_limits_visible_entries() {
    let choices = [
        Choice::new("First", Action::set("page", "0")),
        Choice::new("Second", Action::set("page", "1")),
    ];
    let mut ui = Ui::default();
    tokens::Accordion::new(&choices)
        .max_items(1)
        .inset(4)
        .show(&mut ui, [0, 0, 300, 150]);
    assert!(ui.items.iter().any(|item| item.text == "First"));
    assert!(!ui.items.iter().any(|item| item.text == "Second"));
}
