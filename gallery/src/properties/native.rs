fn scroll(ui: &mut Ui, s: &State) {
    let axes = pick!(ScrollAxes::Vertical, ScrollAxes::Horizontal);
    let across = axes == ScrollAxes::Horizontal;
    let height = if s.on("setting.0") { 144 } else { 184 };
    let last = Action::message(ScrollRequest::item("tasks", "done-12")).id("show-last");
    let tips = s.on("setting.2");
    let tip = |text: &'static str| if tips { text } else { "" };
    ui.tooltip(tip("Scroll to the last task"), |ui| {
        ui.button([404, 0, 76, 32], "Last", last, Button::Normal);
    });
    let name = FocusRequest::new("scroll.task.12").select_all();
    let edit = Action::message(name).id("focus-last");
    ui.tooltip(tip("Scroll to the last name and select it"), |ui| {
        ui.button([316, 0, 80, 32], "Focus 12", edit, Button::Normal);
    });
    let content = if across { [12 * 192 - 8, 0] } else { [0, 12 * 48 - 8] };
    controls::ScrollArea::new()
        .axes(axes)
        .gutter(if s.on("setting.1") { 32 } else { 18 })
        .show(ui, [0, 44, 480, height], "tasks", content, |ui, [x, y, w, h]| {
            for i in 0..12 {
                let rect = if across { [x + i * 192, y, 184, h] } else { [x, y + i * 48, w, 40] };
                task(ui, rect, across, i + 1, tips);
            }
        });
}

fn native(ui: &mut Ui, s: &State) {
    let (w, h) = (pick!(480, 320), pick!(180, 120));
    // The application moves the sun of the view named "moving".
    let name = if s.on("setting.2") {
        "moving"
    } else {
        "landscape"
    };
    controls::NativeSurface::new()
        .inset(if s.on("setting.0") { 8 } else { 0 })
        .cursor(Some(Cursor::Crosshair))
        .role(SurfaceRole::Image)
        .label("Morning landscape".into())
        .value(if s.on("setting.2") {
            "The sun is moving".into()
        } else {
            "The sun is still".into()
        })
        .show(ui, [0, 0, w, h], name);
    let shade = Gradient::new(90).stop(0., 0x111827).stop_alpha(1., 0x111827, 0.2);
    ui.panel([16, 16, 120, 24], Fill::Gradient(shade), 12);
    let title = if s.on("setting.1") { 0 } else { 136 };
    ui.panel([16, h - 72, title + 96, 56], Fill::Card, 8);
    if title > 0 {
        ui.text([28, h - 60, 124, 32], "Morning hills", Style::Heading);
    }
    let button = [title + 28, h - 60, 72, 32];
    ui.tooltip("Keep this picture", |ui| {
        ui.button(button, "Like", Action::status("Liked"), Button::Normal);
    });
}
