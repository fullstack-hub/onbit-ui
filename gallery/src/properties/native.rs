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
        .show(ui, [0, 0, w, h], name);
    let shade = Gradient::new(90).stop(0., 0x111827).stop_alpha(1., 0x111827, 0.2);
    ui.panel([16, 16, 120, 24], Fill::Gradient(shade), 12);
    let title = if s.on("setting.1") { 0 } else { 136 };
    ui.panel([16, h - 72, title + 96, 56], Fill::Card, 8);
    if title > 0 {
        ui.text([28, h - 60, 124, 32], "Morning hills", Style::Heading);
    }
    let button = [title + 28, h - 60, 72, 32];
    ui.button(button, "Like", Action::status("Liked"), Button::Normal);
}
