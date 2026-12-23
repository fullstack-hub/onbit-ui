use crate::Demo;
use onbit_ui::{
    widgets::{CarouselSlide, Choice, Surface, Token},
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

fn tabs(ui: &mut Ui, s: &State) {
    ui.flow().w(524).h(154).center().layers(|ui, bounds| {
        let selected = s
            .get("surfaces.nav")
            .parse::<usize>()
            .unwrap_or(0)
            .min(if s.on("setting.0") { 1 } else { 2 });
        let choices = [
            Choice::new("Overview", nav("0")),
            Choice::new("Activity", nav("1")),
            Choice::new("Members", nav("2")),
        ];
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        panels::Tabs::new(&choices)
            .limit(if s.on("setting.0") { 2 } else { usize::MAX })
            .selected(Some(selected))
            .inset(if s.on("setting.1") { 12 } else { 0 })
            .show(ui, bounds.at(17, 17, 495, 35));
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
            Choice::new("New document", nav("0")),
            Choice::new("Duplicate", nav("1")),
            Choice::new("Export", nav("2")),
        ];
        ui.panel(bounds.at(0, 0, 544, 121), Fill::Sidebar, 12);
        ui.icon(bounds.at(19, 14, 23, 23), Icon::Document, Style::Accent);
        ui.text(bounds.at(50, 10, 475, 30), "Meeting notes", Style::Heading);
        panels::Toolbar::new(&choices)
            .limit(if s.on("setting.0") { 2 } else { usize::MAX })
            .selected(None)
            .inset(if s.on("setting.1") { 12 } else { 0 })
            .show(ui, bounds.at(17, 53, 510, 38));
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
        let selected = s
            .get("surfaces.nav")
            .parse::<usize>()
            .unwrap_or(0)
            .min(if s.on("setting.0") { 1 } else { 2 });
        let choices = [
            Choice::new("Library", nav("0")),
            Choice::new("Favorites", nav("1")),
            Choice::new("Archive", nav("2")),
        ];
        ui.panel(bounds.rect(), Fill::Line, 12);
        ui.panel(bounds.at(1, 1, 554, 176), Fill::Card, 11);
        ui.panel(bounds.at(1, 1, 187, 176), Fill::Sidebar, 11);
        ui.text(bounds.at(21, 12, 155, 28), "Workspace", Style::Muted);
        panels::Sidebar::new(&choices)
            .limit(if s.on("setting.0") { 2 } else { usize::MAX })
            .selected(Some(selected))
            .inset(if s.on("setting.1") { 12 } else { 0 })
            .show(ui, bounds.at(12, 46, 161, 111));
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
            Choice::new("Workspace", nav("0")),
            Choice::new("Research", nav("1")),
            Choice::new("Interview notes", nav("2")),
        ];
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        ui.icon(bounds.at(23, 16, 22, 22), Icon::Folder, Style::Accent);
        panels::Breadcrumb::new(&path)
            .skip(if s.on("setting.0") { 1 } else { 0 })
            .selected(Some(if s.on("setting.0") {
                depth.saturating_sub(1)
            } else {
                depth
            }))
            .inset(if s.on("setting.1") { 12 } else { 0 })
            .show(ui, bounds.at(54, 10, 453, 38));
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
            open_action(),
            Button::Normal,
        );
        if s.on("surfaces.open") {
            let selected = s
                .get("surfaces.nav")
                .parse::<usize>()
                .unwrap_or(0)
                .min(if s.on("setting.0") { 1 } else { 2 });
            let choices = [
                Choice::new("List", nav("0")),
                Choice::new("Grid", nav("1")),
                Choice::new("Details", nav("2")),
            ];
            ui.panel(bounds.at(8, 42, 236, 142), Fill::Line, 10);
            ui.panel(bounds.at(9, 43, 234, 140), Fill::Card, 9);
            panels::Menu::new(&choices)
                .limit(if s.on("setting.0") { 2 } else { usize::MAX })
                .selected(Some(selected))
                .inset(if s.on("setting.1") { 12 } else { 0 })
                .show(ui, bounds.at(16, 53, 220, 120));
        }
    });
}
fn command(ui: &mut Ui, s: &State) {
    ui.flow().w(466).h(203).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Line, 13);
        ui.panel(bounds.at(1, 1, 464, 201), Fill::Card, 12);
        panels::Command::new(&[])
            .search_icon(!s.on("setting.0"))
            .show_search_field(
                ui,
                bounds.at(19, 12, 428, 32),
                "Find a command",
                "surfaces.query",
            );
        let query = s.get("surfaces.query").to_lowercase();
        let choices = [
            (Choice::new("Open document", nav("0")), 0),
            (Choice::new("Find references", nav("1")), 1),
            (Choice::new("Open settings", nav("2")), 2),
        ];
        let mut row = 0;
        for (choice, i) in choices {
            if choice.label.to_lowercase().contains(&query) {
                let active = s.get("surfaces.nav").parse() == Ok(i);
                panels::Command::new(&[choice])
                    .selected(active.then_some(0))
                    .inset(if s.on("setting.1") { 12 } else { 0 })
                    .show(ui, bounds.at(15, 55 + row * 42, 436, 41));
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
                open_action(),
                Button::Normal,
            );
            return;
        }
        let actions = [
            Choice::new("Dismiss", dismiss_action()),
            Choice::new("Retry", confirm_action()),
        ];
        let mut alert = panels::Alert::new("Connection interrupted")
            .body("Your changes are saved locally. Retry when the network is available.")
            .actions(&actions)
            .action_limit(if s.on("setting.0") { 1 } else { usize::MAX })
            .show_body(!s.on("setting.1"));
        if s.on("setting.2") {
            // Screen readers speak the alert when it appears or changes.
            alert = alert.live("connection", Politeness::Assertive);
        }
        alert.show(ui, bounds.rect());
    });
}
fn confirm_draft() -> Result<bool, String> {
    panels::Dialog::new("Delete this draft?")
        .message("The draft and its unsent changes will be removed.")
        .confirm_label("Delete draft")
        .cancel_label("Cancel")
        .confirm()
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
            panels::Dialog::new("Delete this draft?")
                .trigger_style(if s.on("setting.0") {
                    Button::Normal
                } else {
                    Button::Danger
                })
                .show_trigger(
                    ui,
                    bounds.at(345, 136, 169, 36),
                    if s.on("setting.1") {
                        "Delete"
                    } else {
                        "Delete draft"
                    },
                    open_action(),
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
            panels::Sheet::new("Archive this folder")
                .body("You can restore the folder later from the archive.")
                .actions(&[
                    Choice::new("Cancel", dismiss_action()),
                    Choice::new("Archive", confirm_action()),
                ])
                .show_body(!s.on("setting.1"))
                .width(if s.on("setting.0") { 396 } else { 466 })
                .show(ui, bounds.at(20, 55, 466, 167));
        } else {
            ui.button(
                bounds.at(319, 159, 158, 37),
                "Archive folder",
                open_action(),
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
            open_action(),
            Button::Normal,
        );
        ui.text(bounds.at(169, 3, 325, 30), "12 documents", Style::Muted);
        if s.on("surfaces.open") {
            panels::Popover::new("Sort by")
                .body(if s.on("surfaces.done") {
                    "Current order  /  Modified"
                } else {
                    "Current order  /  Name"
                })
                .actions(&[
                    Choice::new("Name", dismiss_action()),
                    Choice::new("Modified", confirm_action()),
                ])
                .show_body(!s.on("setting.1"))
                .offset_x(if s.on("setting.0") { 141 } else { 0 })
                .show(ui, bounds.at(0, 45, 353, 143));
        }
    });
}
fn hover_card(ui: &mut Ui, s: &State) {
    ui.flow().w(394).h(155).center().layers(|ui, bounds| {
        ui.token(bounds.at(0, 5, 35, 35), Token::Avatar, "JL", None);
        panels::HoverCard::new("Jamie Lee")
            .trigger_style(if s.on("setting.1") {
                Button::Primary
            } else {
                Button::Row
            })
            .hover_enabled(
                !s.on("setting.0"),
                "surfaces.open",
                Action::set("surfaces.open", "0"),
            )
            .show_trigger(ui, bounds.at(47, 0, 227, 44), "Jamie Lee", open_action());
        if s.on("surfaces.open") {
            panels::HoverCard::new("Jamie Lee")
                .body(
                    "Design systems
Maintainer · Available today",
                )
                .actions(&[])
                .show(ui, bounds.at(41, 49, 353, 106));
        }
    });
}
fn tooltip(ui: &mut Ui, s: &State) {
    ui.flow().w(246).h(117).center().layers(|ui, bounds| {
        panels::Tooltip::new("Duplicate")
            .trigger_style(if s.on("setting.1") {
                Button::Primary
            } else {
                Button::Normal
            })
            .hover_enabled(
                !s.on("setting.0"),
                "surfaces.open",
                Action::set("surfaces.open", "0"),
            )
            .show_trigger(ui, bounds.at(48, 0, 150, 38), "Duplicate", open_action());
        if s.on("surfaces.open") {
            panels::Tooltip::new("Duplicate document")
                .body("Create a copy in this folder.")
                .actions(&[])
                .show(ui, bounds.at(0, 45, 246, 72));
        }
    });
}
fn notification(ui: &mut Ui, s: &State) {
    ui.flow().w(526).h(224).center().layers(|ui, bounds| {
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
                open_action(),
                Button::Normal,
            );
        } else {
            panels::Notification::new("Export complete")
                .body("The PDF is ready.")
                .actions(&[Choice::new("Dismiss", dismiss_action())])
                .show_body(!s.on("setting.1"))
                .offset_x(if s.on("setting.0") { -132 } else { 0 })
                .show(ui, bounds.at(150, 92, 358, 116));
        }
    });
}
fn group(ui: &mut Ui, s: &State) {
    ui.flow().w(494).h(193).center().layers(|ui, bounds| {
        panels::Group::new("Workspace alerts")
            .body("Choose how to receive updates about shared documents.")
            .show_body(!s.on("setting.0"))
            .actions(&[])
            .show_title(!s.on("setting.1"))
            .show(ui, bounds.rect());
        let filled = ui.variant == Variant::Filled;
        if filled {
            ui.panel(bounds.at(18, 88, 286, 43), Fill::Card, 9);
        } else {
            ui.separator(bounds.at(18, 84, 458, 1));
        }
        ui.check(
            bounds.at(29, 92, 264, 35),
            "Notify me about mentions",
            Action::toggle("surfaces.group").id("surfaces.group"),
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
                &[Choice::new("Reset", clear_action())],
            );
        } else {
            let choices = [Choice::new("Create", confirm_action())];
            tokens::Empty::new("No saved collections")
                .body("Create a collection to keep related items together.")
                .actions(if s.on("setting.0") { &[] } else { &choices })
                .show(ui, bounds.rect());
        }
    });
}
fn bubble(ui: &mut Ui, s: &State) {
    ui.flow().w(540).h(207).center().layers(|ui, bounds| {
        if !s.on("setting.0") {
            ui.token(bounds.at(0, 6, 44, 44), Token::Avatar, "AR", None);
        }
        tokens::Bubble::new("Alex · 09:41")
            .body("The new icons are ready for review.")
            .show(ui, bounds.at(56, 0, 440, 99));
        if s.on("surfaces.reply") {
            tokens::Bubble::new("You · Just now")
                .body("Thanks. I’ll review them today.")
                .show(ui, bounds.at(185, 113, 355, 94));
        } else {
            ui.button(
                bounds.at(378, 125, 112, 34),
                "Reply",
                reply_action(),
                Button::Normal,
            );
        }
    });
}
fn avatar(ui: &mut Ui, s: &State) {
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
            tokens::Avatar::new(initials)
                .radius(if s.on("setting.1") { 12 } else { 29 })
                .show(
                    ui,
                    bounds.at(x + 42, if s.on("setting.0") { 45 } else { 23 }, 58, 58),
                );
            if !s.on("setting.0") {
                ui.centered_text(bounds.at(x, 94, 142, 29), name, Style::Body);
            }
        }
    });
}
fn badge(ui: &mut Ui, s: &State) {
    ui.flow().w(346).h(152).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 11);
        ui.text(bounds.at(18, 12, 305, 32), "Mailboxes", Style::Heading);
        ui.text(bounds.at(18, 54, 210, 34), "Inbox", Style::Body);
        tokens::Badge::new(24)
            .max(if s.on("setting.0") { 9 } else { 99 })
            .show(ui, bounds.at(279, 56, 46, 29));
        ui.text(bounds.at(18, 96, 210, 34), "Drafts", Style::Body);
        tokens::Badge::new(3).show(ui, bounds.at(279, 98, 46, 29));
    });
}
fn tag(ui: &mut Ui, s: &State) {
    ui.flow().w(412).h(85).center().gap(14).children(|col| {
        col.heading("Active filters");
        col.slot(412, 40, |ui, bounds| {
            ui.row(bounds).gap(8).children(|row| {
                row.slot(92, 36, |ui, r| tokens::Tag::new("Published").show(ui, r));
                if s.on("surfaces.closed") {
                    row.button("Add Design").action(open_action());
                } else {
                    row.slot(91, 36, |ui, r| {
                        tokens::Tag::new("Design")
                            .remove(if s.on("setting.0") {
                                None
                            } else {
                                Some(dismiss_action())
                            })
                            .show(ui, r)
                    });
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
            tokens::Marker::new("Available").show(ui, bounds.at(2, 36, 169, 34));
        }
        if !s.on("setting.0") {
            ui.button(
                bounds.at(213, 36, 156, 35),
                "Change status",
                marker_action(),
                Button::Normal,
            );
        }
    });
}
fn shortcut(ui: &mut Ui, s: &State) {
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
            if s.on("setting.0") && i == 1 {
                continue;
            }
            tokens::Shortcut::new(name).show(ui, bounds.at(196 + i as i32 * 76, 20, 65, 34));
        }
    });
}
fn link(ui: &mut Ui, s: &State) {
    ui.flow().w(425).h(129).center().gap(9).children(|col| {
        col.heading("Resources");
        col.slot(425, 42, |ui, r| {
            tokens::Link::new("Keyboard accessibility guide")
                .action(if s.on("setting.0") {
                    None
                } else {
                    Some(open_action())
                })
                .show(ui, r)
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
                open_action(),
                Button::Normal,
            );
        } else {
            tokens::Attachment::new("summary.pdf").show(ui, bounds.at(18, 59, 284, 40));
            if !s.on("setting.0") {
                ui.button(
                    bounds.at(309, 59, 105, 40),
                    "Remove",
                    dismiss_action(),
                    Button::Normal,
                );
            }
        }
    });
}
fn spinner(ui: &mut Ui, s: &State) {
    ui.flow().w(388).h(119).center().layers(|ui, bounds| {
        let phase = s.get("phase").parse().unwrap_or(0);
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        tokens::Spinner::new()
            .phase(phase)
            .color(if s.on("alternate") {
                Fill::Secondary
            } else {
                Fill::Blue
            })
            .show(
                ui,
                if s.on("setting.0") {
                    bounds.at(31, 39, 35, 34)
                } else {
                    bounds.at(22, 30, 53, 52)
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
            pause_action(),
            Button::Normal,
        );
        ui.button(
            bounds.at(210, 69, 140, 34),
            "Next frame",
            frame_action(),
            Button::Normal,
        );
    });
}
fn skeleton(ui: &mut Ui, s: &State) {
    ui.flow().w(494).h(145).center().layers(|ui, bounds| {
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        if s.on("surfaces.loaded") {
            ui.token(bounds.at(18, 18, 46, 46), Token::Avatar, "AR", None);
            ui.text(bounds.at(82, 21, 345, 27), "Alex Rivera", Style::Heading);
            ui.text(bounds.at(82, 54, 345, 26), "Design systems", Style::Muted);
        } else {
            if !s.on("setting.0") {
                tokens::Skeleton::new()
                    .phase(0)
                    .show(ui, bounds.at(18, 18, 46, 46));
            }
            tokens::Skeleton::new()
                .phase(0)
                .show(ui, bounds.at(82, 26, 220, 18));
            tokens::Skeleton::new()
                .phase(0)
                .show(ui, bounds.at(82, 59, 151, 13));
        }
        ui.button(
            bounds.at(322, 101, 151, 32),
            if s.on("surfaces.loaded") {
                "Show placeholder"
            } else {
                "Load content"
            },
            loaded_action(),
            Button::Normal,
        );
    });
}
fn shimmer(ui: &mut Ui, s: &State) {
    ui.flow().w(454).h(168).center().layers(|ui, bounds| {
        let phase = s.get("phase").parse().unwrap_or(0);
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        tokens::Shimmer::new()
            .phase(phase)
            .show(ui, bounds.at(19, 22, 110, 86));
        tokens::Shimmer::new()
            .phase(phase)
            .show(ui, bounds.at(147, 30, 270, 18));
        tokens::Shimmer::new()
            .phase(if s.on("setting.0") {
                phase
            } else {
                (phase + 2) % 12
            })
            .show(ui, bounds.at(147, 66, 205, 13));
        tokens::Shimmer::new()
            .phase(if s.on("setting.0") {
                phase
            } else {
                (phase + 4) % 12
            })
            .show(ui, bounds.at(147, 93, 245, 13));
        ui.button(
            bounds.at(306, 123, 112, 33),
            if s.on("paused") { "Resume" } else { "Pause" },
            pause_action(),
            Button::Normal,
        );
    });
}
fn disclosure(ui: &mut Ui, s: &State) {
    ui.flow().w(472).h(132).center().layers(|ui, bounds| {
        let expanded = s.on("surfaces.disclosure") != s.on("setting.0");
        ui.panel(
            bounds.at(0, 0, 472, if expanded { 132 } else { 58 }),
            Fill::Sidebar,
            11,
        );
        tokens::Disclosure::new("File details", disclosure_action())
            .expanded(expanded)
            .show(ui, bounds.at(10, 9, 452, 40));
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
            Choice::new("Getting started", accordion_action("0")),
            Choice::new("Keyboard", accordion_action("1")),
            Choice::new("Accessibility", accordion_action("2")),
        ];
        let selected = s
            .get("surfaces.accordion")
            .parse::<usize>()
            .ok()
            .filter(|&i| i < if s.on("setting.0") { 2 } else { 3 });
        let details = [
            "Choose a component to try it and read its Rust source.",
            "Use Tab to move through controls and Enter to activate.",
            "Labels are exposed to the platform accessibility tree.",
        ];
        ui.panel(bounds.rect(), Fill::Sidebar, 12);
        tokens::Accordion::new(if s.on("setting.0") {
            &choices[..2]
        } else {
            &choices[..]
        })
        .selected(selected)
        .body(selected.map_or("", |i| details[i]))
        .show(ui, bounds.at(12, 10, 450, 180));
    });
}
pub(super) fn landscape_images() -> &'static [onbit_ui::media::Raster; 3] {
    static IMAGES: std::sync::OnceLock<[onbit_ui::media::Raster; 3]> = std::sync::OnceLock::new();
    IMAGES.get_or_init(|| {
        std::array::from_fn(|scene| {
            let palettes: [[u32; 6]; 3] = [
                [0x172e4a, 0xe79b78, 0xffd6a0, 0x576780, 0x294b5a, 0x376b76],
                [0x282650, 0xc582aa, 0xffd7bc, 0x75678a, 0x3c4467, 0x756a93],
                [0x17444f, 0xd3c393, 0xffe8b1, 0x668982, 0x31595a, 0x457879],
            ];
            let p = palettes[scene];
            let mix = |a: u32, b: u32, t: f32| -> u32 {
                [16, 8, 0].into_iter().fold(0, |v, shift| {
                    let x = ((a >> shift) & 255) as f32;
                    let y = ((b >> shift) & 255) as f32;
                    v | ((x + (y - x) * t).clamp(0., 255.) as u32) << shift
                })
            };
            let (width, height) = (800usize, 400usize);
            let sun_x = [225., 85., 245.][scene];
            let sun_y = [44., 40., 35.][scene];
            let pixels = (0..height)
                .flat_map(|y| {
                    (0..width).map(move |x| {
                        let (xf, yf) = ((x as f32 + 0.5) * 0.4, (y as f32 + 0.5) * 0.4);
                        let horizon = 105.;
                        let far = 83.
                            - ((xf * 0.025 + scene as f32).sin() * 13. + (xf * 0.055).sin() * 7.);
                        let near = 100.
                            - ((xf * 0.018 + 1.7 + scene as f32).sin() * 11.
                                + (xf * 0.043).sin() * 4.);
                        if yf > horizon {
                            let base = mix(p[5], p[0], ((yf - horizon) / 90.).min(0.65));
                            let reflection = (1.
                                - (xf - sun_x).abs() / (12. + (yf - horizon) * 0.35))
                                .clamp(0., 1.);
                            let ripple = ((yf * 1.7 + xf * 0.08).sin() * 0.5 + 0.5).powi(6);
                            mix(base, p[2], reflection * ripple * 0.55)
                        } else {
                            let sky = mix(p[0], p[1], (yf / horizon).clamp(0., 1.));
                            let radius = (xf - sun_x).hypot(yf - sun_y);
                            let disk = mix(sky, p[2], ((13.3 - radius) / 0.6).clamp(0., 1.));
                            let mountains =
                                mix(disk, p[3], ((yf - far + 0.35) / 0.7).clamp(0., 1.));
                            mix(mountains, p[4], ((yf - near + 0.35) / 0.7).clamp(0., 1.))
                        }
                    })
                })
                .collect();
            onbit_ui::media::Raster::from_rgb(width, height, pixels).unwrap()
        })
    })
}
fn carousel(ui: &mut Ui, s: &State) {
    ui.flow().w(404).h(240).center().layers(|ui, bounds| {
        let images = landscape_images();
        let slides = [
            CarouselSlide {
                title: "Alpine dusk",
                image: &images[0],
            },
            CarouselSlide {
                title: "Violet coast",
                image: &images[1],
            },
            CarouselSlide {
                title: "Emerald lake",
                image: &images[2],
            },
        ];
        let current = s.get("surfaces.slide").parse().unwrap_or(0);
        Carousel::new()
            .arrows_inside(s.on("setting.0"))
            .show_page(!s.on("setting.1"))
            .show_caption(!s.on("hide_caption"))
            .slide_ms(280)
            .autoplay_ms(s.get("interval_ms").parse().unwrap_or(0))
            .show(
                ui,
                bounds.rect(),
                &slides,
                current,
                previous_action(),
                next_action(),
            );
    });
}

