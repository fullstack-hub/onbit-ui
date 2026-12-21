fn tabs(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Overview", "surfaces.nav:0"),
        Choice::new("Activity", "surfaces.nav:1"),
        Choice::new("Members", "surfaces.nav:2"),
    ];
    let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
    ui.navigation([0, 0, 495, 35], Navigation::Tabs, &choices, Some(selected));
}

fn toolbar(ui: &mut Ui, _: &State) {
    let choices = [
        Choice::new("New document", "surfaces.nav:0"),
        Choice::new("Duplicate", "surfaces.nav:1"),
        Choice::new("Export", "surfaces.nav:2"),
    ];
    ui.navigation([0, 0, 510, 38], Navigation::Toolbar, &choices, None);
}

fn sidebar(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Library", "surfaces.nav:0"),
        Choice::new("Favorites", "surfaces.nav:1"),
        Choice::new("Archive", "surfaces.nav:2"),
    ];
    let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
    ui.navigation([0, 0, 161, 111], Navigation::Sidebar, &choices, Some(selected));
}

fn breadcrumb(ui: &mut Ui, s: &State) {
    let path = [
        Choice::new("Workspace", "surfaces.nav:0"),
        Choice::new("Research", "surfaces.nav:1"),
        Choice::new("Interview notes", "surfaces.nav:2"),
    ];
    let depth = s.get("surfaces.nav").parse::<usize>().unwrap_or(2).min(2);
    ui.navigation([0, 0, 453, 38], Navigation::Breadcrumb, &path, Some(depth));
}

fn menu(ui: &mut Ui, s: &State) {
    let items = [
        Choice::new("List", "surfaces.nav:0"),
        Choice::new("Grid", "surfaces.nav:1"),
        Choice::new("Details", "surfaces.nav:2"),
    ];
    let current = s.get("surfaces.nav").parse().unwrap_or(0);
    ui.navigation([16, 53, 220, 120], Navigation::Menu, &items, Some(current));
}

fn command(ui: &mut Ui, s: &State) {
    ui.field([51, 12, 396, 32], "Find a command", "surfaces.query", false);
    let choice = Choice::new("Open document", "surfaces.nav:0");
    let query = s.get("surfaces.query").to_lowercase();
    if choice.label.to_lowercase().contains(&query) {
        let current = (s.get("surfaces.nav") == "0").then_some(0);
        let rect = [15, 55, 436, 41];
        ui.navigation(rect, Navigation::Command, &[choice], current);
    }
}

fn alert(ui: &mut Ui, _: &State) {
    ui.surface([0, 0, 550, 145], Surface::Alert, "Connection interrupted", "Your changes are saved locally. Retry when the network is available.", &[Choice::new("Dismiss", "surfaces.dismiss"), Choice::new("Retry", "surfaces.confirm")]);
}

fn dialog(ui: &mut Ui, _: &State) {
    ui.button([0, 0, 169, 36], "Delete draft", "surfaces.open", Button::Danger);
    // Call this from the surfaces.open event handler.
    let _confirm_draft = || services::confirm(
        "Delete this draft?",
        "The draft and its unsent changes will be removed.",
        "Delete draft", "Cancel",
    );
}

fn sheet(ui: &mut Ui, s: &State) {
    if s.on("surfaces.open") {
        ui.surface([0, 0, 466, 167], Surface::Sheet, "Archive this folder", "You can restore the folder later from the archive.", &[Choice::new("Cancel", "surfaces.dismiss"), Choice::new("Archive", "surfaces.confirm")]);
    } else { ui.button([0, 0, 466, 167], "Archive folder", "surfaces.open", Button::Normal); }
}

fn popover(ui: &mut Ui, s: &State) {
    let order = if s.on("surfaces.done") { "Modified" } else { "Name" };
    let choices = [
        Choice::new("Name", "surfaces.dismiss"),
        Choice::new("Modified", "surfaces.confirm"),
    ];
    ui.surface([0, 45, 353, 143], Surface::Popover, "Sort by",
        &format!("Current order  /  {order}"), &choices);
}

fn hover_card(ui: &mut Ui, s: &State) {
    ui.button([47, 0, 227, 44], "Jamie Lee", "surfaces.open", Button::Row);
    ui.gestures.push(Gesture::Hover { enter: "surfaces.open".into(), leave: "surfaces.close".into() });
    if s.on("surfaces.open") { ui.surface([41, 49, 353, 106], Surface::HoverCard, "Jamie Lee", "Design systems\nMaintainer · Available today", &[]); }
}

