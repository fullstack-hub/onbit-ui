use super::*;

pub const PER_PAGE: usize = 9;
const COLUMNS: usize = 3;
const CARD_WIDTH: i32 = 263;
const CARD_HEIGHT: i32 = 166;

impl Gallery {
    pub(super) fn overview(&self, ui: &mut Ui) {
        let results = self.filtered();
        let pages = results.len().div_ceil(PER_PAGE).max(1);
        let page = self.overview_page.min(pages - 1);
        let platform = match std::env::consts::OS {
            "macos" => "macOS / AppKit",
            "windows" => "Windows / Win32",
            _ => "Linux / GTK",
        };

        ui.text([272, 83, 408, 39], "Component Gallery", Style::Title);
        ui.text(
            [273, 122, 490, 30],
            "Explore variants and copy the Rust example.",
            Style::Muted,
        );
        ui.panel([898, 77, 194, 31], Fill::Tint, 15);
        ui.icon([911, 85, 15, 15], Icon::DesktopComputer, Style::Secondary);
        ui.text([934, 78, 150, 28], platform, Style::Body);

        if results.is_empty() {
            ui.surface(
                [272, 175, 820, 166],
                widgets::Surface::Empty,
                "No components found",
                "Search for another name or clear the filter.",
                &[],
            );
            return;
        }

        for (slot, index) in results
            .iter()
            .skip(page * PER_PAGE)
            .take(PER_PAGE)
            .enumerate()
        {
            let x = 272 + (slot % COLUMNS) as i32 * 278;
            let y = 174 + (slot / COLUMNS) as i32 * 179;
            card(ui, x, y, &catalog()[*index]);
        }

        ui.separator([272, 720, 819, 1]);
        let first = page * PER_PAGE;
        let last = (first + PER_PAGE).min(results.len());
        ui.text(
            [273, 731, 325, 35],
            format!("Showing {} to {last} of {}", first + 1, results.len()),
            Style::Muted,
        );
        if page > 0 {
            ui.button(
                [797, 120, 102, 32],
                "Previous",
                crate::Command::OverviewPrev.action(),
                Button::Normal,
            );
        }
        ui.text(
            [928, 120, 54, 32],
            format!("{} / {pages}", page + 1),
            Style::Muted,
        );
        if page + 1 < pages {
            ui.button(
                [989, 120, 102, 32],
                "Next",
                crate::Command::OverviewNext.action(),
                Button::Normal,
            );
        }
    }
}

fn card(ui: &mut Ui, x: i32, y: i32, demo: &Demo) {
    ui.panel([x, y, CARD_WIDTH, CARD_HEIGHT], Fill::Line, 12);
    ui.panel(
        [x + 1, y + 1, CARD_WIDTH - 2, CARD_HEIGHT - 2],
        Fill::Card,
        11,
    );
    ui.button(
        [x + 8, y + 7, CARD_WIDTH - 16, 34],
        "",
        crate::Command::Go(demo.id).action(),
        Button::Row,
    );
    ui.text(
        [x + 16, y + 9, CARD_WIDTH - 54, 29],
        demo.title,
        Style::Heading,
    );
    ui.icon(
        [x + CARD_WIDTH - 37, y + 16, 14, 14],
        Icon::ChevronRight,
        Style::Accent,
    );
    let inset = [x + 12, y + 48, CARD_WIDTH - 24, 105];
    ui.panel(inset, Fill::Sidebar, 9);
    preview(ui, inset, demo);
    // The title button is the keyboard target. A second HWND would paint over the preview.
    let action = crate::Command::Go(demo.id).action();
    if cfg!(windows) {
        ui.gestures.push(Gesture::ClickRegion {
            rect: inset,
            action,
        });
    } else {
        ui.button(inset, "", action, Button::Plain);
    }
}

