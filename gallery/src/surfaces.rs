use crate::Demo;
use naru_ui::{
    widgets::{Activity, Choice, Navigation, Surface, Token},
    *,
};
const SOURCE: &str = include_str!("surfaces.rs");
pub const DEMOS: &[Demo] = &[
    demo!(
        "ui.tabs",
        "Tabs",
        "Switch between views in one workspace.",
        tabs
    ),
    demo!(
        "ui.toolbar",
        "Toolbar",
        "Keep related document actions together.",
        toolbar
    ),
    demo!(
        "ui.sidebar",
        "Sidebar",
        "Navigate a persistent list of destinations.",
        sidebar
    ),
    demo!(
        "ui.breadcrumb",
        "Breadcrumb",
        "Move to any parent in a folder path.",
        breadcrumb
    ),
    demo!("ui.menu", "Menu", "Open a list of available actions.", menu),
    demo!("ui.command", "Command", "Find a command by name.", command),
    demo!(
        "ui.alert",
        "Alert",
        "Bring a problem and its next step into view.",
        alert
    ),
    demo!(
        "ui.dialog",
        "Dialog",
        "Ask for confirmation before deleting an item.",
        dialog
    ),
    demo!(
        "ui.sheet",
        "Sheet",
        "Keep an action attached to its parent view.",
        sheet
    ),
    demo!(
        "ui.popover",
        "Popover",
        "Show contextual choices beside a control.",
        popover
    ),
    demo!(
        "ui.hover_card",
        "Hover Card",
        "Inspect a person without leaving the list.",
        hover_card
    ),
    demo!(
        "ui.tooltip",
        "Tooltip",
        "Give a control a short explanation.",
        tooltip
    ),
    demo!(
        "ui.notification",
        "Notification",
        "Report a completed task in the workspace.",
        notification
    ),
    demo!(
        "ui.group",
        "Group",
        "Pair related settings under one heading.",
        group
    ),
    demo!(
        "ui.empty",
        "Empty State",
        "Show what can be done when a list is empty.",
        empty
    ),
    demo!(
        "ui.bubble",
        "Message Bubble",
        "Distinguish messages in a conversation.",
        bubble
    ),
    demo!(
        "ui.avatar",
        "Avatar",
        "Identify people with their initials.",
        avatar
    ),
    demo!(
        "ui.badge",
        "Badge",
        "Show compact counts beside navigation labels.",
        badge
    ),
    demo!("ui.tag", "Tag", "Display and remove an active filter.", tag),
    demo!(
        "ui.marker",
        "Marker",
        "Pair a status color with a readable label.",
        marker
    ),
    demo!(
        "ui.shortcut",
        "Shortcut",
        "Display platform-specific keys beside a command.",
        shortcut
    ),
    demo!(
        "ui.link",
        "Link",
        "Reveal related documentation from a link.",
        link
    ),
    demo!(
        "ui.attachment",
        "Attachment",
        "Show a file selection and let users remove it.",
        attachment
    ),
    demo!(
        "ui.spinner",
        "Spinner",
        "Indicate that a task is still running.",
        spinner
    ),
    demo!(
        "ui.skeleton",
        "Skeleton",
        "Reserve space until content is ready.",
        skeleton
    ),
    demo!(
        "ui.shimmer",
        "Shimmer",
        "Show a moving highlight on loading placeholders.",
        shimmer
    ),
    demo!(
        "ui.disclosure",
        "Disclosure",
        "Expand the details just below a row.",
        disclosure
    ),
    demo!(
        "ui.accordion",
        "Accordion",
        "Keep one section expanded at a time.",
        accordion
    ),
    demo!(
        "ui.carousel",
        "Carousel",
        "Move between items in a small collection.",
        carousel
    ),
];
pub const CASES: &[&str] = &[
    "ui.tabs|surfaces.nav:1",
    "ui.toolbar|surfaces.nav:1",
    "ui.sidebar|surfaces.nav:1",
    "ui.breadcrumb|surfaces.nav:1",
    "ui.menu|surfaces.open",
    "ui.command|submit:surfaces.query",
    "ui.command|surfaces.nav:2",
    "ui.alert|surfaces.confirm",
    "ui.dialog|surfaces.open",
    "ui.dialog|surfaces.open>>surfaces.dismiss",
    "ui.sheet|surfaces.open",
    "ui.popover|surfaces.open",
    "ui.hover_card|surfaces.open",
    "ui.tooltip|surfaces.open",
    "ui.notification|surfaces.dismiss",
    "ui.group|surfaces.group",
    "ui.empty|surfaces.confirm",
    "ui.bubble|surfaces.reply",
    "ui.tag|surfaces.dismiss",
    "ui.marker|surfaces.marker",
    "ui.link|surfaces.open",
    "ui.attachment|surfaces.dismiss",
    "ui.spinner|surfaces.pause",
    "ui.skeleton|surfaces.loaded",
    "ui.shimmer|surfaces.frame",
    "ui.accordion|surfaces.accordion:1",
    "ui.disclosure|surfaces.disclosure",
    "ui.carousel|surfaces.next",
];
fn tabs(ui: &mut Ui, s: &State) {
    let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
    let choices = [
        Choice::new("Overview", "surfaces.nav:0"),
        Choice::new("Activity", "surfaces.nav:1"),
        Choice::new("Members", "surfaces.nav:2"),
    ];
    ui.panel([118, 47, 524, 154], Fill::Sidebar, 12);
    ui.navigation(
        [135, 64, 495, 35],
        Navigation::Tabs,
        &choices,
        Some(selected),
    );
    ui.panel([135 + selected as i32 * 165, 103, 160, 2], Fill::Blue, 1);
    ui.text([142, 116, 459, 31], choices[selected].label, Style::Heading);
    ui.text(
        [142, 149, 459, 28],
        [
            "Project summary",
            "Recent updates",
            "People in this workspace",
        ][selected],
        Style::Muted,
    );
}
fn toolbar(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("New document", "surfaces.nav:0"),
        Choice::new("Duplicate", "surfaces.nav:1"),
        Choice::new("Export", "surfaces.nav:2"),
    ];
    ui.panel([108, 67, 544, 121], Fill::Sidebar, 12);
    ui.icon([127, 81, 23, 23], Icon::Document, Style::Accent);
    ui.text([158, 77, 475, 30], "Meeting notes", Style::Heading);
    ui.navigation([125, 120, 510, 38], Navigation::Toolbar, &choices, None);
    if let Some(i) = s
        .get("surfaces.nav")
        .parse::<usize>()
        .ok()
        .filter(|&i| i < 3)
    {
        ui.text([126, 194, 510, 30], choices[i].label, Style::Accent);
    }
}
fn sidebar(ui: &mut Ui, s: &State) {
    let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
    let choices = [
        Choice::new("Library", "surfaces.nav:0"),
        Choice::new("Favorites", "surfaces.nav:1"),
        Choice::new("Archive", "surfaces.nav:2"),
    ];
    ui.panel([102, 36, 556, 178], Fill::Line, 12);
    ui.panel([103, 37, 554, 176], Fill::Card, 11);
    ui.panel([103, 37, 187, 176], Fill::Sidebar, 11);
    ui.text([123, 48, 155, 28], "Workspace", Style::Muted);
    ui.navigation(
        [114, 82, 161, 111],
        Navigation::Sidebar,
        &choices,
        Some(selected),
    );
    ui.text([319, 64, 300, 32], choices[selected].label, Style::Title);
    ui.text(
        [320, 103, 315, 34],
        ["All documents", "Starred documents", "Archived documents"][selected],
        Style::Muted,
    );
}
fn breadcrumb(ui: &mut Ui, s: &State) {
    let depth = s.get("surfaces.nav").parse::<usize>().unwrap_or(2).min(2);
    let path = [
        Choice::new("Workspace", "surfaces.nav:0"),
        Choice::new("Research", "surfaces.nav:1"),
        Choice::new("Interview notes", "surfaces.nav:2"),
    ];
    ui.panel([110, 75, 540, 98], Fill::Sidebar, 12);
    ui.icon([133, 91, 22, 22], Icon::Folder, Style::Accent);
    ui.navigation(
        [164, 85, 453, 38],
        Navigation::Breadcrumb,
        &path,
        Some(depth),
    );
    for x in [302, 455] {
        ui.icon([x, 97, 13, 13], Icon::ChevronRight, Style::Muted);
    }
    ui.text(
        [135, 128, 481, 29],
        format!("Current folder  /  {}", path[depth].label),
        Style::Muted,
    );
}
fn menu(ui: &mut Ui, s: &State) {
    ui.button(
        [254, 13, 252, 35],
        "View options",
        "surfaces.open",
        Button::Normal,
    );
    if s.on("surfaces.open") {
        let selected = s.get("surfaces.nav").parse().unwrap_or(0);
        let choices = [
            Choice::new("List", "surfaces.nav:0"),
            Choice::new("Grid", "surfaces.nav:1"),
            Choice::new("Details", "surfaces.nav:2"),
        ];
        ui.panel([262, 55, 236, 142], Fill::Line, 10);
        ui.panel([263, 56, 234, 140], Fill::Card, 9);
        ui.navigation(
            [270, 66, 220, 120],
            Navigation::Menu,
            &choices,
            Some(selected),
        );
    }
}
fn command(ui: &mut Ui, s: &State) {
    ui.panel([147, 22, 466, 203], Fill::Line, 13);
    ui.panel([148, 23, 464, 201], Fill::Card, 12);
    ui.icon([167, 39, 20, 20], Icon::Search, Style::Muted);
    ui.field(
        [198, 34, 396, 32],
        "Find a command",
        "surfaces.query",
        false,
    );
    let query = s.get("surfaces.query").to_lowercase();
    let choices = [
        (Choice::new("Open document", "surfaces.nav:0"), 0),
        (Choice::new("Find references", "surfaces.nav:1"), 1),
        (Choice::new("Open settings", "surfaces.nav:2"), 2),
    ];
    let mut row = 0;
    for (choice, i) in choices {
        if choice.label.to_lowercase().contains(&query) {
            let active = s.get("surfaces.nav").parse() == Ok(i);
            ui.navigation(
                [162, 77 + row * 42, 436, 41],
                Navigation::Command,
                &[choice],
                active.then_some(0),
            );
            row += 1;
        }
    }
    if row == 0 {
        ui.text([166, 89, 411, 32], "No matching commands", Style::Muted);
    }
}
fn alert(ui: &mut Ui, s: &State) {
    if s.on("surfaces.closed") {
        ui.button(
            [292, 103, 176, 38],
            "Show warning",
            "surfaces.open",
            Button::Normal,
        );
        return;
    }
    ui.surface(
        [105, 52, 550, 145],
        Surface::Alert,
        "Connection interrupted",
        "Your changes are saved locally. Retry when the network is available.",
        &[
            Choice::new("Dismiss", "surfaces.dismiss"),
            Choice::new("Retry", "surfaces.confirm"),
        ],
    );
}
fn dialog(ui: &mut Ui, s: &State) {
    ui.panel([108, 15, 544, 218], Fill::Sidebar, 14);
    ui.text([128, 27, 472, 34], "Drafts", Style::Heading);
    if s.on("surfaces.open") {
        ui.surface(
            [158, 56, 444, 155],
            Surface::Dialog,
            "Delete this draft?",
            "The draft and its unsent changes will be removed.",
            &[
                Choice::new("Cancel", "surfaces.dismiss"),
                Choice::new("Delete draft", "surfaces.confirm"),
            ],
        );
    } else {
        ui.icon([137, 85, 24, 24], Icon::Document, Style::Muted);
        ui.text(
            [176, 78, 423, 39],
            if s.on("surfaces.done") {
                "No drafts"
            } else {
                "Monday meeting notes"
            },
            Style::Body,
        );
        if !s.on("surfaces.done") {
            ui.button(
                [453, 151, 169, 36],
                "Delete draft",
                "surfaces.open",
                Button::Danger,
            );
        }
    }
}
fn sheet(ui: &mut Ui, s: &State) {
    ui.panel([127, 12, 506, 222], Fill::Sidebar, 13);
    ui.icon([149, 29, 21, 21], Icon::Folder, Style::Accent);
    ui.text([181, 25, 349, 32], "Field recordings", Style::Heading);
    if s.on("surfaces.open") {
        ui.surface(
            [147, 67, 466, 167],
            Surface::Sheet,
            "Archive this folder",
            "You can restore the folder later from the archive.",
            &[
                Choice::new("Cancel", "surfaces.dismiss"),
                Choice::new("Archive", "surfaces.confirm"),
            ],
        );
    } else {
        ui.button(
            [446, 171, 158, 37],
            "Archive folder",
            "surfaces.open",
            Button::Normal,
        );
    }
}
fn popover(ui: &mut Ui, s: &State) {
    ui.button(
        [127, 31, 148, 37],
        "Sort options",
        "surfaces.open",
        Button::Normal,
    );
    ui.text([294, 34, 325, 30], "12 documents", Style::Muted);
    if s.on("surfaces.open") {
        ui.surface(
            [125, 76, 353, 143],
            Surface::Popover,
            "Sort by",
            if s.on("surfaces.done") {
                "Current order  /  Modified"
            } else {
                "Current order  /  Name"
            },
            &[
                Choice::new("Name", "surfaces.dismiss"),
                Choice::new("Modified", "surfaces.confirm"),
            ],
        );
    }
}
fn hover_card(ui: &mut Ui, s: &State) {
    ui.token([174, 30, 35, 35], Token::Avatar, "JL", "");
    ui.button(
        [221, 25, 227, 44],
        "Jamie Lee",
        "surfaces.open",
        Button::Row,
    );
    ui.gestures.push(Gesture::Hover {
        enter: "surfaces.open".into(),
        leave: "surfaces.close".into(),
    });
    if s.on("surfaces.open") {
        ui.surface(
            [215, 74, 353, 106],
            Surface::HoverCard,
            "Jamie Lee",
            "Design systems
Maintainer · Available today",
            &[],
        );
    }
}
fn tooltip(ui: &mut Ui, s: &State) {
    ui.button(
        [305, 58, 150, 38],
        "Duplicate",
        "surfaces.open",
        Button::Normal,
    );
    ui.gestures.push(Gesture::Hover {
        enter: "surfaces.open".into(),
        leave: "surfaces.close".into(),
    });
    if s.on("surfaces.open") {
        ui.surface(
            [257, 103, 246, 72],
            Surface::Tooltip,
            "Duplicate document",
            "Create a copy in this folder.",
            &[],
        );
    }
}
fn notification(ui: &mut Ui, s: &State) {
    ui.panel([117, 32, 526, 185], Fill::Sidebar, 11);
    ui.text([140, 48, 460, 32], "Exports", Style::Heading);
    ui.text([140, 84, 440, 30], "Quarterly report.pdf", Style::Muted);
    if s.on("surfaces.closed") {
        ui.button(
            [428, 159, 184, 36],
            "Export again",
            "surfaces.open",
            Button::Normal,
        );
    } else {
        ui.surface(
            [267, 96, 358, 116],
            Surface::Notification,
            "Export complete",
            "The PDF is ready.",
            &[Choice::new("Dismiss", "surfaces.dismiss")],
        );
    }
}
fn group(ui: &mut Ui, s: &State) {
    ui.surface(
        [133, 27, 494, 193],
        Surface::Group,
        "Workspace alerts",
        "Choose how to receive updates about shared documents.",
        &[],
    );
    ui.separator([151, 111, 458, 1]);
    ui.check(
        [154, 122, 446, 35],
        "Notify me about mentions",
        "surfaces.group",
        s.on("surfaces.group"),
    );
    ui.text(
        [173, 160, 412, 28],
        "This setting applies to this workspace.",
        Style::Muted,
    );
}
fn empty(ui: &mut Ui, s: &State) {
    if s.on("surfaces.done") {
        ui.surface(
            [158, 51, 444, 145],
            Surface::Group,
            "Untitled collection",
            "Your new collection is ready.",
            &[Choice::new("Reset", "surfaces.clear")],
        );
    } else {
        ui.surface(
            [158, 51, 444, 145],
            Surface::Empty,
            "No saved collections",
            "Create a collection to keep related items together.",
            &[Choice::new("Create collection", "surfaces.confirm")],
        );
    }
}
fn bubble(ui: &mut Ui, s: &State) {
    ui.token([100, 36, 36, 36], Token::Avatar, "AR", "");
    ui.surface(
        [150, 26, 440, 99],
        Surface::Bubble,
        "Alex · 09:41",
        "The new icons are ready for review.",
        &[],
    );
    if s.on("surfaces.reply") {
        ui.surface(
            [285, 139, 355, 94],
            Surface::Bubble,
            "You · Just now",
            "Thanks. I’ll review them today.",
            &[],
        );
    } else {
        ui.button(
            [478, 151, 112, 34],
            "Reply",
            "surfaces.reply",
            Button::Normal,
        );
    }
}
fn avatar(ui: &mut Ui, _: &State) {
    ui.panel([126, 52, 508, 148], Fill::Sidebar, 12);
    for (i, (initials, name)) in [
        ("AR", "Alex Rivera"),
        ("JL", "Jamie Lee"),
        ("SK", "Sam Kim"),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 148 + i as i32 * 162;
        ui.token([x + 32, 75, 58, 58], Token::Avatar, initials, "");
        ui.text([x, 146, 142, 29], name, Style::Body);
    }
}
fn badge(ui: &mut Ui, _: &State) {
    ui.panel([207, 49, 346, 152], Fill::Sidebar, 11);
    ui.text([225, 61, 305, 32], "Mailboxes", Style::Heading);
    ui.text([225, 103, 210, 34], "Inbox", Style::Body);
    ui.token([486, 105, 46, 29], Token::Badge, "24", "");
    ui.text([225, 145, 210, 34], "Drafts", Style::Body);
    ui.token([486, 147, 46, 29], Token::Badge, "3", "");
}
fn tag(ui: &mut Ui, s: &State) {
    ui.text([175, 59, 412, 31], "Active filters", Style::Heading);
    ui.token([175, 104, 118, 36], Token::Tag, "Published", "");
    if s.on("surfaces.closed") {
        ui.button(
            [307, 104, 161, 36],
            "Add Design",
            "surfaces.open",
            Button::Normal,
        );
    } else {
        ui.token([307, 104, 91, 36], Token::Tag, "Design", "");
        ui.button(
            [403, 104, 119, 36],
            "Remove Design",
            "surfaces.dismiss",
            Button::Normal,
        );
    }
}
fn marker(ui: &mut Ui, s: &State) {
    ui.text([188, 73, 413, 32], "Presence", Style::Heading);
    if s.on("surfaces.marker") {
        ui.panel([199, 122, 8, 8], Fill::Amber, 4);
        ui.text([214, 109, 150, 34], "Away", Style::Body);
    } else {
        ui.token([190, 109, 169, 34], Token::Marker, "Available", "");
    }
    ui.button(
        [401, 109, 156, 35],
        "Change status",
        "surfaces.marker",
        Button::Normal,
    );
}
fn shortcut(ui: &mut Ui, _: &State) {
    let names = if cfg!(target_os = "macos") {
        ["⌘", "⇧", "P"]
    } else {
        ["Ctrl", "Shift", "P"]
    };
    ui.panel([155, 85, 450, 78], Fill::Sidebar, 10);
    ui.text([173, 104, 172, 36], "Command palette", Style::Heading);
    for (i, name) in names.into_iter().enumerate() {
        ui.token(
            [351 + i as i32 * 76, 105, 65, 34],
            Token::Shortcut,
            name,
            "",
        );
    }
}
fn link(ui: &mut Ui, s: &State) {
    ui.text([185, 56, 423, 33], "Resources", Style::Heading);
    ui.token(
        [185, 96, 311, 42],
        Token::Link,
        "Keyboard accessibility guide",
        "surfaces.open",
    );
    if s.on("surfaces.open") {
        ui.text(
            [186, 149, 425, 36],
            "Use Tab to navigate and Space to activate.",
            Style::Muted,
        );
    }
}
fn attachment(ui: &mut Ui, s: &State) {
    ui.panel([161, 55, 438, 145], Fill::Sidebar, 12);
    ui.text([181, 67, 388, 30], "Release notes", Style::Heading);
    if s.on("surfaces.closed") {
        ui.button(
            [181, 120, 198, 37],
            "Attach summary",
            "surfaces.open",
            Button::Normal,
        );
    } else {
        ui.token([179, 114, 284, 40], Token::Attachment, "summary.pdf", "");
        ui.button(
            [470, 114, 105, 40],
            "Remove",
            "surfaces.dismiss",
            Button::Normal,
        );
    }
}
fn spinner(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    ui.panel([186, 64, 388, 119], Fill::Sidebar, 12);
    ui.activity([208, 94, 53, 52], Activity::Spinner, phase);
    ui.text([274, 91, 271, 32], "Syncing documents", Style::Heading);
    ui.button(
        [274, 133, 112, 34],
        if s.on("paused") { "Resume" } else { "Pause" },
        "surfaces.pause",
        Button::Normal,
    );
    ui.button(
        [396, 133, 140, 34],
        "Next frame",
        "surfaces.frame",
        Button::Normal,
    );
}
fn skeleton(ui: &mut Ui, s: &State) {
    ui.panel([133, 51, 494, 145], Fill::Sidebar, 12);
    if s.on("surfaces.loaded") {
        ui.token([151, 69, 46, 46], Token::Avatar, "AR", "");
        ui.text([215, 72, 345, 27], "Alex Rivera", Style::Heading);
        ui.text([215, 105, 345, 26], "Design systems", Style::Muted);
    } else {
        ui.activity([151, 69, 46, 46], Activity::Skeleton, 0);
        ui.activity([215, 77, 220, 18], Activity::Skeleton, 0);
        ui.activity([215, 110, 151, 13], Activity::Skeleton, 0);
    }
    ui.button(
        [455, 152, 151, 32],
        if s.on("surfaces.loaded") {
            "Show placeholder"
        } else {
            "Load content"
        },
        "surfaces.loaded",
        Button::Normal,
    );
}
fn shimmer(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    ui.panel([153, 39, 454, 168], Fill::Sidebar, 12);
    ui.activity([172, 61, 110, 86], Activity::Shimmer, phase);
    ui.activity([300, 69, 270, 18], Activity::Shimmer, phase);
    ui.activity([300, 105, 205, 13], Activity::Shimmer, (phase + 2) % 12);
    ui.activity([300, 132, 245, 13], Activity::Shimmer, (phase + 4) % 12);
    ui.button(
        [459, 162, 112, 33],
        if s.on("paused") { "Resume" } else { "Pause" },
        "surfaces.pause",
        Button::Normal,
    );
}
fn disclosure(ui: &mut Ui, s: &State) {
    let expanded = s.on("surfaces.disclosure");
    ui.panel(
        [144, 48, 472, if expanded { 132 } else { 58 }],
        Fill::Sidebar,
        11,
    );
    ui.disclosure(
        [153, 56, 452, 40],
        "File details",
        "surfaces.disclosure",
        expanded,
    );
    if expanded {
        ui.description_list(
            [175, 104, 405, 64],
            &[("Format", "PDF"), ("Size", "1.4 MB")],
        );
    }
}
fn accordion(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Getting started", "surfaces.accordion:0"),
        Choice::new("Keyboard", "surfaces.accordion:1"),
        Choice::new("Accessibility", "surfaces.accordion:2"),
    ];
    let selected = s
        .get("surfaces.accordion")
        .parse::<usize>()
        .ok()
        .filter(|&i| i < 3);
    let details = [
        "Choose a component to try it and read its Rust source.",
        "Use Tab to move through controls and Enter to activate.",
        "Labels are exposed to the platform accessibility tree.",
    ];
    ui.panel([143, 21, 474, 201], Fill::Sidebar, 12);
    ui.accordion(
        [155, 31, 450, 180],
        &choices,
        selected,
        selected.map_or("", |i| details[i]),
    );
}
fn carousel(ui: &mut Ui, s: &State) {
    let current = s.get("surfaces.slide").parse().unwrap_or(0);
    ui.carousel(
        [100, 92, 560, 48],
        &["First item", "Second item", "Third item"],
        current,
        "surfaces.previous",
        "surfaces.next",
    );
}
pub fn action(s: &mut State, a: &str, _interactive: bool) -> bool {
    if let Some(value) = a
        .strip_prefix("surfaces.nav:")
        .filter(|value| ["0", "1", "2"].contains(value))
    {
        s.set("surfaces.nav", value);
        if s.page == "ui.menu" {
            s.set("surfaces.open", "0");
            s.status =
                ["List view", "Grid view", "Details view"][value.parse::<usize>().unwrap()].into();
        } else if s.page == "ui.command" {
            s.status = ["Open document", "Find references", "Open settings"]
                [value.parse::<usize>().unwrap()]
            .into();
        }
        return true;
    }
    if let Some(value) = a
        .strip_prefix("surfaces.accordion:")
        .filter(|value| ["0", "1", "2"].contains(value))
    {
        let next = if s.get("surfaces.accordion") == value {
            ""
        } else {
            value
        };
        s.set("surfaces.accordion", next);
        return true;
    }
    match a {
        "surfaces.disclosure"
        | "surfaces.group"
        | "surfaces.marker"
        | "surfaces.reply"
        | "surfaces.loaded" => s.toggle(a),
        "surfaces.pause" => s.toggle("paused"),
        "surfaces.frame" => {
            let phase: usize = s.get("phase").parse().unwrap_or(0);
            s.set("phase", ((phase % 24 + 1) % 24).to_string());
        }
        "surfaces.previous" | "surfaces.next" => {
            let index: usize = s.get("surfaces.slide").parse().unwrap_or(0);
            let offset = if a == "surfaces.next" { 1 } else { 2 };
            s.set("surfaces.slide", ((index % 3 + offset) % 3).to_string());
        }
        "surfaces.open" => {
            let toggle = matches!(s.page.as_str(), "ui.menu" | "ui.popover" | "ui.link");
            if toggle {
                s.toggle("surfaces.open");
            } else {
                s.set("surfaces.open", "1");
            }
            s.set("surfaces.closed", "0");
            s.status.clear();
        }
        "surfaces.close" => s.set("surfaces.open", "0"),
        "surfaces.clear" => s.set("surfaces.done", "0"),
        "surfaces.dismiss" => {
            s.set("surfaces.closed", "1");
            s.set("surfaces.open", "0");
            s.status = match s.page.as_str() {
                "ui.tag" => "Design filter removed",
                "ui.attachment" => "Attachment removed",
                "ui.popover" => {
                    s.set("surfaces.done", "0");
                    "Sorted by name"
                }
                "ui.dialog" | "ui.sheet" => "Cancelled",
                _ => "Dismissed",
            }
            .into();
        }
        "surfaces.confirm" => {
            s.set("surfaces.done", "1");
            s.set("surfaces.closed", "1");
            s.set("surfaces.open", "0");
            s.status = match s.page.as_str() {
                "ui.alert" => "Retry requested",
                "ui.dialog" => "Draft deleted",
                "ui.sheet" => "Folder archived",
                "ui.popover" => "Sorted by last modified",
                "ui.empty" => "Collection created",
                _ => "Confirmed",
            }
            .into();
        }
        "submit:surfaces.query" => {}
        _ => return false,
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carousel_wraps_and_accordion_toggles() {
        let mut s = State::default();
        assert!(action(&mut s, "surfaces.previous", false));
        assert_eq!(s.get("surfaces.slide"), "2");
        action(&mut s, "surfaces.accordion:1", false);
        assert_eq!(s.get("surfaces.accordion"), "1");
        action(&mut s, "surfaces.accordion:1", false);
        assert_eq!(s.get("surfaces.accordion"), "");
    }
}
