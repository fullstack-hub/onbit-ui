fn tabs(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Overview", Action::set("surfaces.nav", "0")),
        Choice::new("Activity", Action::set("surfaces.nav", "1")),
        Choice::new("Members", Action::set("surfaces.nav", "2")),
    ];
    let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(if s.on("setting.0") { 1 } else { 2 });
    ui.navigation([0, 0, 495, 35], Navigation::Tabs, if s.on("setting.0") { &choices[..2] } else { &choices }, Some(selected));
}

fn toolbar(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("New document", Action::set("surfaces.nav", "0")),
        Choice::new("Duplicate", Action::set("surfaces.nav", "1")),
        Choice::new("Export", Action::set("surfaces.nav", "2")),
    ];
    ui.navigation([0, 0, 510, 38], Navigation::Toolbar, if s.on("setting.0") { &choices[..2] } else { &choices }, None);
}

fn sidebar(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Library", Action::set("surfaces.nav", "0")),
        Choice::new("Favorites", Action::set("surfaces.nav", "1")),
        Choice::new("Archive", Action::set("surfaces.nav", "2")),
    ];
    let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
    ui.navigation([0, 0, 161, 111], Navigation::Sidebar, if s.on("setting.0") { &choices[..2] } else { &choices }, Some(selected.min(if s.on("setting.0") { 1 } else { 2 })));
}

fn breadcrumb(ui: &mut Ui, s: &State) {
    let path = [
        Choice::new("Workspace", Action::set("surfaces.nav", "0")),
        Choice::new("Research", Action::set("surfaces.nav", "1")),
        Choice::new("Interview notes", Action::set("surfaces.nav", "2")),
    ];
    let depth = s.get("surfaces.nav").parse::<usize>().unwrap_or(2).min(2);
    ui.navigation([0, 0, 453, 38], Navigation::Breadcrumb, if s.on("setting.0") { &path[1..] } else { &path }, Some(if s.on("setting.0") { depth.saturating_sub(1) } else { depth }));
}

fn menu(ui: &mut Ui, s: &State) {
    let items = [
        Choice::new("List", Action::set("surfaces.nav", "0")),
        Choice::new("Grid", Action::set("surfaces.nav", "1")),
        Choice::new("Details", Action::set("surfaces.nav", "2")),
    ];
    let current = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(if s.on("setting.0") { 1 } else { 2 });
    ui.navigation([16, 53, 220, 120], Navigation::Menu, if s.on("setting.0") { &items[..2] } else { &items }, Some(current));
}

fn command(ui: &mut Ui, s: &State) {
    let x = if s.on("setting.0") { 19 } else {
        ui.icon([20, 17, 20, 20], Icon::Search, Style::Muted);
        51
    };
    ui.field([x, 12, 447 - x, 32], "Find a command", "surfaces.query", false);
    let choice = Choice::new("Open document", Action::set("surfaces.nav", "0"));
    let query = s.get("surfaces.query").to_lowercase();
    if choice.label.to_lowercase().contains(&query) {
        let current = (s.get("surfaces.nav") == "0").then_some(0);
        let rect = [15, 55, 436, 41];
        ui.navigation(rect, Navigation::Command, &[choice], current);
    }
}

fn alert(ui: &mut Ui, s: &State) {
    let actions = [Choice::new("Dismiss", Action::set("surfaces.closed", "1")), Choice::new("Retry", Action::set("surfaces.done", "1"))];
    ui.surface([0, 0, 550, 145], Surface::Alert, "Connection interrupted", "Your changes are saved locally. Retry when the network is available.", &actions[..if s.on("setting.0") { 1 } else { 2 }]);
}

fn dialog(ui: &mut Ui, s: &State) {
    ui.button([0, 0, 169, 36], "Delete draft", Action::new(|s: &mut State| { match services::confirm("Delete this draft?", "The draft and its unsent changes will be removed.", "Delete draft", "Cancel") { Ok(true) => s.set("surfaces.done", "1"), Ok(false) => {}, Err(error) => s.status = error } }), if s.on("setting.0") { Button::Normal } else { Button::Danger });
}

fn sheet(ui: &mut Ui, s: &State) {
    if s.on("surfaces.open") {
        ui.surface([0, 0, if s.on("setting.0") { 396 } else { 466 }, 167], Surface::Sheet, "Archive this folder", "You can restore the folder later from the archive.", &[Choice::new("Cancel", Action::new(|s: &mut State| { s.set("surfaces.closed", "1"); s.set("surfaces.open", "0"); })), Choice::new("Archive", Action::new(|s: &mut State| { s.set("surfaces.done", "1"); s.set("surfaces.open", "0"); }))]);
    } else { ui.button([0, 0, 466, 167], "Archive folder", Action::toggle("surfaces.open"), Button::Normal); }
}

