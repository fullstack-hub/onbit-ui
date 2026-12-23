fn tabs(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Overview", Action::set("surfaces.nav", "0")),
        Choice::new("Activity", Action::set("surfaces.nav", "1")),
        Choice::new("Members", Action::set("surfaces.nav", "2")),
    ];
    let selected = s
        .get("surfaces.nav")
        .parse::<usize>()
        .unwrap_or(0)
        .min(if s.on("setting.0") { 1 } else { 2 });
    panels::Tabs::new(&choices)
        .limit(if s.on("setting.0") { 2 } else { usize::MAX })
        .selected(Some(selected))
        .inset(if s.on("setting.1") { 12 } else { 0 })
        .show(ui, [0, 0, 495, 35]);
}

fn toolbar(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("New document", Action::set("surfaces.nav", "0")),
        Choice::new("Duplicate", Action::set("surfaces.nav", "1")),
        Choice::new("Export", Action::set("surfaces.nav", "2")),
    ];
    panels::Toolbar::new(&choices)
        .limit(if s.on("setting.0") { 2 } else { usize::MAX })
        .selected(None)
        .inset(if s.on("setting.1") { 12 } else { 0 })
        .show(ui, [0, 0, 510, 38]);
}

fn sidebar(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new("Library", Action::set("surfaces.nav", "0")),
        Choice::new("Favorites", Action::set("surfaces.nav", "1")),
        Choice::new("Archive", Action::set("surfaces.nav", "2")),
    ];
    let selected = s.get("surfaces.nav").parse::<usize>().unwrap_or(0).min(2);
    panels::Sidebar::new(&choices)
        .limit(if s.on("setting.0") { 2 } else { usize::MAX })
        .selected(Some(selected.min(if s.on("setting.0") { 1 } else { 2 })))
        .inset(if s.on("setting.1") { 12 } else { 0 })
        .show(ui, [0, 0, 161, 111]);
}

fn breadcrumb(ui: &mut Ui, s: &State) {
    let path = [
        Choice::new("Workspace", Action::set("surfaces.nav", "0")),
        Choice::new("Research", Action::set("surfaces.nav", "1")),
        Choice::new("Interview notes", Action::set("surfaces.nav", "2")),
    ];
    let depth = s.get("surfaces.nav").parse::<usize>().unwrap_or(2).min(2);
    panels::Breadcrumb::new(&path)
        .skip(if s.on("setting.0") { 1 } else { 0 })
        .selected(Some(if s.on("setting.0") {
            depth.saturating_sub(1)
        } else {
            depth
        }))
        .inset(if s.on("setting.1") { 12 } else { 0 })
        .show(ui, [0, 0, 453, 38]);
}

fn menu(ui: &mut Ui, s: &State) {
    let items = [
        Choice::new("List", Action::set("surfaces.nav", "0")),
        Choice::new("Grid", Action::set("surfaces.nav", "1")),
        Choice::new("Details", Action::set("surfaces.nav", "2")),
    ];
    let current = s
        .get("surfaces.nav")
        .parse::<usize>()
        .unwrap_or(0)
        .min(if s.on("setting.0") { 1 } else { 2 });
    panels::Menu::new(&items)
        .limit(if s.on("setting.0") { 2 } else { usize::MAX })
        .selected(Some(current))
        .inset(if s.on("setting.1") { 12 } else { 0 })
        .show(ui, [16, 53, 220, 120]);
}

fn command(ui: &mut Ui, s: &State) {
    panels::Command::new(&[])
        .search_icon(!s.on("setting.0"))
        .show_search_field(
            ui,
            [19, 12, 428, 32],
            "Find a command",
            "surfaces.query",
        );
    let choice = Choice::new("Open document", Action::set("surfaces.nav", "0"));
    let query = s.get("surfaces.query").to_lowercase();
    if choice.label.to_lowercase().contains(&query) {
        let current = (s.get("surfaces.nav") == "0").then_some(0);
        let rect = [15, 55, 436, 41];
        panels::Command::new(&[choice])
            .selected(current)
            .inset(if s.on("setting.1") { 12 } else { 0 })
            .show(ui, rect);
    }
}