fn nav(value: &'static str) -> Action {
    Action::new(move |s: &mut State| {
        s.set("surfaces.nav", value);
        let i = value.parse::<usize>().unwrap();
        if s.page == "ui.menu" {
            s.set("surfaces.open", "0");
            s.status = ["List view", "Grid view", "Details view"][i].into();
        } else if s.page == "ui.command" {
            s.status = ["Open document", "Find references", "Open settings"][i].into();
        }
    })
    .id(format!("surfaces.nav:{value}"))
}
fn accordion_action(value: &'static str) -> Action {
    Action::new(move |s: &mut State| {
        let next = if s.get("surfaces.accordion") == value {
            ""
        } else {
            value
        };
        s.set("surfaces.accordion", next);
    })
    .id(format!("surfaces.accordion:{value}"))
}
fn open_action() -> Action {
    Action::new(|s: &mut State| {
        if s.page == "ui.dialog" {
            if s.interactive {
                match confirm_draft() {
                    Ok(true) => {
                        s.set("surfaces.done", "1");
                        s.status = "Draft deleted".into();
                    }
                    Ok(false) => s.status = "Cancelled".into(),
                    Err(e) => s.status = e,
                }
            } else {
                s.status = "System confirmation requires an interactive session".into();
            }
        } else {
            if matches!(s.page.as_str(), "ui.menu" | "ui.popover" | "ui.link") {
                s.toggle("surfaces.open");
            } else {
                s.set("surfaces.open", "1");
            }
            s.set("surfaces.closed", "0");
            s.status.clear();
        }
    })
    .id("surfaces.open")
}
fn dismiss_action() -> Action {
    Action::new(|s: &mut State| {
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
    })
    .id("surfaces.dismiss")
}
fn confirm_action() -> Action {
    Action::new(|s: &mut State| {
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
    })
    .id("surfaces.confirm")
}
fn clear_action() -> Action {
    Action::set("surfaces.done", "0").id("surfaces.clear")
}
fn reply_action() -> Action {
    Action::toggle("surfaces.reply").id("surfaces.reply")
}
fn marker_action() -> Action {
    Action::toggle("surfaces.marker").id("surfaces.marker")
}
fn pause_action() -> Action {
    Action::toggle("paused").id("surfaces.pause")
}
fn loaded_action() -> Action {
    Action::toggle("surfaces.loaded").id("surfaces.loaded")
}
fn disclosure_action() -> Action {
    Action::toggle("surfaces.disclosure").id("surfaces.disclosure")
}
fn frame_action() -> Action {
    Action::new(|s: &mut State| {
        let phase: usize = s.get("phase").parse().unwrap_or(0);
        s.set("phase", ((phase % 24 + 1) % 24).to_string());
    })
    .id("surfaces.frame")
}
fn slide(offset: usize, id: &'static str) -> Action {
    Action::new(move |s: &mut State| {
        let index: usize = s.get("surfaces.slide").parse().unwrap_or(0);
        s.set("surfaces.slide", ((index % 3 + offset) % 3).to_string());
    })
    .id(id)
}
fn previous_action() -> Action {
    slide(2, "surfaces.previous")
}
fn next_action() -> Action {
    slide(1, "surfaces.next")
}

