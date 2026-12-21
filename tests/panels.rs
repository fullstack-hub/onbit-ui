use onbit_ui::{Action, Button, Ui, panels, widgets::Choice};

macro_rules! navigation_properties {
    ($($name:ident),+ $(,)?) => {$({
        let entries = [Choice::label("First"), Choice::label("Second"), Choice::label("Third")];
        let mut normal = Ui::default();
        panels::$name::new(&entries).show(&mut normal, [0, 0, 300, 120]);
        let mut limited = Ui::default();
        panels::$name::new(&entries).skip(1).limit(1).show(&mut limited, [0, 0, 300, 120]);
        assert!(limited.items.iter().any(|item| item.text == "Second"), stringify!($name));
        assert!(!limited.items.iter().any(|item| item.text == "First" || item.text == "Third"), stringify!($name));
        let mut inset = Ui::default();
        panels::$name::new(&entries).inset(20).show(&mut inset, [0, 0, 300, 120]);
        assert_ne!(normal.items, inset.items, "{} inset", stringify!($name));
    })+};
}

#[test]
fn navigation_limits_and_insets_are_independent() {
    navigation_properties!(Tabs, Toolbar, Sidebar, Breadcrumb, Menu, Command);
}

macro_rules! surface_properties {
    ($($name:ident),+ $(,)?) => {$({
        let mut full = Ui::default();
        panels::$name::new("Title").body("Description").show(&mut full, [0, 0, 400, 140]);
        assert!(full.items.iter().any(|item| item.text == "Title"), stringify!($name));
        assert!(full.items.iter().any(|item| item.text == "Description"), stringify!($name));
        let mut no_body = Ui::default();
        panels::$name::new("Title").body("Description").show_body(false).show(&mut no_body, [0, 0, 400, 140]);
        assert!(!no_body.items.iter().any(|item| item.text == "Description"), stringify!($name));
        assert!(no_body.items.iter().any(|item| item.text == "Title"), stringify!($name));
        let mut no_title = Ui::default();
        panels::$name::new("Title").body("Description").show_title(false).show(&mut no_title, [0, 0, 400, 140]);
        assert!(!no_title.items.iter().any(|item| item.text == "Title"), stringify!($name));
        assert!(no_title.items.iter().any(|item| item.text == "Description"), stringify!($name));
    })+};
}

#[test]
fn surface_title_and_body_visibility_are_independent() {
    surface_properties!(
        Alert,
        Sheet,
        Popover,
        HoverCard,
        Tooltip,
        Notification,
        Group
    );
}

#[test]
fn dialog_trigger_respects_label_and_style() {
    let mut ui = Ui::default();
    panels::Dialog::new("Confirm")
        .message("Proceed?")
        .confirm_label("Proceed")
        .cancel_label("Back")
        .trigger_style(Button::Danger)
        .show_trigger(&mut ui, [0, 0, 180, 40], "Delete", Action::set("open", "1"));
    assert!(
        ui.items.iter().any(|item| item.text == "Delete"
            && matches!(item.kind, onbit_ui::Kind::Btn(Button::Danger)))
    );
}

#[test]
fn alert_action_limit_keeps_description_and_first_action() {
    let actions = [
        Choice::new("Dismiss", Action::set("dismiss", "1")),
        Choice::new("Retry", Action::set("retry", "1")),
    ];
    let mut ui = Ui::default();
    panels::Alert::new("Warning")
        .body("Offline")
        .actions(&actions)
        .action_limit(1)
        .show(&mut ui, [0, 0, 500, 160]);
    assert!(ui.items.iter().any(|item| item.text == "Offline"));
    assert!(ui.items.iter().any(|item| item.text == "Dismiss"));
    assert!(!ui.items.iter().any(|item| item.text == "Retry"));
}

#[test]
fn sheet_width_and_offsets_change_geometry() {
    let mut wide = Ui::default();
    panels::Sheet::new("Title").show(&mut wide, [0, 0, 400, 140]);
    let mut narrow = Ui::default();
    panels::Sheet::new("Title")
        .width(300)
        .show(&mut narrow, [0, 0, 400, 140]);
    assert_ne!(wide.items[0].rect, narrow.items[0].rect);
    assert_eq!(narrow.items[0].rect[0] + narrow.items[0].rect[2], 400);
    for offset in [-20, 20] {
        let mut ui = Ui::default();
        panels::Popover::new("Title")
            .offset_x(offset)
            .show(&mut ui, [100, 0, 300, 140]);
        assert_eq!(ui.items[0].rect[0], 100 + offset);
        let mut ui = Ui::default();
        panels::Notification::new("Title")
            .offset_x(offset)
            .show(&mut ui, [100, 0, 300, 140]);
        assert_eq!(ui.items[0].rect[0], 100 + offset);
    }
}

#[test]
fn trigger_hover_and_style_are_independent() {
    macro_rules! check {
        ($name:ident) => {{
            let mut ui = Ui::default();
            panels::$name::new("Title")
                .trigger_style(Button::Primary)
                .hover_enabled(true, "open", Action::set("open", "0"))
                .show_trigger(&mut ui, [0, 0, 180, 40], "Open", Action::set("open", "1"));
            assert_eq!(ui.gestures.len(), 1);
            assert!(
                ui.items
                    .iter()
                    .any(|item| matches!(item.kind, onbit_ui::Kind::Btn(Button::Primary)))
            );
            let mut click_only = Ui::default();
            panels::$name::new("Title")
                .hover_enabled(false, "open", Action::set("open", "0"))
                .show_trigger(
                    &mut click_only,
                    [0, 0, 180, 40],
                    "Open",
                    Action::set("open", "1"),
                );
            assert!(click_only.gestures.is_empty());
        }};
    }
    check!(HoverCard);
    check!(Tooltip);
}

#[test]
fn command_search_icon_is_optional() {
    let mut with_icon = Ui::default();
    panels::Command::new(&[])
        .search_icon(true)
        .show_search_field(&mut with_icon, [0, 0, 300, 32], "Search", "query");
    let mut without_icon = Ui::default();
    panels::Command::new(&[])
        .search_icon(false)
        .show_search_field(&mut without_icon, [0, 0, 300, 32], "Search", "query");
    assert!(
        with_icon
            .items
            .iter()
            .any(|item| matches!(item.kind, onbit_ui::Kind::Icon(_, _)))
    );
    assert!(
        !without_icon
            .items
            .iter()
            .any(|item| matches!(item.kind, onbit_ui::Kind::Icon(_, _)))
    );
}

#[test]
fn styled_tabs_center_the_label_in_the_actual_selected_button() {
    use onbit_ui::Variant;
    let choices = [
        Choice::new("Overview", Action::set("tab", "0")),
        Choice::new("활동", Action::set("tab", "1")),
        Choice::new("Members", Action::set("tab", "2")),
    ];
    for count in [2, 3] {
        for inset in [0, 12] {
            let mut ui = Ui::default();
            ui.variant(Variant::Soft, |ui| {
                panels::Tabs::new(&choices)
                    .limit(count)
                    .inset(inset)
                    .selected(Some(1))
                    .show(ui, [0, 0, 495, 35]);
            });
            let second = ui
                .items
                .iter()
                .filter(|i| !i.action.is_empty())
                .nth(1)
                .unwrap();
            let text = ui.items.iter().find(|i| i.text == "활동").unwrap();
            assert!(text.centered);
            assert_eq!(text.rect, second.rect);
        }
    }
}