fn alert(ui: &mut Ui, s: &State) {
    let actions = [
        Choice::new("Dismiss", Action::set("surfaces.closed", "1")),
        Choice::new("Retry", Action::set("surfaces.done", "1")),
    ];
    let mut alert = panels::Alert::new("Connection interrupted")
        .body(
            "Your changes are saved locally. Retry when the network is available.",
        )
        .actions(&actions)
        .action_limit(if s.on("setting.0") { 1 } else { usize::MAX })
        .show_body(!s.on("setting.1"));
    if s.on("setting.2") {
        alert = alert.live("connection", Politeness::Assertive);
    }
    alert.show(ui, [0, 0, 550, 145]);
}

fn dialog(ui: &mut Ui, s: &State) {
    panels::Dialog::new("Delete this draft?")
        .trigger_style(if s.on("setting.0") {
            Button::Normal
        } else {
            Button::Danger
        })
        .show_trigger(
            ui,
            [0, 0, 169, 36],
            if s.on("setting.1") {
                "Delete"
            } else {
                "Delete draft"
            },
            Action::new(|s: &mut State| {
                match panels::Dialog::new("Delete this draft?")
                    .message("The draft and its unsent changes will be removed.")
                    .confirm_label("Delete draft")
                    .cancel_label("Cancel")
                    .confirm()
                {
                    Ok(true) => s.set("surfaces.done", "1"),
                    Ok(false) => {}
                    Err(error) => s.status = error,
                }
            }),
        );
}

fn sheet(ui: &mut Ui, s: &State) {
    if s.on("surfaces.open") {
        panels::Sheet::new("Archive this folder")
            .body("You can restore the folder later from the archive.")
            .actions(&[
                Choice::new(
                    "Cancel",
                    Action::new(|s: &mut State| {
                        s.set("surfaces.closed", "1");
                        s.set("surfaces.open", "0");
                    }),
                ),
                Choice::new(
                    "Archive",
                    Action::new(|s: &mut State| {
                        s.set("surfaces.done", "1");
                        s.set("surfaces.open", "0");
                    }),
                ),
            ])
            .show_body(!s.on("setting.1"))
            .width(if s.on("setting.0") { 396 } else { 466 })
            .show(ui, [0, 0, 466, 167]);
    } else {
        ui.button(
            [0, 0, 466, 167],
            "Archive folder",
            Action::toggle("surfaces.open"),
            Button::Normal,
        );
    }
}

fn popover(ui: &mut Ui, s: &State) {
    let order = if s.on("surfaces.done") {
        "Modified"
    } else {
        "Name"
    };
    let choices = [
        Choice::new(
            "Name",
            Action::new(|s: &mut State| {
                s.set("surfaces.done", "0");
                s.set("surfaces.open", "0");
            }),
        ),
        Choice::new(
            "Modified",
            Action::new(|s: &mut State| {
                s.set("surfaces.done", "1");
                s.set("surfaces.open", "0");
            }),
        ),
    ];
    panels::Popover::new("Sort by")
        .body(&format!("Current order  /  {order}"))
        .actions(&choices)
        .show_body(!s.on("setting.1"))
        .offset_x(if s.on("setting.0") { 141 } else { 0 })
        .show(ui, [0, 45, 353, 143]);
}

fn hover_card(ui: &mut Ui, s: &State) {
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
        .show_trigger(
            ui,
            [47, 0, 227, 44],
            "Jamie Lee",
            Action::set("surfaces.open", "1").id("surfaces.open"),
        );
    if s.on("surfaces.open") {
        panels::HoverCard::new("Jamie Lee")
            .body("Design systems\nMaintainer · Available today")
            .actions(&[])
            .show(ui, [41, 49, 353, 106]);
    }
}