pub fn tick(s: &mut State) {
    if !s.on("paused") {
        frame_action().run(s);
    }
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.tabs" => &["Two tabs", "Inset items"],
        "ui.toolbar" => &["Hide export", "Inset items"],
        "ui.breadcrumb" => &["Hide root", "Inset items"],
        "ui.sidebar" => &["Hide archive", "Inset items"],
        "ui.menu" => &["Hide details", "Inset items"],
        "ui.command" => &["Hide search icon", "Inset items"],
        "ui.alert" => &["Hide retry", "Hide description", "Read aloud"],
        "ui.dialog" => &["Neutral button", "Short trigger label"],
        "ui.sheet" => &["Narrow sheet", "Hide description"],
        "ui.popover" => &["Align right", "Hide description"],
        "ui.hover_card" => &["Click only", "Emphasize trigger"],
        "ui.tooltip" => &["Click only", "Emphasize trigger"],
        "ui.notification" => &["Align left", "Hide description"],
        "ui.group" => &["Hide description", "Hide title"],
        _ => &[],
    }
}

pub(super) fn extra_settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.empty" => &["Hide action"],
        "ui.bubble" => &["Hide avatar"],
        "ui.avatar" => &["Hide names", "Rounded square"],
        "ui.badge" => &["Cap at 9"],
        "ui.tag" => &["Lock tag"],
        "ui.marker" => &["Read only"],
        "ui.shortcut" => &["Hide shift"],
        "ui.link" => &["Disable link"],
        "ui.attachment" => &["Prevent removal"],
        "ui.spinner" => &["Small indicator"],
        "ui.skeleton" => &["Hide avatar"],
        "ui.shimmer" => &["Sync phases"],
        "ui.disclosure" => &["Start expanded"],
        "ui.accordion" => &["Two sections"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carousel_wraps_and_accordion_toggles() {
        let mut s = State::default();
        previous_action().run(&mut s);
        assert_eq!(s.get("surfaces.slide"), "2");
        next_action().run(&mut s);
        assert_eq!(s.get("surfaces.slide"), "0");
        accordion_action("1").run(&mut s);
        assert_eq!(s.get("surfaces.accordion"), "1");
        accordion_action("1").run(&mut s);
        assert_eq!(s.get("surfaces.accordion"), "");
    }
    #[test]
    fn animation_tick_respects_pause() {
        let mut s = State::default();
        tick(&mut s);
        assert_eq!(s.get("phase"), "1");
        s.set("paused", "1");
        tick(&mut s);
        assert_eq!(s.get("phase"), "1");
    }
    #[test]
    fn landscapes_are_distinct() {
        let images = landscape_images();
        assert_ne!(images[0], images[1]);
        assert_ne!(images[1], images[2]);
        assert_ne!(images[0], images[2]);
    }
}