fn tooltip(ui: &mut Ui, s: &State) {
    ui.button([48, 0, 150, 38], "Duplicate", "surfaces.open", Button::Normal);
    ui.gestures.push(Gesture::Hover { enter: "surfaces.open".into(), leave: "surfaces.close".into() });
    if s.on("surfaces.open") { ui.surface([0, 45, 246, 72], Surface::Tooltip, "Duplicate document", "Create a copy in this folder.", &[]); }
}

fn notification(ui: &mut Ui, s: &State) {
    if !s.on("surfaces.closed") { ui.surface([0, 0, 358, 116], Surface::Notification, "Export complete", "The PDF is ready.", &[Choice::new("Dismiss", "surfaces.dismiss")]); }
}

fn group(ui: &mut Ui, s: &State) {
    ui.surface([0, 0, 494, 193], Surface::Group, "Workspace alerts", "Choose how to receive updates about shared documents.", &[]);
    ui.check([29, 92, 264, 35], "Notify me about mentions", "surfaces.group", s.on("surfaces.group"));
}

fn empty(ui: &mut Ui, _: &State) {
    ui.surface([0, 0, 444, 145], Surface::Empty, "No saved collections", "Create a collection to keep related items together.", &[Choice::new("Create", "surfaces.confirm")]);
}

fn bubble(ui: &mut Ui, _: &State) {
    ui.surface([0, 0, 440, 99], Surface::Bubble, "Alex · 09:41", "The new icons are ready for review.", &[]);
}

fn avatar(ui: &mut Ui, _: &State) {
    ui.token([0, 0, 58, 58], Token::Avatar, "AR", "");
}

fn badge(ui: &mut Ui, _: &State) {
    ui.token([0, 0, 46, 29], Token::Badge, "24", "");
}

fn tag(ui: &mut Ui, s: &State) {
    if !s.on("surfaces.closed") {
        ui.token([0, 0, 91, 36], Token::Tag, "Design", "");
        ui.button([95, 0, 105, 36], "Remove Design", "surfaces.dismiss", Button::Normal);
    }
}

fn marker(ui: &mut Ui, _: &State) {
    ui.token([0, 0, 169, 34], Token::Marker, "Available", "");
}

fn shortcut(ui: &mut Ui, _: &State) {
    let keys = if cfg!(target_os = "macos") {
        ["\u{2318}", "\u{21e7}", "P"]
    } else {
        ["Ctrl", "Shift", "P"]
    };
    for (i, key) in keys.into_iter().enumerate() {
        ui.token([76 * i as i32, 0, 65, 34], Token::Shortcut, key, "");
    }
}

fn link(ui: &mut Ui, _: &State) {
    ui.token([0, 0, 425, 42], Token::Link, "Keyboard accessibility guide", "surfaces.open");
}

fn attachment(ui: &mut Ui, _: &State) {
    ui.token([0, 0, 284, 40], Token::Attachment, "summary.pdf", "");
    ui.button([290, 0, 105, 40], "Remove", "surfaces.dismiss", Button::Normal);
}

fn spinner(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    let color = pick!(Fill::Blue, Fill::Secondary);
    ui.activity_with_color([0, 0, 53, 52], Activity::Spinner, phase, color);
}

fn skeleton(ui: &mut Ui, _: &State) {
    ui.activity([0, 0, 220, 18], Activity::Skeleton, 0);
}

fn shimmer(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    ui.activity([0, 0, 110, 86], Activity::Shimmer, phase);
}

fn disclosure(ui: &mut Ui, s: &State) {
    ui.disclosure([0, 0, 452, 40], "File details", "surfaces.disclosure", s.on("surfaces.disclosure"));
}

fn accordion(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Getting started", "surfaces.accordion:0"),
        Choice::new("Keyboard", "surfaces.accordion:1"),
        Choice::new("Accessibility", "surfaces.accordion:2"),
    ];
    let index = s.get("surfaces.accordion").parse::<usize>().ok();
    let selected = index.filter(|&i| i < choices.len());
    let details = ["Choose a component.", "Use Tab.", "Accessible labels."];
    let body = selected.map_or("", |i| details[i]);
    ui.accordion([0, 0, 450, 180], &choices, selected, body);
}

fn carousel(ui: &mut Ui, s: &State) {
    let current = s.get("surfaces.slide").parse().unwrap_or(0);
    ui.carousel([0, 0, 520, 40], &["Research", "Planning", "Resources"], current, "surfaces.previous", "surfaces.next");
}