fn tooltip(ui: &mut Ui, s: &State) {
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
        .show_trigger(
            ui,
            [48, 0, 150, 38],
            "Duplicate",
            Action::set("surfaces.open", "1").id("surfaces.open"),
        );
    if s.on("surfaces.open") {
        panels::Tooltip::new("Duplicate document")
            .body("Create a copy in this folder.")
            .actions(&[])
            .show(ui, [0, 45, 246, 72]);
    }
}

fn notification(ui: &mut Ui, s: &State) {
    if !s.on("surfaces.closed") {
        panels::Notification::new("Export complete")
            .body("The PDF is ready.")
            .actions(&[Choice::new(
                "Dismiss",
                Action::new(|s: &mut State| {
                    s.set("surfaces.closed", "1");
                    s.set("surfaces.open", "0");
                }),
            )])
            .show_body(!s.on("setting.1"))
            .offset_x(if s.on("setting.0") { -132 } else { 0 })
            .show(ui, [132, 0, 358, 116]);
    }
}

fn group(ui: &mut Ui, s: &State) {
    panels::Group::new("Workspace alerts")
        .body("Choose how to receive updates about shared documents.")
        .show_body(!s.on("setting.0"))
        .actions(&[])
        .show_title(!s.on("setting.1"))
        .show(ui, [0, 0, 494, 193]);
    ui.check(
        [29, 92, 264, 35],
        "Notify me about mentions",
        Action::toggle("surfaces.group"),
        s.on("surfaces.group"),
    );
}

fn empty(ui: &mut Ui, s: &State) {
    let choices = [Choice::new(
        "Create",
        Action::new(|s: &mut State| {
            s.set("surfaces.done", "1");
            s.set("surfaces.open", "0");
        }),
    )];
    tokens::Empty::new("No saved collections")
        .body("Create a collection to keep related items together.")
        .actions(if s.on("setting.0") { &[] } else { &choices })
        .show(ui, [0, 0, 444, 145]);
}

fn bubble(ui: &mut Ui, s: &State) {
    if !s.on("setting.0") {
        ui.avatar([0, 0, 44, 44], "AR");
    }
    tokens::Bubble::new("Alex · 09:41")
        .body("The new icons are ready for review.")
        .show(ui, [56, 0, 440, 99]);
}

fn avatar(ui: &mut Ui, s: &State) {
    tokens::Avatar::new("AR")
        .radius(if s.on("setting.1") { 12 } else { 29 })
        .show(ui, [42, 0, 58, 58]);
    if !s.on("setting.0") {
        ui.centered_text([0, 60, 142, 29], "Alex Rivera", Style::Body);
    }
}

fn badge(ui: &mut Ui, s: &State) {
    tokens::Badge::new(24)
        .max(if s.on("setting.0") { 9 } else { 99 })
        .show(ui, [0, 0, 46, 29]);
}

fn tag(ui: &mut Ui, s: &State) {
    if !s.on("surfaces.closed") {
        tokens::Tag::new("Design")
            .remove(if s.on("setting.0") {
                None
            } else {
                Some(Action::set("surfaces.closed", "1"))
            })
            .show(ui, [0, 0, 91, 36]);
    }
}

fn marker(ui: &mut Ui, s: &State) {
    tokens::Marker::new("Available").show(ui, [0, 0, 169, 34]);
    if !s.on("setting.0") {
        ui.button(
            [180, 0, 156, 35],
            "Change status",
            Action::toggle("surfaces.marker"),
            Button::Normal,
        );
    }
}

fn shortcut(ui: &mut Ui, s: &State) {
    let keys = if cfg!(target_os = "macos") {
        ["\u{2318}", "\u{21e7}", "P"]
    } else {
        ["Ctrl", "Shift", "P"]
    };
    for (i, key) in keys.into_iter().enumerate() {
        if s.on("setting.0") && i == 1 {
            continue;
        }
        tokens::Shortcut::new(key).show(ui, [76 * i as i32, 0, 65, 34]);
    }
}

fn link(ui: &mut Ui, s: &State) {
    tokens::Link::new("Keyboard accessibility guide")
        .action(if s.on("setting.0") {
            None
        } else {
            Some(Action::toggle("surfaces.open"))
        })
        .show(ui, [0, 0, 425, 42]);
}

