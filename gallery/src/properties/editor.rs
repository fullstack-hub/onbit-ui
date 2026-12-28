fn text_input(ui: &mut Ui, s: &State) {
    let spec = Editor {
        size: if s.on("setting.0") { 24 } else { 17 },
        show_area: !s.on("setting.1"),
        raw: s.on("setting.2"),
    };
    let line = [0, 0, 440, 36];
    // The window returns this from Application::ime_cursor_area.
    let area = caret_area(line, "Onbit ", 6, "한", 0..3, spec.size);
    draw_line(ui, line, "Onbit ", 6, "한", 0..3, 0..0, spec.size);
    if spec.show_area {
        draw_area(ui, area);
    }
    let open = Action::message(spec).id("open-editor");
    ui.button([0, 72, 140, 40], "Open editor", open, Button::Primary);
    if spec.raw {
        ui.text([156, 72, 284, 40], "Shows keys as pressed", Style::Muted);
    }
}