fn preview(ui: &mut Ui, [x, y, width, height]: [i32; 4], demo: &Demo) {
    use onbit_ui::{
        data::{Pagination, Tree, TreeNode, Viewport},
        forms::SliderRange,
        media::Raster,
        widgets::{Activity, Canvas, CarouselSlide, Choice, Navigation, Surface, Token},
    };

    let x = x + 8;
    let y = y + 7;
    let w = width - 16;
    let body = [x, y + 5, w, height - 24];
    let row = [x + 10, y + 27, w - 20, 36];
    let action = Action::none();
    let key = format!("overview.{}", demo.id);
    let text = |ui: &mut Ui, top, label, style| ui.text([x + 8, y + top, w - 16, 25], label, style);

    match demo.id {
        "ui.button" => {
            for (i, (label, style)) in [
                ("Save", Button::Primary),
                ("Cancel", Button::Normal),
                ("Delete", Button::Danger),
            ]
            .into_iter()
            .enumerate()
            {
                ui.button(
                    [x + i as i32 * 76, y + 27, 71, 36],
                    label,
                    action.clone(),
                    style,
                );
            }
        }
        "ui.radio" => ui.radio_group(row, &[("yes", "Yes"), ("no", "No")], &key, "yes"),
        "ui.check" => {
            ui.check(
                [x + 18, y + 12, w - 36, 32],
                "Product updates",
                action.clone(),
                true,
            );
            ui.check(
                [x + 18, y + 49, w - 36, 32],
                "Weekly digest",
                action.clone(),
                false,
            );
        }
        "ui.switch" => ui.switch(row, "Notifications", Action::none(), true),
        "ui.field" | "ui.password" => {
            let password = demo.id == "ui.password";
            text(
                ui,
                9,
                if password { "Password" } else { "Display name" },
                Style::Body,
            );
            ui.field(
                [x + 8, y + 39, w - 16, 36],
                if password {
                    "Enter password"
                } else {
                    "Enter a name"
                },
                &key,
                password,
            );
        }
        "ui.lines" => ui.text_area([x + 5, y + 4, w - 10, 82], "Notes", &key),
        "ui.icons" => {
            for (i, icon) in [Icon::Folder, Icon::Star, Icon::Settings, Icon::Search]
                .into_iter()
                .enumerate()
            {
                ui.icon(
                    [x + 15 + i as i32 * 53, y + 29, 30, 30],
                    icon,
                    if i == 0 {
                        Style::Secondary
                    } else {
                        Style::Accent
                    },
                );
            }
        }
        "ui.select" => ui.select(row, "Weekly", false, &key, &[]),
        "ui.combo" => ui.combobox(row, &key, &key, &[], "", false),
        "ui.slider" => {
            ui.text([x + 14, y + 5, w - 28, 24], "Volume", Style::Body);
            ui.range_slider(
                [row[0], y + 34, row[2], 36],
                "Volume",
                &key,
                SliderRange::new(0, 100, 50).unwrap(),
            );
        }
        "ui.rating" => ui.rating(row, 4, &key, 3),
        "ui.number" => ui.number_input(row, &key),
        "ui.stepper" => ui.stepper(row, 8, &key),
        "ui.time" => {
            ui.button([x + 5, y + 27, 49, 36], "−", action.clone(), Button::Normal);
            ui.field([x + 59, y + 27, w - 118, 36], "09:30", &key, false);
            ui.button(
                [x + w - 54, y + 27, 49, 36],
                "+",
                action.clone(),
                Button::Normal,
            );
        }
        "ui.color" => {
            for (i, (name, fill)) in [
                ("Blue", Fill::Blue),
                ("Gray", Fill::Secondary),
                ("Green", Fill::Green),
                ("Amber", Fill::Amber),
            ]
            .into_iter()
            .enumerate()
            {
                let id = format!("{key}.{i}");
                ui.button(
                    [x + 9 + i as i32 * 54, y + 23, 42, 42],
                    "",
                    action.clone().id(id.clone()),
                    Button::Plain,
                );
                ui.label_action(id, name);
                ui.panel([x + 11 + i as i32 * 54, y + 25, 38, 38], fill, 11);
            }
        }
        "ui.calendar" | "ui.dialog" => {
            text(ui, 5, demo.implementation(), Style::Muted);
            ui.button(
                [x + 8, y + 38, w - 16, 36],
                if demo.id == "ui.calendar" {
                    "View calendar"
                } else {
                    "View dialog example"
                },
                action.clone(),
                Button::Normal,
            );
        }
        "ui.form" => {
            ui.field([x + 8, y + 8, w - 16, 34], "Email address", &key, false);
            ui.form_error([x + 8, y + 48, w - 16, 25], "The email is required.");
        }
        "ui.setting" => ui.setting_row(body, "Updates", "Install updates automatically"),
        "ui.progress" => {
            text(ui, 8, "Processing  60%", Style::Heading);
            ui.progress_label("Processing", |ui| {
                ui.progress([x + 8, y + 53, w - 16, 16], 0.6);
            });
        }
        "ui.text" => {
            text(ui, 6, "Title", Style::Title);
            text(ui, 34, "Section heading", Style::Heading);
            text(ui, 62, "Supporting text", Style::Muted);
        }
        "ui.font" => {
            let large = Style::Custom(Font::new(26.).weight(Weight::BOLD));
            ui.text([x + 12, y + 8, w - 24, 36], "Aa 가나", large);
            let mono = Style::Custom(Font::new(13.).monospace());
            ui.text([x + 12, y + 46, w - 24, 22], "0O 1l {}", mono);
            let small = Style::Muted.with_font(Font::new(11.5).weight(Weight::MEDIUM));
            ui.text([x + 12, y + 68, w - 24, 20], "11.5 medium", small);
        }
        "ui.gradient" => {
            let colors = Gradient::new(90).stop(0., 0x1d4ed8).stop(1., 0xbe185d);
            ui.panel([x + 8, y + 12, w - 16, 68], Fill::Gradient(colors), 12);
        }
        "ui.description" => ui.description_list(body, &[("Status", "Ready"), ("Size", "24 KB")]),
        "ui.code" => {
            ui.panel([x + 2, y + 5, w - 4, 81], Fill::SurfaceContainer, 6);
            for (i, (code, color)) in [
                ("fn main() {", Style::Accent),
                ("    run();", Style::Body),
                ("}", Style::Body),
            ]
            .into_iter()
            .enumerate()
            {
                ui.text([x + 12, y + 10 + i as i32 * 23, w - 24, 23], code, color);
            }
        }
        "ui.separator" => {
            text(ui, 9, "Section A", Style::Body);
            ui.separator([x + 8, y + 43, w - 16, 1]);
            text(ui, 50, "Section B", Style::Body);
        }
        "ui.status" => ui.status_bar([x + 4, y + 45, w - 8, 36], "Ready", "5 files"),
        "ui.canvas" => {
            let rect = [x + 16, y + 12, w - 32, 67];
            let points: Vec<_> = (0..rect[2])
                .map(|i| {
                    [
                        i as f32,
                        33. - 23. * (i as f32 * std::f32::consts::TAU * 2. / rect[2] as f32).sin(),
                    ]
                })
                .collect();
            Canvas::stroke(ui, rect, &points, 2., Fill::Plot);
        }
        "ui.pictures" => ui.image(
            body,
            showcase::sunset(),
            media::ImageFit::Contain,
            "Sunset over two hills",
        ),
        "ui.image" => {
            static IMAGE: OnceLock<Raster> = OnceLock::new();
            let image = IMAGE.get_or_init(|| {
                let pixels = (0_i32..48)
                    .flat_map(|row| {
                        (0_i32..96).map(move |col| {
                            if ((col - 71).pow(2) + (row - 11).pow(2)) < 55 {
                                0xffca77
                            } else if row > 24 + (col * 11 % 29) / 3 {
                                0x188875
                            } else if row > 13 + (col * 3 % 31) / 2 {
                                0x59ae95
                            } else {
                                0x8cc9eb
                            }
                        })
                    })
                    .collect();
                Raster::from_rgb(96, 48, pixels).unwrap()
            });
            ui.raster_image([x + 15, y + 6, w - 30, 79], image);
        }
        "ui.native" => onbit_ui::controls::NativeSurface::new().show(
            ui,
            [x + 15, y + 6, w - 30, 79],
            "overview",
        ),
        "ui.animation" => {
            ui.panel([x + 15, y + 40, w - 30, 10], Fill::Secondary, 5);
            ui.panel([x + 15, y + 40, (w - 30) * 2 / 3, 10], Fill::Blue, 5);
        }
        "ui.scroll" => {
            for (i, label) in ["Task 4", "Task 5"].into_iter().enumerate() {
                let top = y + 8 + i as i32 * 40;
                ui.panel([x + 10, top, w - 38, 34], Fill::Secondary, 8);
                ui.text([x + 22, top + 5, w - 62, 24], label, Style::OnSecondary);
            }
            ui.panel([x + w - 18, y + 30, 6, 32], Fill::Line, 3);
        }
        "ui.text_input" => {
            ui.panel([x + 15, y + 26, w - 30, 36], Fill::Secondary, 8);
            ui.text([x + 26, y + 33, w - 52, 24], "Onbit 한", Style::OnSecondary);
            ui.panel([x + 26, y + 57, 70, 2], Fill::Blue, 0);
        }
        "ui.cursor" => {
            let rect = [x + 15, y + 26, w - 30, 38];
            ui.panel(rect, Fill::Secondary, 8);
            ui.icon([x + 24, y + 32, 27, 27], Icon::More, Style::Accent);
            onbit_ui::controls::CursorArea::new()
                .cursor(Cursor::Crosshair)
                .show(ui, rect);
        }
        "ui.menu_bar" => {
            ui.panel([x + 15, y + 20, w - 30, 30], Fill::Sidebar, 6);
            for (i, title) in ["File", "Edit", "View"].into_iter().enumerate() {
                let rect = [x + 26 + i as i32 * 54, y + 23, 46, 24];
                ui.text(rect, title, Style::Body);
            }
        }
        "ui.popup_window" => {
            ui.panel([x + 15, y + 6, w - 70, 60], Fill::Line, 8);
            ui.panel([x + 55, y + 36, w - 70, 52], Fill::Secondary, 10);
            ui.text([x + 70, y + 50, w - 100, 24], "Popup", Style::OnSecondary);
        }
        "ui.title_bar" => {
            ui.panel([x + 15, y + 6, w - 30, 80], Fill::Line, 10);
            ui.panel([x + 15, y + 6, w - 30, 30], Fill::Sidebar, 10);
            for (i, fill) in [Fill::Red, Fill::Amber, Fill::Green]
                .into_iter()
                .enumerate()
            {
                ui.panel([x + 24 + i as i32 * 14, y + 16, 9, 9], fill, 5);
            }
            ui.text([x + 76, y + 9, w - 100, 24], "Documents", Style::Body);
        }
        "ui.clipboard" | "ui.file" | "ui.popup" => {
            let (label, icon) = match demo.id {
                "ui.file" => ("Choose a file", Icon::Folder),
                "ui.popup" => ("Open menu", Icon::More),
                _ => ("Copy", Icon::Copy),
            };
            ui.icon([x + 19, y + 32, 27, 27], icon, Style::Accent);
            ui.button(
                [x + 55, y + 26, w - 67, 38],
                label,
                action.clone(),
                Button::Normal,
            );
        }
        "ui.tabs" | "ui.toolbar" | "ui.breadcrumb" | "ui.sidebar" | "ui.menu" | "ui.command" => {
            let (kind, labels, rect) = match demo.id {
                "ui.tabs" => (Navigation::Tabs, ["Files", "Details"], row),
                "ui.toolbar" => (Navigation::Toolbar, ["Open", "Share"], row),
                "ui.breadcrumb" => (Navigation::Breadcrumb, ["Home", "Folders"], row),
                "ui.sidebar" => (Navigation::Sidebar, ["Recents", "Favorites"], body),
                "ui.menu" => (Navigation::Menu, ["Copy", "Paste"], body),
                _ => (Navigation::Command, ["Find a file", "New document"], body),
            };
            ui.navigation(
                rect,
                kind,
                &[
                    Choice::new(labels[0], action.clone()),
                    Choice::new(labels[1], action.clone()),
                ],
                Some(0),
            );
        }
        "ui.alert" | "ui.sheet" | "ui.popover" | "ui.hover_card" | "ui.tooltip"
        | "ui.notification" | "ui.group" | "ui.empty" | "ui.bubble" => {
            let (kind, title, body) = match demo.id {
                "ui.alert" => (Surface::Alert, "Check settings", "A choice is required."),

                "ui.sheet" => (Surface::Sheet, "Share a file", "Choose a recipient."),
                "ui.popover" => (Surface::Popover, "Sort by", "Name or date"),
                "ui.hover_card" => (Surface::HoverCard, "Avery Lee", "Design team"),
                "ui.tooltip" => (Surface::Tooltip, "Keyboard shortcut", "Press Enter to open"),
                "ui.notification" => (
                    Surface::Notification,
                    "Sync complete",
                    "Files are up to date.",
                ),
                "ui.group" => (Surface::Group, "Preferences", "Default settings"),
                "ui.empty" => (Surface::Empty, "No files", "Add a file to begin."),
                _ => (Surface::Bubble, "Avery", "The draft is ready."),
            };
            ui.surface([x + 1, y + 5, w - 2, 81], kind, title, body, &[]);
        }
        "ui.shortcut" => {
            let keys = if cfg!(target_os = "macos") {
                ["⌘", "⇧", "P"]
            } else {
                ["Ctrl", "Shift", "P"]
            };
            for (i, key) in keys.into_iter().enumerate() {
                ui.token(
                    [x + (w - 207) / 2 + 71 * i as i32, y + 27, 65, 34],
                    Token::Shortcut,
                    key,
                    None,
                );
            }
        }
        "ui.avatar" | "ui.badge" | "ui.tag" | "ui.marker" | "ui.link" | "ui.attachment" => {
            let (token, label, width) = match demo.id {
                "ui.avatar" => (Token::Avatar, "AL", 48),
                "ui.badge" => (Token::Badge, "New", 65),
                "ui.tag" => (Token::Tag, "Design", 94),
                "ui.marker" => (Token::Marker, "Online", 85),
                "ui.link" => (Token::Link, "Explore docs", 132),
                _ => (Token::Attachment, "Notes.txt", 126),
            };
            let rect = [x + (w - width) / 2, y + 24, width, 42];
            match token {
                Token::Avatar => ui.avatar(rect, label),
                Token::Badge => ui.badge(rect, label),
                Token::Tag => ui.tag(rect, label, Some(Action::none())),
                _ => ui.token(rect, token, label, None),
            }
        }
        "ui.accordion" => ui.accordion(
            [x + 4, y + 4, w - 8, 76],
            &[
                Choice::new("General", action.clone()),
                Choice::new("Advanced", action.clone()),
            ],
            None,
            "",
        ),
        "ui.disclosure" => ui.disclosure(row, "Details", action.clone(), false),
        "ui.carousel" => {
            let images = crate::surfaces::landscape_images();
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
            ui.carousel(body, &slides, 0, Action::none(), Action::none());
        }
        "ui.spinner" | "ui.skeleton" | "ui.shimmer" => {
            let activity = match demo.id {
                "ui.spinner" => Activity::Spinner,
                "ui.skeleton" => Activity::Skeleton,
                _ => Activity::Shimmer,
            };
            ui.activity([x + 14, y + 23, w - 28, 45], activity, 2);
        }
        "ui.table" => {
            use onbit_ui::data::TableColumn;
            let columns = [
                TableColumn {
                    label: "Name",
                    sort_action: action.clone(),
                    width: 121,
                    ordering: None,
                },
                TableColumn {
                    label: "Size",
                    sort_action: action.clone(),
                    width: 86,
                    ordering: None,
                },
            ];
            ui.table_header([x + 5, y + 7, w - 10, 32], &columns);
            ui.table_row(
                [x + 5, y + 43, w - 10, 36],
                &[("Notes.txt", 121), ("12 KB", 86)],
                action.clone(),
                true,
            );
        }
        "ui.virtual" | "ui.rows" | "ui.dock" => {
            ui.data_list(body, 32, Viewport::new(100_000, 0, 2), |i| {
                (
                    if demo.id == "ui.dock" {
                        ["Files", "Tasks"][i].into()
                    } else {
                        format!("Item {}", i + 1)
                    },
                    action.clone(),
                    i == 0,
                )
            })
        }
        "ui.tree" => ui.tree(
            [x + 4, y + 4, w - 8, 83],
            "Project files",
            Tree {
                roots: vec![TreeNode {
                    key: "documents".into(),
                    label: "Documents".into(),
                    children: vec![TreeNode {
                        key: "notes".into(),
                        label: "Notes.txt".into(),
                        children: vec![],
                    }],
                }],
                expanded: ["documents".into()].into(),
            },
            Action::none(),
        ),
        "ui.row" | "ui.column" | "ui.grid" | "ui.split" => {
            let colors = [Fill::Tint, Fill::Selected, Fill::Sidebar];
            match demo.id {
                "ui.row" => {
                    for (i, color) in colors.into_iter().enumerate() {
                        ui.panel([x + 6 + i as i32 * 73, y + 29, 65, 34], color, 6);
                    }
                }
                "ui.column" => {
                    for (i, color) in colors.into_iter().enumerate() {
                        ui.panel([x + 29, y + 6 + i as i32 * 28, w - 58, 21], color, 5);
                    }
                }
                "ui.grid" => {
                    for i in 0..6 {
                        ui.panel(
                            [x + 6 + i % 3 * 73, y + 10 + i / 3 * 37, 65, 31],
                            colors[i as usize % 3],
                            5,
                        );
                    }
                }
                _ => {
                    ui.panel([x + 5, y + 9, 85, 73], Fill::Selected, 6);
                    ui.panel([x + 96, y + 9, 5, 73], Fill::Line, 2);
                    ui.panel([x + 107, y + 9, w - 112, 73], Fill::Tint, 6);
                }
            }
        }
        "ui.pagination" => ui.page_controls(row, Pagination::new(25, 5, 2), |_, _| {}),
        "ui.bar" => {
            ui.text([x + 15, y + 2, w - 30, 23], "Weekly tasks", Style::Muted);
            ui.bar_chart(
                [x + 15, y + 27, w - 30, 55],
                &[4., 7., 3., 9., 6.],
                10.,
                Fill::Blue,
            )
        }
        "ui.scatter" => {
            ui.text([x + 15, y + 2, w - 30, 23], "Tasks by day", Style::Muted);
            ui.scatter_plot(
                [x + 15, y + 27, w - 30, 55],
                &[(1., 2.), (2., 5.), (4., 3.), (6., 8.), (8., 6.)],
                0.0..10.0,
                0.0..10.0,
                Fill::Secondary,
            )
        }
        "ui.look" => ui.row(row).px(0).py(0).gap(8).children(|line| {
            let look = Look::new().radius(16).fill(Fill::Blue);
            let look = look.ink(Style::OnPrimary);
            line.button("Round").w(82).h(32).look(look);
            let look = Look::new().radius(3).fill(Fill::Card);
            let look = look.border(Fill::Blue).ink(Style::Accent);
            line.button("Square").w(82).h(32).look(look);
        }),
        "ui.states" => ui.row(row).px(0).py(0).gap(8).children(|line| {
            line.button("Off").w(70).h(32).enabled(false);
            line.button("On").w(70).h(32);
        }),
        _ => unreachable!("Component without an overview example: {}", demo.id),
    }
}

