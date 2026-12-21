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
        "Hover over the name or use the button to view the profile.",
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
    ui.flow().w(524).h(154).center().layers(|ui, bounds| {
        let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
        let choices = [
            Choice::new("Overview", "surfaces.nav:0"),
            Choice::new("Activity", "surfaces.nav:1"),
            Choice::new("Members", "surfaces.nav:2"),
        ];
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.navigation(
            bounds.at(17, 17, 495, 35),
            Navigation::Tabs,
            &choices,
            Some(selected),
        );
        ui.panel(
            bounds.at(17 + selected as i32 * 165, 56, 160, 2),
            Fill::Blue,
            1,
        );
        ui.text(
            bounds.at(24, 69, 459, 31),
            choices[selected].label,
            Style::Heading,
        );
        ui.text(
            bounds.at(24, 102, 459, 28),
            [
                "Project summary",
                "Recent updates",
                "People in this workspace",
            ][selected],
            Style::Muted,
        );
    });
}
fn toolbar(ui: &mut Ui, s: &State) {
    ui.flow().w(544).h(157).center().layers(|ui, bounds| {
        let choices = [
            Choice::new("New document", "surfaces.nav:0"),
            Choice::new("Duplicate", "surfaces.nav:1"),
            Choice::new("Export", "surfaces.nav:2"),
        ];
        ui.panel(bounds.at(0, 0, 544, 121), Fill::Sidebar, 12);
        ui.icon(bounds.at(19, 14, 23, 23), Icon::Document, Style::Accent);
        ui.text(bounds.at(50, 10, 475, 30), "Meeting notes", Style::Heading);
        ui.navigation(
            bounds.at(17, 53, 510, 38),
            Navigation::Toolbar,
            &choices,
            None,
        );
        if let Some(i) = s
            .get("surfaces.nav")
            .parse::<usize>()
            .ok()
            .filter(|&i| i < 3)
        {
            ui.text(bounds.at(18, 127, 510, 30), choices[i].label, Style::Accent);
        }
    });
}
fn sidebar(ui: &mut Ui, s: &State) {
    ui.flow().w(556).h(178).center().layers(|ui, bounds| {
        let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
        let choices = [
            Choice::new("Library", "surfaces.nav:0"),
            Choice::new("Favorites", "surfaces.nav:1"),
            Choice::new("Archive", "surfaces.nav:2"),
        ];
        ui.panel(bounds.rect(), Fill::Line, 12);
        ui.panel(bounds.at(1, 1, 554, 176), Fill::Card, 11);
        ui.panel(bounds.at(1, 1, 187, 176), Fill::Sidebar, 11);
        ui.text(bounds.at(21, 12, 155, 28), "Workspace", Style::Muted);
        ui.navigation(
            bounds.at(12, 46, 161, 111),
            Navigation::Sidebar,
            &choices,
            Some(selected),
        );
        ui.text(
            bounds.at(217, 28, 300, 32),
            choices[selected].label,
            Style::Title,
        );
        ui.text(
            bounds.at(218, 67, 315, 34),
            ["All documents", "Starred documents", "Archived documents"][selected],
            Style::Muted,
        );
    });
}
fn breadcrumb(ui: &mut Ui, s: &State) {
    ui.flow().w(540).h(98).center().layers(|ui, bounds| {
        let depth = s.get("surfaces.nav").parse::<usize>().unwrap_or(2).min(2);
        let path = [
            Choice::new("Workspace", "surfaces.nav:0"),
            Choice::new("Research", "surfaces.nav:1"),
            Choice::new("Interview notes", "surfaces.nav:2"),
        ];
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.icon(bounds.at(23, 16, 22, 22), Icon::Folder, Style::Accent);
        ui.navigation(
            bounds.at(54, 10, 453, 38),
            Navigation::Breadcrumb,
            &path,
            Some(depth),
        );
        ui.text(
            bounds.at(25, 53, 481, 29),
            format!("Current folder  /  {}", path[depth].label),
            Style::Muted,
        );
    });
}
fn menu(ui: &mut Ui, s: &State) {
    ui.flow().w(252).h(184).center().layers(|ui, bounds| {
        ui.button(
            bounds.at(0, 0, 252, 35),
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
            ui.panel(bounds.at(8, 42, 236, 142), Fill::Line, 10);
            ui.panel(bounds.at(9, 43, 234, 140), Fill::Card, 9);
            ui.navigation(
                bounds.at(16, 53, 220, 120),
                Navigation::Menu,
                &choices,
                Some(selected),
            );
        }
    });
}
fn command(ui: &mut Ui, s: &State) {
    ui.flow().w(466).h(203).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Line, 13);
        ui.panel(bounds.at(1, 1, 464, 201), Fill::Card, 12);
        ui.icon(bounds.at(20, 17, 20, 20), Icon::Search, Style::Muted);
        ui.field(
            bounds.at(51, 12, 396, 32),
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
                    bounds.at(15, 55 + row * 42, 436, 41),
                    Navigation::Command,
                    &[choice],
                    active.then_some(0),
                );
                row += 1;
            }
        }
        if row == 0 {
            ui.text(
                bounds.at(19, 67, 411, 32),
                "No matching commands",
                Style::Muted,
            );
        }
    });
}
fn alert(ui: &mut Ui, s: &State) {
    ui.flow().w(550).h(145).center().layers(|ui, bounds| {
        if s.on("surfaces.closed") {
            ui.button(
                bounds.at(187, 51, 176, 38),
                "Show warning",
                "surfaces.open",
                Button::Normal,
            );
            return;
        }
        ui.surface(
            bounds.rect(),
            Surface::Alert,
            "Connection interrupted",
            "Your changes are saved locally. Retry when the network is available.",
            &[
                Choice::new("Dismiss", "surfaces.dismiss"),
                Choice::new("Retry", "surfaces.confirm"),
            ],
        );
    });
}
fn confirm_draft() -> Result<bool, String> {
    naru_ui::services::confirm(
        "Delete this draft?",
        "The draft and its unsent changes will be removed.",
        "Delete draft",
        "Cancel",
    )
}

