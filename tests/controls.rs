use onbit_ui::{controls::*, forms::TextArea, widgets::Line, *};
#[test]
fn labeled_controls_preserve_secure_semantics() {
    let mut ui = Ui::default();
    ui.flow().children(|col| {
        TextInput::new()
            .show_label(false)
            .height(32)
            .show(col, "Name", "Name here", "name");
        PasswordInput::new()
            .show_label(true)
            .height(36)
            .show(col, "Password", "Secret", "pass");
        Checkbox::new()
            .checked(true)
            .height(30)
            .show(col, "Remember");
        Progress::new()
            .show_label(false)
            .maximum(8.)
            .show(col, "", 6.);
    });
    assert!(matches!(ui.items[0].kind, Kind::Field(false)));
    assert_eq!(ui.items[0].rect[3], 32);
    assert_eq!(ui.items[1].text, "Password");
    assert!(matches!(ui.items[2].kind, Kind::Field(true)));
    assert_eq!(ui.items[2].rect[3], 36);
    assert!(matches!(ui.items[3].kind, Kind::Check(true)));
    assert!(matches!(ui.items[4].kind, Kind::Progress(0.75)));
}

#[test]
fn code_and_divider_options_compose() {
    let mut ui = Ui::default();
    CodeBlock::new().first_line(99).diff_marks(false).show(
        &mut ui,
        [0, 0, 300, 40],
        &[(Line::Added, "value")],
    );
    assert_eq!(ui.items[0].text.trim(), "99 value");
    Separator::new()
        .vertical(true)
        .inset(5)
        .show(&mut ui, [10, 40, 1, 90]);
    assert_eq!(ui.items[1].rect, [10, 45, 1, 80]);
    DescriptionList::new()
        .label_percent(40)
        .dividers(false)
        .show(&mut ui, [0, 150, 300, 36], &[("Key", "Value")]);
    assert_eq!(ui.items.len(), 4);
    assert_eq!(ui.items[3].rect[0], 120);
}
#[test]
fn history_works_without_gallery_state() {
    let mut ui = Ui::default();
    ui.flow().children(|col| {
        TextArea::new("Body", "body")
            .size(380, 118)
            .history(Some("edits"))
            .history_labels(["Store", "Back", "Forward"])
            .show(col)
    });
    let mut state = State::default();
    let click = |s: &mut State, label: &str| {
        ui.items
            .iter()
            .find(|it| it.text == label)
            .unwrap()
            .handler
            .run(s)
    };
    for v in ["A", "B"] {
        state.set("body", v);
        click(&mut state, "Store");
    }
    click(&mut state, "Back");
    assert_eq!(state.get("body"), "A");
    click(&mut state, "Forward");
    assert_eq!(state.get("body"), "B");
}

#[test]
fn native_surface_insets_and_collapses_without_leaving_the_view() {
    let show = |inset, rect| {
        let mut ui = Ui::default();
        NativeSurface::new()
            .inset(inset)
            .show(&mut ui, rect, "area");
        assert!(matches!(&ui.items[0].kind, Kind::NativeSurface(name) if name == "area"));
        ui.items[0].rect
    };
    assert_eq!(show(0, [10, 20, 200, 100]), [10, 20, 200, 100]);
    assert_eq!(show(8, [10, 20, 200, 100]), [18, 28, 184, 84]);
    assert_eq!(show(60, [10, 20, 200, 100])[3], 0);
}

#[test]
fn a_cursor_area_and_a_surface_declare_their_shape() {
    let mut ui = Ui::default();
    controls::NativeSurface::new()
        .inset(10)
        .cursor(Some(Cursor::Hidden))
        .show(&mut ui, [0, 0, 100, 100], "screen");
    controls::CursorArea::new().show(&mut ui, [200, 0, 50, 50]);
    assert_eq!(ui.cursor_at(5, 5), None);
    assert_eq!(ui.cursor_at(10, 10), Some(Cursor::Hidden));
    assert_eq!(ui.cursor_at(210, 10), Some(Cursor::Pointer));
}

#[test]
fn a_dialog_button_carries_its_request() {
    let mut ui = Ui::default();
    ui.flow().children(|col| {
        controls::FilePicker::new().dialog(col, "Folder", FileDialog::folder());
    });
    let event = ui.items[0].event();
    assert_eq!(event.get::<FileDialog>(), Some(&FileDialog::folder()));
}

#[test]
fn a_scroll_area_keeps_space_for_its_bar() {
    let show = |axes, gutter| {
        let mut ui = Ui::default();
        let mut inner = [0; 4];
        controls::ScrollArea::new().axes(axes).gutter(gutter).show(
            &mut ui,
            [10, 20, 200, 100],
            "list",
            [900, 700],
            |ui, rect| {
                inner = rect;
                ui.text(rect, "Row", Style::Body);
            },
        );
        assert_eq!(ui.scroll_of(0), Some(0));
        assert_eq!(ui.scrolls[0].rect, [10, 20, 200, 100]);
        inner
    };
    assert_eq!(show(ScrollAxes::Vertical, 18), [10, 20, 182, 700]);
    assert_eq!(show(ScrollAxes::Horizontal, 18), [10, 20, 900, 82]);
    assert_eq!(show(ScrollAxes::Both, 18), [10, 20, 900, 700]);
    assert_eq!(show(ScrollAxes::Vertical, 500)[2], 0);
}