#[test]
fn every_component_has_an_overview_preview_contained_by_its_card() {
    for demo in catalog() {
        let mut ui = Ui::default();
        let inset = [284, 222, CARD_WIDTH - 24, 105];
        preview(&mut ui, inset, demo);
        assert!(!ui.items.is_empty(), "{}", demo.id);
        for item in ui.items {
            let [x, y, w, h] = item.rect;
            assert!(
                x >= inset[0]
                    && y >= inset[1]
                    && x + w <= inset[0] + inset[2]
                    && y + h <= inset[1] + inset[3],
                "{}: {:?}",
                demo.id,
                item.rect
            );
        }
    }
}

#[test]
fn every_control_in_an_overview_preview_has_a_name() {
    let mut unnamed = Vec::new();
    for demo in catalog() {
        let mut ui = Ui::default();
        preview(&mut ui, [284, 222, CARD_WIDTH - 24, 105], demo);
        for (index, item) in ui.items.iter().enumerate() {
            let control = matches!(
                item.kind,
                Kind::Btn(_)
                    | Kind::Check(_)
                    | Kind::Radio { .. }
                    | Kind::Switch(_)
                    | Kind::Range(_)
                    | Kind::Field(_)
                    | Kind::TextArea
            );
            let name = ui.accessible_name(index);
            if control && (name.is_empty() || name == item.action || name.starts_with("chevron")) {
                unnamed.push(format!("{} {:?} {name:?}", demo.id, item.kind));
            }
        }
    }
    assert!(unnamed.is_empty(), "{unnamed:#?}");
}