fn dialog(ui: &mut Ui, s: &State) {
    ui.flow().w(544).h(218).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 14);
        ui.text(bounds.at(20, 12, 472, 34), "Drafts", Style::Heading);

        ui.icon(bounds.at(29, 70, 24, 24), Icon::Document, Style::Muted);
        ui.text(
            bounds.at(68, 63, 423, 39),
            if s.on("surfaces.done") {
                "No drafts"
            } else {
                "Monday meeting notes"
            },
            Style::Body,
        );
        if !s.on("surfaces.done") {
            ui.button(
                bounds.at(345, 136, 169, 36),
                "Delete draft",
                "surfaces.open",
                Button::Danger,
            );
        }
    });
}
fn sheet(ui: &mut Ui, s: &State) {
    ui.flow().w(506).h(222).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 13);
        ui.icon(bounds.at(22, 17, 21, 21), Icon::Folder, Style::Accent);
        ui.text(
            bounds.at(54, 13, 349, 32),
            "Field recordings",
            Style::Heading,
        );
        if s.on("surfaces.open") {
            ui.surface(
                bounds.at(20, 55, 466, 167),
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
                bounds.at(319, 159, 158, 37),
                "Archive folder",
                "surfaces.open",
                Button::Normal,
            );
        }
    });
}
fn popover(ui: &mut Ui, s: &State) {
    ui.flow().w(494).h(188).center().layers(|ui, bounds| {
        ui.button(
            bounds.at(2, 0, 148, 37),
            "Sort options",
            "surfaces.open",
            Button::Normal,
        );
        ui.text(bounds.at(169, 3, 325, 30), "12 documents", Style::Muted);
        if s.on("surfaces.open") {
            ui.surface(
                bounds.at(0, 45, 353, 143),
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
    });
}
fn hover_card(ui: &mut Ui, s: &State) {
    ui.flow().w(394).h(155).center().layers(|ui, bounds| {
        ui.token(bounds.at(0, 5, 35, 35), Token::Avatar, "JL", "");
        ui.button(
            bounds.at(47, 0, 227, 44),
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
                bounds.at(41, 49, 353, 106),
                Surface::HoverCard,
                "Jamie Lee",
                "Design systems
Maintainer · Available today",
                &[],
            );
        }
    });
}
fn tooltip(ui: &mut Ui, s: &State) {
    ui.flow().w(246).h(117).center().layers(|ui, bounds| {
        ui.button(
            bounds.at(48, 0, 150, 38),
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
                bounds.at(0, 45, 246, 72),
                Surface::Tooltip,
                "Duplicate document",
                "Create a copy in this folder.",
                &[],
            );
        }
    });
}
fn notification(ui: &mut Ui, s: &State) {
    ui.flow().w(526).h(185).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 11);
        ui.text(bounds.at(23, 16, 460, 32), "Exports", Style::Heading);
        ui.text(
            bounds.at(23, 52, 440, 30),
            "Quarterly report.pdf",
            Style::Muted,
        );
        if s.on("surfaces.closed") {
            ui.button(
                bounds.at(311, 127, 184, 36),
                "Export again",
                "surfaces.open",
                Button::Normal,
            );
        } else {
            ui.surface(
                bounds.at(150, 64, 358, 116),
                Surface::Notification,
                "Export complete",
                "The PDF is ready.",
                &[Choice::new("Dismiss", "surfaces.dismiss")],
            );
        }
    });
}
fn group(ui: &mut Ui, s: &State) {
    ui.flow().w(494).h(193).center().layers(|ui, bounds| {
        ui.surface(
            bounds.rect(),
            Surface::Group,
            "Workspace alerts",
            "Choose how to receive updates about shared documents.",
            &[],
        );
        let filled = ui.variant == Variant::Filled;
        if filled {
            ui.panel(bounds.at(18, 88, 286, 43), Fill::Card, 9);
        } else {
            ui.separator(bounds.at(18, 84, 458, 1));
        }
        ui.check(
            bounds.at(29, 92, 264, 35),
            "Notify me about mentions",
            "surfaces.group",
            s.on("surfaces.group"),
        );
        ui.text(
            bounds.at(18, 141, 458, 28),
            "This setting applies to this workspace.",
            if filled {
                Style::OnPrimary
            } else {
                Style::Muted
            },
        );
    });
}
fn empty(ui: &mut Ui, s: &State) {
    ui.flow().w(444).h(145).center().layers(|ui, bounds| {
        if s.on("surfaces.done") {
            ui.surface(
                bounds.rect(),
                Surface::Group,
                "Untitled collection",
                "Your new collection is ready.",
                &[Choice::new("Reset", "surfaces.clear")],
            );
        } else {
            ui.surface(
                bounds.rect(),
                Surface::Empty,
                "No saved collections",
                "Create a collection to keep related items together.",
                &[Choice::new("Create", "surfaces.confirm")],
            );
        }
    });
}
fn bubble(ui: &mut Ui, s: &State) {
    ui.flow().w(540).h(207).center().layers(|ui, bounds| {
        ui.token(bounds.at(0, 6, 44, 44), Token::Avatar, "AR", "");
        ui.surface(
            bounds.at(56, 0, 440, 99),
            Surface::Bubble,
            "Alex · 09:41",
            "The new icons are ready for review.",
            &[],
        );
        if s.on("surfaces.reply") {
            ui.surface(
                bounds.at(185, 113, 355, 94),
                Surface::Bubble,
                "You · Just now",
                "Thanks. I’ll review them today.",
                &[],
            );
        } else {
            ui.button(
                bounds.at(378, 125, 112, 34),
                "Reply",
                "surfaces.reply",
                Button::Normal,
            );
        }
    });
}
fn avatar(ui: &mut Ui, _: &State) {
    ui.flow().w(508).h(148).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        for (i, (initials, name)) in [
            ("AR", "Alex Rivera"),
            ("JL", "Jamie Lee"),
            ("SK", "Sam Kim"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 22 + i as i32 * 162;
            ui.token(bounds.at(x + 32, 23, 58, 58), Token::Avatar, initials, "");
            ui.text(bounds.at(x, 94, 142, 29), name, Style::Body);
        }
    });
}
fn badge(ui: &mut Ui, _: &State) {
    ui.flow().w(346).h(152).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 11);
        ui.text(bounds.at(18, 12, 305, 32), "Mailboxes", Style::Heading);
        ui.text(bounds.at(18, 54, 210, 34), "Inbox", Style::Body);
        ui.token(bounds.at(279, 56, 46, 29), Token::Badge, "24", "");
        ui.text(bounds.at(18, 96, 210, 34), "Drafts", Style::Body);
        ui.token(bounds.at(279, 98, 46, 29), Token::Badge, "3", "");
    });
}
fn tag(ui: &mut Ui, s: &State) {
    ui.flow().w(412).h(85).center().gap(14).children(|col| {
        col.heading("Active filters");
        col.slot(412, 40, |ui, bounds| {
            ui.row(bounds).gap(8).children(|row| {
                row.slot(118, 36, |ui, r| ui.token(r, Token::Tag, "Published", ""));
                if s.on("surfaces.closed") {
                    row.button("Add Design", "surfaces.open");
                } else {
                    row.slot(91, 36, |ui, r| ui.token(r, Token::Tag, "Design", ""));
                    row.button("Remove Design", "surfaces.dismiss");
                }
            })
        });
    });
}
fn marker(ui: &mut Ui, s: &State) {
    ui.flow().w(413).h(71).center().layers(|ui, bounds| {
        ui.text(bounds.at(0, 0, 413, 32), "Presence", Style::Heading);
        if s.on("surfaces.marker") {
            ui.panel(bounds.at(11, 49, 8, 8), Fill::Amber, 4);
            ui.text(bounds.at(26, 36, 150, 34), "Away", Style::Body);
        } else {
            ui.token(bounds.at(2, 36, 169, 34), Token::Marker, "Available", "");
        }
        ui.button(
            bounds.at(213, 36, 156, 35),
            "Change status",
            "surfaces.marker",
            Button::Normal,
        );
    });
}
fn shortcut(ui: &mut Ui, _: &State) {
    ui.flow().w(450).h(78).center().layers(|ui, bounds| {
        let names = if cfg!(target_os = "macos") {
            ["\u{2318}", "\u{21e7}", "P"]
        } else {
            ["Ctrl", "Shift", "P"]
        };
        ui.panel(bounds.rect(), Fill::Sidebar, 10);
        ui.text(
            bounds.at(18, 19, 172, 36),
            "Command palette",
            Style::Heading,
        );
        for (i, name) in names.into_iter().enumerate() {
            ui.token(
                bounds.at(196 + i as i32 * 76, 20, 65, 34),
                Token::Shortcut,
                name,
                "",
            );
        }
    });
}
fn link(ui: &mut Ui, s: &State) {
    ui.flow().w(425).h(129).center().gap(9).children(|col| {
        col.heading("Resources");
        col.slot(425, 42, |ui, r| {
            ui.token(
                r,
                Token::Link,
                "Keyboard accessibility guide",
                "surfaces.open",
            )
        });
        if s.on("surfaces.open") {
            col.slot(425, 36, |ui, r| {
                ui.text(
                    r,
                    "Use Tab to navigate and Space to activate.",
                    Style::Muted,
                )
            });
        }
    });
}
fn attachment(ui: &mut Ui, s: &State) {
    ui.flow().w(438).h(145).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.text(bounds.at(20, 12, 388, 30), "Release notes", Style::Heading);
        if s.on("surfaces.closed") {
            ui.button(
                bounds.at(20, 65, 198, 37),
                "Attach summary",
                "surfaces.open",
                Button::Normal,
            );
        } else {
            ui.token(
                bounds.at(18, 59, 284, 40),
                Token::Attachment,
                "summary.pdf",
                "",
            );
            ui.button(
                bounds.at(309, 59, 105, 40),
                "Remove",
                "surfaces.dismiss",
                Button::Normal,
            );
        }
    });
}
fn spinner(ui: &mut Ui, s: &State) {
    ui.flow().w(388).h(119).center().layers(|ui, bounds| {
        let phase = s.get("phase").parse().unwrap_or(0);
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.activity_with_color(
            bounds.at(22, 30, 53, 52),
            Activity::Spinner,
            phase,
            if s.on("alternate") {
                Fill::Secondary
            } else {
                Fill::Blue
            },
        );
        ui.text(
            bounds.at(88, 27, 271, 32),
            "Syncing documents",
            Style::Heading,
        );
        ui.button(
            bounds.at(88, 69, 112, 34),
            if s.on("paused") { "Resume" } else { "Pause" },
            "surfaces.pause",
            Button::Normal,
        );
        ui.button(
            bounds.at(210, 69, 140, 34),
            "Next frame",
            "surfaces.frame",
            Button::Normal,
        );
    });
}
fn skeleton(ui: &mut Ui, s: &State) {
    ui.flow().w(494).h(145).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        if s.on("surfaces.loaded") {
            ui.token(bounds.at(18, 18, 46, 46), Token::Avatar, "AR", "");
            ui.text(bounds.at(82, 21, 345, 27), "Alex Rivera", Style::Heading);
            ui.text(bounds.at(82, 54, 345, 26), "Design systems", Style::Muted);
        } else {
            ui.activity(bounds.at(18, 18, 46, 46), Activity::Skeleton, 0);
            ui.activity(bounds.at(82, 26, 220, 18), Activity::Skeleton, 0);
            ui.activity(bounds.at(82, 59, 151, 13), Activity::Skeleton, 0);
        }
        ui.button(
            bounds.at(322, 101, 151, 32),
            if s.on("surfaces.loaded") {
                "Show placeholder"
            } else {
                "Load content"
            },
            "surfaces.loaded",
            Button::Normal,
        );
    });
}
fn shimmer(ui: &mut Ui, s: &State) {
    ui.flow().w(454).h(168).center().layers(|ui, bounds| {
        let phase = s.get("phase").parse().unwrap_or(0);
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.activity(bounds.at(19, 22, 110, 86), Activity::Shimmer, phase);
        ui.activity(bounds.at(147, 30, 270, 18), Activity::Shimmer, phase);
        ui.activity(
            bounds.at(147, 66, 205, 13),
            Activity::Shimmer,
            (phase + 2) % 12,
        );
        ui.activity(
            bounds.at(147, 93, 245, 13),
            Activity::Shimmer,
            (phase + 4) % 12,
        );
        ui.button(
            bounds.at(306, 123, 112, 33),
            if s.on("paused") { "Resume" } else { "Pause" },
            "surfaces.pause",
            Button::Normal,
        );
    });
}
fn disclosure(ui: &mut Ui, s: &State) {
    ui.flow().w(472).h(132).center().layers(|ui, bounds| {
        let expanded = s.on("surfaces.disclosure");
        ui.panel(
            bounds.at(0, 0, 472, if expanded { 132 } else { 58 }),
            Fill::Sidebar,
            11,
        );
        ui.disclosure(
            bounds.at(10, 9, 452, 40),
            "File details",
            "surfaces.disclosure",
            expanded,
        );
        if expanded {
            ui.description_list(
                bounds.at(32, 57, 405, 64),
                &[("Format", "PDF"), ("Size", "1.4 MB")],
            );
        }
    });
}
fn accordion(ui: &mut Ui, s: &State) {
    ui.flow().w(474).h(201).center().layers(|ui, bounds| {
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
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.accordion(
            bounds.at(12, 10, 450, 180),
            &choices,
            selected,
            selected.map_or("", |i| details[i]),
        );
    });
}
fn carousel(ui: &mut Ui, s: &State) {
    ui.flow().w(560).h(112).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.text(
            bounds.at(20, 10, 520, 30),
            "Recent collections",
            Style::Muted,
        );
        let current = s.get("surfaces.slide").parse().unwrap_or(0);
        ui.carousel(
            bounds.at(20, 51, 520, 40),
            &["Research", "Planning", "Resources"],
            current,
            "surfaces.previous",
            "surfaces.next",
        );
    });
}
pub fn action(s: &mut State, a: &str, interactive: bool) -> bool {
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
        "surfaces.open" if s.page == "ui.dialog" && interactive => match confirm_draft() {
            Ok(true) => {
                s.set("surfaces.done", "1");
                s.status = "Draft deleted".into();
            }
            Ok(false) => {
                s.status = "Cancelled".into();
            }
            Err(error) => {
                s.status = error;
            }
        },
        "surfaces.open" if s.page == "ui.dialog" => {
            s.status = "System confirmation requires an interactive session".into();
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