fn popover(ui: &mut Ui, s: &State) {
    let order = if s.on("surfaces.done") { "Modified" } else { "Name" };
    let choices = [
        Choice::new("Name", Action::new(|s: &mut State| { s.set("surfaces.closed", "1"); s.set("surfaces.open", "0"); })),
        Choice::new("Modified", Action::new(|s: &mut State| { s.set("surfaces.done", "1"); s.set("surfaces.open", "0"); })),
    ];
    ui.surface([if s.on("setting.0") { 141 } else { 0 }, 45, 353, 143], Surface::Popover, "Sort by",
        &format!("Current order  /  {order}"), &choices);
}

fn hover_card(ui: &mut Ui, s: &State) {
    ui.button([47, 0, 227, 44], "Jamie Lee", Action::set("surfaces.open", "1").id("surfaces.open"), Button::Row);
    if !s.on("setting.0") { ui.gestures.push(Gesture::Hover { enter: "surfaces.open".into(), leave: Action::set("surfaces.open", "0") }); }
    if s.on("surfaces.open") { ui.surface([41, 49, 353, 106], Surface::HoverCard, "Jamie Lee", "Design systems\nMaintainer · Available today", &[]); }
}

fn tooltip(ui: &mut Ui, s: &State) {
    ui.button([48, 0, 150, 38], "Duplicate", Action::set("surfaces.open", "1").id("surfaces.open"), Button::Normal);
    if !s.on("setting.0") { ui.gestures.push(Gesture::Hover { enter: "surfaces.open".into(), leave: Action::set("surfaces.open", "0") }); }
    if s.on("surfaces.open") { ui.surface([0, 45, 246, 72], Surface::Tooltip, "Duplicate document", "Create a copy in this folder.", &[]); }
}

fn notification(ui: &mut Ui, s: &State) {
    if !s.on("surfaces.closed") { ui.surface([if s.on("setting.0") { 0 } else { 132 }, 0, 358, 116], Surface::Notification, "Export complete", "The PDF is ready.", &[Choice::new("Dismiss", Action::new(|s: &mut State| { s.set("surfaces.closed", "1"); s.set("surfaces.open", "0"); }))]); }
}

fn group(ui: &mut Ui, s: &State) {
    ui.surface([0, 0, 494, 193], Surface::Group, "Workspace alerts", if s.on("setting.0") { "" } else { "Choose how to receive updates about shared documents." }, &[]);
    ui.check([29, 92, 264, 35], "Notify me about mentions", Action::toggle("surfaces.group"), s.on("surfaces.group"));
}

fn empty(ui: &mut Ui, s: &State) {
    let choices = [Choice::new("Create", Action::new(|s: &mut State| { s.set("surfaces.done", "1"); s.set("surfaces.open", "0"); }))];
    ui.surface([0, 0, 444, 145], Surface::Empty, "No saved collections", "Create a collection to keep related items together.", if s.on("setting.0") { &[] } else { &choices });
}

fn bubble(ui: &mut Ui, s: &State) {
    if !s.on("setting.0") { ui.avatar([0, 0, 44, 44], "AR"); }
    ui.surface([56, 0, 440, 99], Surface::Bubble, "Alex · 09:41", "The new icons are ready for review.", &[]);
}

fn avatar(ui: &mut Ui, s: &State) {
    ui.avatar_rounded([42, 0, 58, 58], "AR", if s.on("setting.1") { 12 } else { 29 });
    if !s.on("setting.0") { ui.centered_text([0, 60, 142, 29], "Alex Rivera", Style::Body); }
}

fn badge(ui: &mut Ui, s: &State) {
    ui.count_badge([0, 0, 46, 29], 24, if s.on("setting.0") { 9 } else { 99 });
}

fn tag(ui: &mut Ui, s: &State) {
    if !s.on("surfaces.closed") {
        ui.tag([0, 0, 91, 36], "Design", if s.on("setting.0") { None } else { Some(Action::set("surfaces.closed", "1")) });
    }
}