fn attachment(ui: &mut Ui, s: &State) {
    tokens::Attachment::new("summary.pdf").show(ui, [0, 0, 284, 40]);
    if !s.on("setting.0") {
        ui.button(
            [290, 0, 105, 40],
            "Remove",
            Action::new(|s: &mut State| {
                s.set("surfaces.closed", "1");
                s.set("surfaces.open", "0");
            }),
            Button::Normal,
        );
    }
}

fn spinner(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    let color = pick!(Fill::Blue, Fill::Secondary);
    tokens::Spinner::new().phase(phase).color(color).show(
        ui,
        if s.on("setting.0") {
            [9, 9, 35, 34]
        } else {
            [0, 0, 53, 52]
        },
    );
}

fn skeleton(ui: &mut Ui, s: &State) {
    if !s.on("setting.0") {
        tokens::Skeleton::new().phase(0).show(ui, [0, 0, 46, 46]);
    }
    tokens::Skeleton::new().phase(0).show(ui, [64, 0, 220, 18]);
}

fn shimmer(ui: &mut Ui, s: &State) {
    let phase = s.get("phase").parse().unwrap_or(0);
    tokens::Shimmer::new()
        .phase(phase)
        .show(ui, [0, 0, 110, 86]);
    tokens::Shimmer::new()
        .phase(if s.on("setting.0") {
            phase
        } else {
            (phase + 2) % 12
        })
        .show(ui, [128, 0, 220, 18]);
}

fn disclosure(ui: &mut Ui, s: &State) {
    tokens::Disclosure::new("File details", Action::toggle("surfaces.disclosure"))
        .expanded(s.on("surfaces.disclosure") != s.on("setting.0"))
        .show(ui, [0, 0, 452, 40]);
}

fn accordion(ui: &mut Ui, s: &State) {
    let choices = [
        Choice::new(
            "Getting started",
            Action::new(|s: &mut State| {
                let v = if s.get("surfaces.accordion") == "0" {
                    ""
                } else {
                    "0"
                };
                s.set("surfaces.accordion", v);
            }),
        ),
        Choice::new(
            "Keyboard",
            Action::new(|s: &mut State| {
                let v = if s.get("surfaces.accordion") == "1" {
                    ""
                } else {
                    "1"
                };
                s.set("surfaces.accordion", v);
            }),
        ),
        Choice::new(
            "Accessibility",
            Action::new(|s: &mut State| {
                let v = if s.get("surfaces.accordion") == "2" {
                    ""
                } else {
                    "2"
                };
                s.set("surfaces.accordion", v);
            }),
        ),
    ];
    let index = s.get("surfaces.accordion").parse::<usize>().ok();
    let selected =
        index.filter(|&i| i < if s.on("setting.0") { 2 } else { choices.len() });
    let details = ["Choose a component.", "Use Tab.", "Accessible labels."];
    let body = selected.map_or("", |i| details[i]);
    tokens::Accordion::new(if s.on("setting.0") {
        &choices[..2]
    } else {
        &choices[..]
    })
    .selected(selected)
    .body(body)
    .show(ui, [0, 0, 450, 180]);
}

fn carousel(ui: &mut Ui, s: &State) {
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
    let previous = Action::new(|s: &mut State| {
        let i: usize = s.get("surfaces.slide").parse().unwrap_or(0);
        s.set("surfaces.slide", ((i % 3 + 2) % 3).to_string());
    });
    let next = Action::new(|s: &mut State| {
        let i: usize = s.get("surfaces.slide").parse().unwrap_or(0);
        s.set("surfaces.slide", ((i % 3 + 1) % 3).to_string());
    });
    Carousel::new()
        .arrows_inside(s.on("setting.0"))
        .show_page(!s.on("setting.1"))
        .show_caption(!s.on("hide_caption"))
        .slide_ms(280)
        .autoplay_ms(s.get("interval_ms").parse().unwrap_or(0))
        .show(ui, [0, 0, 404, 240], &slides, current, previous, next);
}