fn marker(ui: &mut Ui, s: &State) {
    ui.token([0, 0, 169, 34], Token::Marker, "Available", None);
    if !s.on("setting.0") { ui.button([180, 0, 156, 35], "Change status", Action::toggle("surfaces.marker"), Button::Normal); }
}

fn shortcut(ui: &mut Ui, s: &State) {
    let keys = if cfg!(target_os = "macos") {
        ["\u{2318}", "\u{21e7}", "P"]
    } else {
        ["Ctrl", "Shift", "P"]
    };
    for (i, key) in keys.into_iter().enumerate() {
        if s.on("setting.0") && i == 1 { continue; }
        ui.token([76 * i as i32, 0, 65, 34], Token::Shortcut, key, None);
    }
}

fn link(ui: &mut Ui, s: &State) {
    ui.token([0, 0, 425, 42], Token::Link, "Keyboard accessibility guide", if s.on("setting.0") { None } else { Some(Action::toggle("surfaces.open")) });
}

fn attachment(ui: &mut Ui, s: &State) {
    ui.token([0, 0, 284, 40], Token::Attachment, "summary.pdf", None);
    if !s.on("setting.0") { ui.button([290, 0, 105, 40], "Remove", Action::new(|s: &mut State| { s.set("surfaces.closed", "1"); s.set("surfaces.open", "0"); }), Button::Normal); }
}

fn spinner(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    let color = pick!(Fill::Blue, Fill::Secondary);
    ui.activity_with_color(if s.on("setting.0") { [9, 9, 35, 34] } else { [0, 0, 53, 52] }, Activity::Spinner, phase, color);
}

fn skeleton(ui: &mut Ui, s: &State) {
    if !s.on("setting.0") { ui.activity([0, 0, 46, 46], Activity::Skeleton, 0); }
    ui.activity([64, 0, 220, 18], Activity::Skeleton, 0);
}

fn shimmer(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    ui.activity([0, 0, 110, 86], Activity::Shimmer, phase);
    ui.activity([128, 0, 220, 18], Activity::Shimmer, if s.on("setting.0") { phase } else { (phase + 2) % 12 });
}

fn disclosure(ui: &mut Ui, s: &State) {
    ui.disclosure([0, 0, 452, 40], "File details", Action::toggle("surfaces.disclosure"), s.on("surfaces.disclosure") != s.on("setting.0"));
}

fn accordion(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Getting started", Action::new(|s: &mut State| { let v = if s.get("surfaces.accordion") == "0" { "" } else { "0" }; s.set("surfaces.accordion", v); })),
        Choice::new("Keyboard", Action::new(|s: &mut State| { let v = if s.get("surfaces.accordion") == "1" { "" } else { "1" }; s.set("surfaces.accordion", v); })),
        Choice::new("Accessibility", Action::new(|s: &mut State| { let v = if s.get("surfaces.accordion") == "2" { "" } else { "2" }; s.set("surfaces.accordion", v); })),
    ];
    let index = s.get("surfaces.accordion").parse::<usize>().ok();
    let selected = index.filter(|&i| i < if s.on("setting.0") { 2 } else { choices.len() });
    let details = ["Choose a component.", "Use Tab.", "Accessible labels."];
    let body = selected.map_or("", |i| details[i]);
    ui.accordion([0, 0, 450, 180], if s.on("setting.0") { &choices[..2] } else { &choices[..] }, selected, body);
}

fn carousel(ui: &mut Ui, s: &State) {
    let images = landscape_images();
    let slides = [
        CarouselSlide { title: "Alpine dusk", image: &images[0] },
        CarouselSlide { title: "Violet coast", image: &images[1] },
        CarouselSlide { title: "Emerald lake", image: &images[2] },
    ];
    let current = s.get("surfaces.slide").parse().unwrap_or(0);
    let previous = Action::new(|s: &mut State| { let i: usize = s.get("surfaces.slide").parse().unwrap_or(0); s.set("surfaces.slide", ((i % 3 + 2) % 3).to_string()); });
    let next = Action::new(|s: &mut State| { let i: usize = s.get("surfaces.slide").parse().unwrap_or(0); s.set("surfaces.slide", ((i % 3 + 1) % 3).to_string()); });
    Carousel::new()
        .arrows_inside(s.on("setting.0"))
        .show_page(!s.on("setting.1"))
        .show_caption(!s.on("hide_caption"))
        .slide_ms(280)
        .autoplay_ms(s.get("interval_ms").parse().unwrap_or(0))
        .show(ui, [0, 0, 404, 240], &slides, current, previous, next);
}
