use crate::Demo;
use onbit_ui::{widgets::*, *};
const SOURCE: &str = include_str!("showcase.rs");
pub const DEMOS: &[Demo] = &[
    demo!(
        "ui.button",
        "Button",
        "Choose a primary, neutral or destructive action.",
        button
    ),
    demo!("ui.check", "Checkbox", "Choose independent options.", check),
    demo!(
        "ui.field",
        "Text Input",
        "Type in any language and press Enter to commit.",
        field
    ),
    demo!(
        "ui.password",
        "Password Input",
        "Mask text with the system secure field.",
        password
    ),
    demo!(
        "ui.icons",
        "Icons",
        "Browse the system icon set by semantic name.",
        icons
    ),
    demo!(
        "ui.progress",
        "Progress",
        "Advance a task or restart it.",
        progress
    ),
    demo!(
        "ui.text",
        "Typography",
        "Compare the hierarchy and semantic colors.",
        typography
    ),
    demo!(
        "ui.code",
        "Code Block",
        "Highlight changes with numbered lines.",
        code
    ),
    demo!(
        "ui.description",
        "Description List",
        "Pair labels with values.",
        description
    ),
    demo!(
        "ui.separator",
        "Separator",
        "Separate related sections with a hairline.",
        separator
    ),
    demo!(
        "ui.status",
        "Status Bar",
        "Display context at the foot of a panel.",
        status
    ),
    demo!(
        "ui.image",
        "Image",
        "Display a generated RGB raster.",
        image
    ),
    demo!(
        "ui.pictures",
        "SVG and PNG",
        "Fit or stretch the same sunset in two formats.",
        pictures
    ),
    demo!(
        "ui.canvas",
        "Canvas",
        "Draw connected points in a logical grid.",
        canvas
    ),
    demo!(
        "ui.clipboard",
        "Clipboard",
        "Copy and paste using the system clipboard.",
        clipboard
    ),
    demo!("ui.popup", "Context Menu", "Open a system menu.", popup),
    demo!(
        "ui.menu_bar",
        "Menu Bar",
        "Set the application's menu bar and its shortcuts.",
        menu_bar
    ),
    demo!(
        "ui.popup_window",
        "Popup Window",
        "Open a borderless window above this one.",
        popup_window
    ),
    demo!(
        "ui.title_bar",
        "Title Bar",
        "Draw application content in the title bar.",
        title_bar
    ),
    demo!(
        "ui.cursor",
        "Cursor",
        "Point at a tile to see its shape.",
        cursor
    ),
    demo!(
        "ui.file",
        "File Picker",
        "Choose or drop files without reading their contents.",
        file
    ),
    demo!(
        "ui.font",
        "Font",
        "Set size, weight and family, or load a font file.",
        font
    ),
    demo!(
        "ui.gradient",
        "Gradient",
        "Fill rounded boxes with color stops and transparency.",
        gradient
    ),
];

fn button(ui: &mut Ui, s: &State) {
    if s.on("alternate") {
        return card_button(ui);
    }
    let height = if s.on("setting.1") { 32 } else { 40 };
    let opacity = if s.on("setting.2") { 0.4 } else { 1. };
    ui.flow()
        .row()
        .w(504)
        .h(height * 2 + 16)
        .center()
        .gap(12)
        .children(|row| {
            row.button("Save changes")
                .tooltip("Write the changes to disk")
                .w(160)
                .h(height)
                .opacity(opacity)
                .primary()
                .on_click(|s| s.status = "Saved".into());
            row.button("Cancel")
                .w(160)
                .h(height)
                .opacity(opacity)
                .on_click(|s| s.status = "Cancelled".into());
            if !s.on("setting.0") {
                row.button("Delete")
                    .w(160)
                    .h(height)
                    .opacity(opacity)
                    .danger()
                    .on_click(|s| s.status = "Deleted".into());
            }
            row.button("Learn more")
                .w(160)
                .h(height)
                .opacity(opacity)
                .outline()
                .on_click(|s| s.status = "Outline".into());
            row.button("Add to list")
                .w(160)
                .h(height)
                .opacity(opacity)
                .soft()
                .on_click(|s| s.status = "Soft".into());
            row.button("Skip")
                .w(160)
                .h(height)
                .opacity(opacity)
                .plain()
                .on_click(|s| s.status = "Plain".into());
        });
}
// The whole card is one button. What follows it is drawn on it, and its own
// buttons come later, so they lie above it.
fn card_button(ui: &mut Ui) {
    ui.flow().w(360).h(232).center().children(|col| {
        col.slot(360, 232, |ui, [x, y, w, h]| {
            ui.panel([x, y, w, h], Fill::Outline, 16);
            ui.panel([x + 1, y + 1, w - 2, h - 2], Fill::Card, 15);
            let shade = Gradient::new(180).stop(0., 0x1f4a7a).stop(1., 0x1a2a4a);
            let preview = [x + 12, y + 12, w - 24, 116];
            ui.panel(preview, Fill::Gradient(shade), 10);
            let screen = [x + w / 2 - 24, y + 46, 48, 48];
            ui.icon(screen, app_icon(2), Style::Body.colored(0xffffff));
            let open = Action::status("Opened").id("card-open");
            ui.button([x, y, w, h], "", open, Button::Plain);
            ui.label_action("card-open", "Open Studio");
            ui.panel([x + 20, y + 20, 72, 24], Fill::Rgb(0x0c1017), 12);
            let chip = Style::Body.colored(0x7ee2a8);
            ui.centered_text([x + 20, y + 20, 72, 24], "Online", chip);
            ui.text([x + 16, y + 136, 200, 24], "Studio", Style::Heading);
            let pin = Action::status("Pinned").id("card-pin");
            ui.button([x + w - 92, y + 20, 72, 28], "Pin", pin, Button::Normal);
            let files = Action::status("Files").id("card-files");
            ui.button([x + 16, y + h - 44, 96, 32], "Files", files, Button::Normal);
            let info = Action::status("Info").id("card-info");
            ui.button([x + 120, y + h - 44, 96, 32], "Info", info, Button::Normal);
            // Content that follows other buttons is still a part of the card.
            let seen = [x + 16, y + 160, 280, 20];
            ui.text(seen, "Last screen an hour ago", Style::Muted);
        });
    });
}

fn check(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(320)
        .h(196)
        .center()
        .gap(if s.on("alternate") { 2 } else { 10 })
        .children(|col| {
            col.heading("Notifications");
            let updates = s.on("updates");
            let digest = if s.get("digest").is_empty() {
                s.on("setting.0")
            } else {
                s.on("digest")
            };
            // Partly on while the two below differ.
            controls::Checkbox::new()
                .checked(updates && digest)
                .mixed(updates != digest)
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "All notifications")
                .on_change(|s, checked| {
                    let value = if checked { "1" } else { "0" };
                    s.set("updates", value);
                    s.set("digest", value);
                });
            controls::Checkbox::new()
                .checked(updates)
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Product updates")
                .on_change(|s, checked| {
                    s.set("updates", if checked { "1" } else { "0" });
                });
            controls::Checkbox::new()
                .checked(digest)
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Weekly digest")
                .on_change(|s, checked| {
                    s.set("digest", if checked { "1" } else { "0" });
                });
        });
}
fn field(ui: &mut Ui, s: &State) {
    let typing = s.on("setting.2");
    // Lines come and go above the input, which moves and keeps its caret.
    let lines = if typing {
        s.get("name").chars().count() % 3
    } else {
        0
    };
    ui.flow()
        .w(if s.on("alternate") { 240 } else { 360 })
        .h(if typing { 118 } else { 84 } + 36 * lines as i32)
        .center()
        .gap(10)
        .children(|col| {
            for _ in 0..lines {
                col.text("The input moves as you type.");
            }
            let input = controls::TextInput::new()
                .show_label(!s.on("setting.0"))
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Display name", "Enter your name", "name");
            let input = if typing {
                input.edit_while_typing()
            } else {
                input
            };
            input.on_submit(|s| s.status = "Input committed".into());
            if typing {
                col.text(&format!("Characters: {}", s.get("name").chars().count()));
            }
        });
}
fn password(ui: &mut Ui, s: &State) {
    let typing = s.on("setting.2");
    ui.flow()
        .w(if s.on("alternate") { 240 } else { 360 })
        .h(if typing { 118 } else { 84 })
        .center()
        .gap(10)
        .children(|col| {
            let input = controls::PasswordInput::new()
                .show_label(!s.on("setting.0"))
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Password", "Enter sample text", "secret");
            let input = if typing {
                input.edit_while_typing()
            } else {
                input
            };
            input.on_submit(|s| s.status = "Input committed".into());
            if typing {
                col.text(&format!("Characters: {}", s.get("secret").chars().count()));
            }
        });
}
fn progress(ui: &mut Ui, s: &State) {
    let value = s.get("progress").parse::<u32>().unwrap_or(60);
    ui.flow()
        .w(if s.on("alternate") { 224 } else { 340 })
        .h(160)
        .center()
        .gap(14)
        .children(|col| {
            controls::Progress::new()
                .maximum(100.)
                .height(if s.on("setting.1") { 14 } else { 24 })
                .show_label(!s.on("setting.0"))
                .indeterminate(s.on("setting.2"))
                .accessibility_label(String::from("Processing"))
                .show(col, "Processing:", value as f64);
            let width = if s.on("alternate") { 224 } else { 340 };
            col.slot(width, 8, |ui, [x, y, w, h]| {
                // A bar drawn by the application. Screen readers find the
                // system bar that lies there unseen.
                let fraction = value as f64 / 100.;
                ui.progress_accessibility([x, y, w, h], "Drawn progress", Some(fraction));
                ui.panel([x, y, w, h], Fill::Line, 4);
                ui.panel([x, y, w * value as i32 / 100, h], Fill::Green, 4);
            });
            col.button(if value == 100 { "Restart" } else { "Advance" })
                .on_click(|s| {
                    let n = s.get("progress").parse::<usize>().unwrap_or(60);
                    s.set("progress", ((n + 10) % 110).to_string());
                });
        });
}
fn icons(ui: &mut Ui, s: &State) {
    let per_page = if s.on("setting.0") { 8 } else { 12 };
    let page = s.get("icons").parse::<usize>().unwrap_or(0);
    ui.flow()
        .row()
        .w(720)
        .h(234)
        .center()
        .py(0)
        .children(|grid| {
            let icons = Icon::ALL.iter().skip(page * per_page).take(per_page);
            for (index, icon) in icons.enumerate() {
                grid.slot(180, 62, |ui, r| {
                    ui.row(r).px(4).py(8).gap(4).children(|row| {
                        row.slot(26, 40, |ui, [x, y, w, _]| {
                            let inset = if s.on("alternate") { 5 } else { 0 };
                            let symbol = controls::Symbol::new().size(26 - 2 * inset).style(
                                if s.on("setting.1") {
                                    Style::Muted
                                } else {
                                    Style::Accent
                                },
                            );
                            if s.on("setting.2") {
                                symbol.show(ui, [x, y + 7, w, 26], app_icon(index))
                            } else {
                                symbol.show(ui, [x, y + 7, w, 26], *icon)
                            }
                        });
                        row.slot(142, 40, |ui, r| {
                            ui.button(
                                r,
                                format!("{icon:?}"),
                                Action::status(icon.as_str()),
                                Button::Row,
                            )
                        });
                    })
                });
            }
        });
    ui.flow()
        .row()
        .w(304)
        .h(234)
        .center()
        .py(0)
        .children(|row| {
            row.slot(304, 194, |_, _| {});
            row.slot(104, 32, |ui, r| {
                ui.button(
                    r,
                    "Previous",
                    Action::new(move |s| {
                        let p = s.get("icons").parse::<usize>().unwrap_or(0);
                        let n = Icon::ALL.len().div_ceil(per_page);
                        s.set("icons", ((p + n - 1) % n).to_string());
                    }),
                    Button::Normal,
                )
            });
            row.slot(96, 32, |ui, [x, y, _, h]| {
                ui.text(
                    [x + 22, y, 74, h],
                    format!("{} / {}", page + 1, Icon::ALL.len().div_ceil(per_page)),
                    Style::Body,
                )
            });
            row.slot(104, 32, |ui, r| {
                ui.button(
                    r,
                    "Next",
                    Action::new(move |s| {
                        let p = s.get("icons").parse::<usize>().unwrap_or(0);
                        let n = Icon::ALL.len().div_ceil(per_page);
                        s.set("icons", ((p + 1) % n).to_string());
                    }),
                    Button::Normal,
                )
            });
        });
}
// An application's own icons: constant path data, tinted by the style.
fn app_icon(index: usize) -> VectorIcon {
    const fn line(d: &'static str) -> VectorPath {
        VectorPath::stroke(d, 2., LineCap::Round, LineJoin::Round)
    }
    const FOLDER: &[VectorPath] = &[line(
        "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    )];
    const SPEAKER: &[VectorPath] = &[
        line("M11 5 6 9H3v6h3l5 4z"),
        line("M15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13"),
    ];
    const SCREEN: &[VectorPath] = &[
        line("M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z"),
        line("M8 21h8M12 17v4"),
    ];
    const PLAY: &[VectorPath] = &[VectorPath::fill("M7 4.5v15l12-7.5z")];
    VectorIcon {
        view_box: [0., 0., 24., 24.],
        paths: [FOLDER, SPEAKER, SCREEN, PLAY][index % 4],
    }
}

fn typography(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("alternate") { 300 } else { 390 })
        .h(205)
        .center()
        .gap(if s.on("alternate") { 0 } else { 5 })
        .children(|col| {
            for (label, style) in [
                ("A quiet morning", Style::Title),
                ("Chapter one", Style::Heading),
                ("The sun rises over the hills.", Style::Body),
                ("Continue reading", Style::Accent),
                ("Related stories", Style::Secondary),
            ]
            .into_iter()
            {
                if s.on("setting.0") && label == "Related stories" {
                    continue;
                }
                col.slot(390, 36, |ui, bounds| {
                    controls::Typography::new()
                        .style(style)
                        .centered(s.on("setting.1"))
                        .show(ui, bounds, label)
                });
            }
        });
}
fn code(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("alternate") { 426 } else { 564 })
        .h(132)
        .center()
        .children(|col| {
            col.slot(564, 132, |ui, bounds| {
                controls::CodeBlock::new()
                    .rust(true)
                    .line_numbers(!s.on("setting.1"))
                    .diff_marks(true)
                    .show(
                        ui,
                        bounds,
                        &[
                            (Line::Plain, "fn scale(value: i32) -> i32 {"),
                            (
                                if s.on("setting.0") {
                                    Line::Plain
                                } else {
                                    Line::Removed
                                },
                                "    value * 2",
                            ),
                            (Line::Added, "    value * 3"),
                            (Line::Plain, "}"),
                        ],
                    )
            })
        });
}
fn description(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("alternate") { 370 } else { 540 })
        .h(156)
        .center()
        .children(|col| {
            col.slot(540, 156, |ui, bounds| {
                controls::DescriptionList::new()
                    .label_percent(33)
                    .dividers(!s.on("setting.1"))
                    .show(
                        ui,
                        bounds,
                        &[
                            ("Language", "Rust"),
                            ("Backend", "Native"),
                            ("License", "GPL-3.0-only"),
                        ][..if s.on("setting.0") { 2 } else { 3 }],
                    )
            })
        });
}
fn separator(ui: &mut Ui, s: &State) {
    ui.flow().w(404).h(101).center().gap(18).children(|col| {
        col.slot(404, 32, |ui, bounds| {
            ui.text(bounds, "General", Style::Heading)
        });
        col.slot(404, 1, |ui, [x, y, w, h]| {
            let inset = if s.on("setting.0") { 24 } else { 0 };
            controls::Separator::new()
                .inset(inset)
                .fill(if s.on("setting.1") {
                    Fill::Plot
                } else {
                    Fill::Line
                })
                .show(ui, [x, y, w, h]);
        });
        col.slot(404, 32, |ui, bounds| {
            ui.text(bounds, "Appearance", Style::Body)
        });
    });
}
fn status(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(588)
        .h(132)
        .center()
        .bg(Fill::Sidebar)
        .rounded(10)
        .layers(|ui, bounds| {
            ui.text(bounds.at(18, 15, 520, 32), "Notes.txt", Style::Heading);
            controls::StatusBar::new()
                .show_detail(!s.on("setting.0"))
                .padding(if s.on("setting.1") { 22 } else { 10 })
                .show(ui, bounds.at(0, 91, 588, 41), "Ready", "UTF-8");
        });
}
pub(super) fn sunset() -> &'static media::Image {
    static ART: std::sync::OnceLock<media::Image> = std::sync::OnceLock::new();
    ART.get_or_init(|| media::Image::from_svg(r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="80">
      <defs>
        <linearGradient id="sky" x2="0" y2="1">
          <stop stop-color="#ef6575"/><stop offset="1" stop-color="#ffd283"/>
        </linearGradient>
        <filter id="shadow"><feDropShadow dx="0" dy="2" stdDeviation="2" flood-opacity=".3"/></filter>
      </defs>
      <rect width="120" height="80" fill="url(#sky)"/>
      <circle cx="78" cy="28" r="15" fill="#ffefbf" filter="url(#shadow)"/>
      <path d="M0 60L35 36L101 80H0Z" fill="#128a87"/>
      <path d="M0 54L48 78L120 42V80H0Z" fill="#133651"/>
    </svg>"##).unwrap())
}

fn pictures(ui: &mut Ui, s: &State) {
    use media::{Image, ImageFit};
    static PNG: std::sync::OnceLock<Image> = std::sync::OnceLock::new();
    let png = PNG.get_or_init(|| Image::from_png(include_bytes!("sunset.png")).unwrap());
    let fit = if s.on("setting.0") {
        ImageFit::Stretch
    } else {
        ImageFit::Contain
    };
    let width = if s.on("alternate") { 180 } else { 320 };
    let [origin_x, origin_y, ..] = ui.viewport.unwrap_or_default();
    for (x, label, art) in [(200, "SVG", sunset()), (560, "PNG", png)] {
        let left = origin_x + x - width / 2;
        ui.text([left, origin_y + 10, width, 26], label, Style::Body);
        let name = if s.on("setting.1") {
            ""
        } else {
            "Sunset over two hills"
        };
        ui.image([left, origin_y + 42, width, 160], art, fit, name);
    }
}

fn image(ui: &mut Ui, s: &State) {
    use onbit_ui::media::Raster;
    static LANDSCAPE: std::sync::OnceLock<Raster> = std::sync::OnceLock::new();
    let landscape = LANDSCAPE.get_or_init(|| {
        let pixels = (0..320 * 120)
            .map(|i: i32| {
                let (x, y) = (i % 320, i / 320);
                if y > 86 + (x as f64 * 0.038).sin().mul_add(14., 0.) as i32 {
                    0x163651
                } else if (x - 211).pow(2) + (y - 51).pow(2) < 28 * 28 {
                    0xffefc1
                } else {
                    let red = 222 + y * 31 / 120;
                    let green = 104 + y * 93 / 120;
                    let blue = 131 + y * 18 / 120;
                    (red << 16) | (green << 8) | blue
                }
            })
            .map(|c| c as u32)
            .collect();
        Raster::from_rgb(320, 120, pixels).unwrap()
    });
    ui.flow()
        .w(if s.on("alternate") { 320 } else { 480 })
        .h(if s.on("alternate") { 120 } else { 180 })
        .center()
        .children(|col| {
            col.slot(
                480,
                if s.on("alternate") { 120 } else { 180 },
                |ui, [x, y, w, h]| {
                    controls::Image::new()
                        .inset(if s.on("setting.0") { 20 } else { 0 })
                        .upscale(!s.on("setting.1"))
                        .show(ui, [x, y, w, h], landscape)
                },
            );
        });
}
fn canvas(ui: &mut Ui, s: &State) {
    let points: Vec<_> = (0..=536)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::TAU / 268.;
            [2. + i as f32, 90. - 66. * angle.sin()]
        })
        .collect();
    let color = if s.on("alternate") {
        Fill::Secondary
    } else {
        Fill::Plot
    };
    ui.flow().w(540).h(180).center().children(|col| {
        col.slot(540, 180, |ui, rect| {
            controls::Stroke::new()
                .closed(s.on("setting.1"))
                .width(if s.on("setting.0") { 6. } else { 3. })
                .color(color)
                .show(ui, rect, &points)
        });
    });
}
fn swatch() -> &'static onbit_ui::media::Raster {
    static SAMPLE: std::sync::OnceLock<onbit_ui::media::Raster> = std::sync::OnceLock::new();
    SAMPLE.get_or_init(|| {
        let pixels = (0..48 * 32)
            .map(|i| {
                if i % 48 + i / 48 < 40 {
                    0x1f5b4f
                } else {
                    0xffe9b0
                }
            })
            .collect();
        onbit_ui::media::Raster::from_rgb(48, 32, pixels).unwrap()
    })
}

// The state holds text only, so the example keeps the pasted image here.
fn pasted(next: Option<onbit_ui::media::Raster>) -> Option<onbit_ui::media::Raster> {
    thread_local! {
        static PASTED: std::cell::RefCell<Option<onbit_ui::media::Raster>> = Default::default();
    }
    PASTED.with(|kept| {
        if next.is_some() {
            *kept.borrow_mut() = next;
        }
        kept.borrow().clone()
    })
}

fn clipboard(ui: &mut Ui, s: &State) {
    let sample = swatch();
    ui.flow()
        .w(if s.on("alternate") { 310 } else { 440 })
        .h(214)
        .center()
        .gap(8)
        .children(|col| {
            col.heading("Clipboard text");
            col.field("Type or paste text", "clip")
                .on_submit(|s| s.status = "Input committed".into());
            col.slot(440, 40, |ui, bounds| {
                ui.row(bounds).gap(10).children(|row| {
                    controls::Clipboard::new()
                        .allow_paste(!s.on("setting.0"))
                        .primary_copy(!s.on("setting.1"))
                        .show(row, "clip", "Copy", "Paste");
                });
            });
            col.slot(440, 40, |ui, bounds| {
                ui.row(bounds).gap(10).children(|row| {
                    controls::Clipboard::new()
                        .allow_paste(!s.on("setting.0"))
                        .primary_copy(!s.on("setting.1"))
                        .show_image(row, sample, "Copy image", "Paste image", |s, picture| {
                            pasted(Some(picture));
                            s.set("pasted", "1");
                            s.status = "Image pasted".into();
                        });
                });
            });
            col.slot(440, 32, |ui, [x, y, _, _]| {
                ui.raster_image([x, y, 48, 32], sample);
                if s.on("pasted")
                    && let Some(kept) = pasted(None)
                {
                    ui.raster_image([x + 64, y, 48, 32], &kept);
                }
            });
        });
}

fn cursor(ui: &mut Ui, s: &State) {
    const SHAPES: [(&str, Cursor); 12] = [
        ("Default", Cursor::Default),
        ("Pointer", Cursor::Pointer),
        ("Text", Cursor::Text),
        ("Width", Cursor::ResizeHorizontal),
        ("Height", Cursor::ResizeVertical),
        ("Top left", Cursor::ResizeNwse),
        ("Top right", Cursor::ResizeNesw),
        ("Crosshair", Cursor::Crosshair),
        ("Grab", Cursor::Grab),
        ("Grabbing", Cursor::Grabbing),
        ("Not allowed", Cursor::NotAllowed),
        ("Hidden", Cursor::Hidden),
    ];
    let tile = if s.on("setting.0") { 48 } else { 64 };
    let height = tile * 3 + 24;
    ui.flow().w(744).h(height).center().children(|col| {
        col.slot(744, height, |ui, [x, y, _, _]| {
            // The four resize shapes follow the first three.
            let shapes = if s.on("setting.1") {
                &SHAPES[3..7]
            } else {
                &SHAPES[..]
            };
            for (i, &(name, shape)) in shapes.iter().enumerate() {
                let (column, row) = (i as i32 % 4, i as i32 / 4);
                let rect = [x + column * 188, y + row * (tile + 12), 180, tile];
                ui.panel(rect, Fill::Card, 8);
                let label = [rect[0] + 16, rect[1] + (tile - 24) / 2, 148, 24];
                ui.text(label, name, Style::Body);
                controls::CursorArea::new().cursor(shape).show(ui, rect);
            }
        });
    });
}

fn popup_window(ui: &mut Ui, s: &State) {
    let spec = Popup::new()
        .transparent(s.on("setting.0"))
        .focusable(!s.on("setting.1"))
        .always_on_top(s.on("alternate"))
        .close_on_outside_click(true)
        .anchor(320, 200);
    ui.flow().w(440).h(112).center().gap(8).children(|col| {
        col.slot(440, 64, |ui, [x, y, w, _]| {
            let kind = if spec.transparent {
                "Transparent"
            } else {
                "Opaque"
            };
            let focus = if spec.focusable {
                "takes focus"
            } else {
                "keeps focus here"
            };
            let level = if spec.always_on_top {
                "on top"
            } else {
                "normal level"
            };
            let summary = format!("{kind}, {focus}, {level}");
            ui.text([x, y, w, 24], summary, Style::Body);
            ui.text(
                [x, y + 30, w, 20],
                "Press outside to close it.",
                Style::Muted,
            );
        });
        col.slot(440, 40, |ui, [x, y, _, h]| {
            let open = Action::message(spec).id("open-popup");
            ui.button([x, y, 140, h], "Open popup", open, Button::Primary);
        });
    });
}

fn title_bar(ui: &mut Ui, s: &State) {
    let height = if s.on("setting.0") { 52 } else { 40 };
    let spec = if s.on("setting.1") {
        TitleBar::new(height).traffic_lights(18, (height - 14) / 2)
    } else {
        TitleBar::new(height)
    };
    let limits = if s.on("setting.2") {
        WindowLimits::new().min_size(480, 280)
    } else {
        WindowLimits::new()
    };
    ui.flow().w(440).h(112).center().gap(8).children(|col| {
        col.slot(440, 64, |ui, [x, y, w, _]| {
            let smallest = match limits.min_size {
                Some((w, h)) => format!(", smallest {w} by {h}"),
                None => String::new(),
            };
            let summary = format!("Title bar height: {height}{smallest}");
            ui.text([x, y, w, 24], summary, Style::Body);
            let buttons = if spec.traffic_lights.is_some() {
                "macOS window buttons are moved."
            } else {
                "Window buttons keep their system position."
            };
            ui.text([x, y + 30, w, 20], buttons, Style::Muted);
        });
        col.slot(440, 40, |ui, [x, y, _, h]| {
            let open = Action::message((spec, limits)).id("open-title-bar");
            ui.button([x, y, 140, h], "Open window", open, Button::Primary);
            // Screen readers report this window as a dialog.
            let dialog = Action::message(WindowLimits::new()).id("open-dialog");
            ui.button([x + 148, y, 140, h], "Open dialog", dialog, Button::Normal);
            // The system title bar in the color of the window.
            let bar = BlendedTitleBar::new(Fill::Canvas);
            let open = Action::message(bar).id("open-blended");
            ui.button([x + 296, y, 140, h], "Open blended", open, Button::Normal);
        });
    });
}

fn popup(ui: &mut Ui, s: &State) {
    let variant = if s.on("setting.1") {
        Variant::Outline
    } else {
        Variant::Default
    };
    ui.flow()
        .w(if s.on("setting.0") { 180 } else { 220 })
        .h(136)
        .center()
        .gap(8)
        .children(|col| {
            for (label, at) in [("Open menu", None), ("Open at top left", Some([24, 24]))] {
                controls::PopupMenu::new()
                    .variant(variant)
                    .height(40)
                    .at(at)
                    .show_items(col, label, popup_items(), |s, id| {
                        s.status = id.unwrap_or_else(|| "Cancelled".into());
                    });
            }
            col.button(CONTEXT_BUTTON).h(40).on_click(|s| {
                s.status = "Right-click, or press the menu key or Shift+F10".into();
            });
        });
}

const CONTEXT_BUTTON: &str = "Right-click menu";

/// Call this from `Application::window_event`, with `observes_window_events`
/// true. Windows and Linux also send this event for the menu key and Shift+F10
/// on the focused button.
pub(super) fn context_click(view: &Ui, state: &mut State, event: &WindowEvent) -> bool {
    let &WindowEvent::Pointer {
        x,
        y,
        kind: PointerKind::Down(2),
        ..
    } = event
    else {
        return false;
    };
    let on_button = view.items.iter().enumerate().any(|(index, item)| {
        item.text == CONTEXT_BUTTON && view.item_contains(index, x as i32, y as i32)
    });
    if on_button {
        let chosen = services::context_menu(&popup_items(), None);
        state.status = chosen.unwrap_or_else(|| "Cancelled".into());
    }
    on_button
}

fn popup_items() -> Vec<MenuItem> {
    vec![
        MenuItem::new("New", "New").shortcut(Shortcut::primary('n')),
        MenuItem::new("Duplicate", "Duplicate").enabled(false),
        MenuItem::separator(),
        MenuItem::new("Show details", "Show details").checked(true),
        MenuItem::submenu(
            "Move to",
            vec![
                MenuItem::new("Archive", "Archive"),
                MenuItem::new("Projects", "Projects"),
            ],
        ),
    ]
}

fn menu_bar(ui: &mut Ui, s: &State) {
    let bar = sample_menu_bar(s);
    let titles = bar.menus.iter().filter(|menu| !menu.edit);
    let titles = titles.map(|menu| menu.title.as_str()).collect::<Vec<_>>();
    let summary = format!("Menus: {}, {}", titles.join(", "), bar.labels.edit);
    let export = if s.on("setting.1") {
        "Export is disabled."
    } else {
        "Press Command+E or Ctrl+E to export."
    };
    let toggle = if s.on("menubar") {
        "Hide menu bar"
    } else {
        "Show menu bar"
    };
    let height = if s.on("setting.2") { 144 } else { 112 };
    ui.flow().w(440).h(height).center().gap(8).children(|col| {
        col.slot(440, 64, |ui, [x, y, w, _]| {
            ui.text([x, y, w, 24], summary, Style::Body);
            ui.text([x, y + 30, w, 20], export, Style::Muted);
        });
        col.button(toggle)
            .w(160)
            .h(40)
            .primary()
            .on_click(|s| s.toggle("menubar"));
        if s.on("setting.2") {
            // Application::menu_bar_visible returns false. macOS keeps its menu.
            col.text("Hidden on Windows and Linux");
        }
    });
}

/// Return this from Application::menu_bar and receive the ids in
/// Application::menu_command.
pub(super) fn sample_menu_bar(s: &State) -> MenuBar {
    let korean = s.on("setting.0");
    let text = |english: &'static str, other: &'static str| if korean { other } else { english };
    let labels = MenuLabels {
        edit: text("Edit", "편집").into(),
        undo: text("Undo", "실행 취소").into(),
        redo: text("Redo", "다시 실행").into(),
        cut: text("Cut", "잘라내기").into(),
        copy: text("Copy", "복사").into(),
        paste: text("Paste", "붙여넣기").into(),
        select_all: text("Select All", "전체 선택").into(),
        hide: text("Hide", "숨기기").into(),
        hide_others: text("Hide Others", "다른 앱 숨기기").into(),
        show_all: text("Show All", "모두 보기").into(),
        quit: text("Quit", "종료").into(),
    };
    let standard = |item, english, other| MenuItem::standard(item, text(english, other));
    let export = MenuItem::new("export", text("Export", "내보내기"))
        .shortcut(Shortcut::primary('e'))
        .enabled(!s.on("setting.1"));
    let recent = MenuItem::submenu(
        text("Open Recent", "최근 항목 열기"),
        vec![MenuItem::new("notes", "Notes.txt")],
    );
    let sidebar = MenuItem::new("sidebar", text("Sidebar", "사이드바")).checked(true);
    MenuBar::new()
        .labels(labels)
        .app_items(vec![
            standard(StandardItem::About, "About", "정보"),
            MenuItem::separator(),
            standard(StandardItem::Services, "Services", "서비스"),
        ])
        .menu(Menu::new(
            text("File", "파일"),
            vec![
                recent,
                MenuItem::separator(),
                export,
                standard(StandardItem::Close, "Close Window", "윈도우 닫기"),
            ],
        ))
        .menu(Menu::edit(Vec::new()))
        .menu(Menu::new(
            text("View", "보기"),
            vec![
                sidebar,
                standard(
                    StandardItem::Fullscreen,
                    "Toggle Full Screen",
                    "전체 화면 전환",
                ),
            ],
        ))
        .menu(Menu::new(
            text("Window", "윈도우"),
            vec![
                standard(StandardItem::Minimize, "Minimize", "최소화"),
                standard(StandardItem::Zoom, "Zoom", "확대/축소"),
                MenuItem::separator(),
                standard(
                    StandardItem::BringAllToFront,
                    "Bring All to Front",
                    "모두 앞으로 가져오기",
                ),
            ],
        ))
}

fn file(ui: &mut Ui, s: &State) {
    let width = if s.on("setting.0") { 130 } else { 150 };
    let radius = if s.on("setting.2") { 0 } else { 8 };
    let variant = if s.on("setting.1") {
        Variant::Outline
    } else {
        Variant::Default
    };
    let total = width * 4 + 24;
    ui.flow().w(total).h(200).center().gap(8).children(|col| {
        col.slot(total, 40, |ui, bounds| {
            ui.row(bounds).gap(8).children(|row| {
                let picker = || {
                    controls::FilePicker::new()
                        .variant(variant)
                        .width(width)
                        .height(40)
                };
                picker().show(row, "Choose file", |s, result| {
                    s.status = result
                        .map(|path| {
                            path.and_then(|p| {
                                p.file_name().map(|v| v.to_string_lossy().into_owned())
                            })
                            .unwrap_or_else(|| "Cancelled".into())
                        })
                        .unwrap_or_else(|e| e);
                });
                picker().dialog(row, "Choose files", FileDialog::open_files());
                picker().dialog(row, "Choose folder", FileDialog::folder());
                let save = FileDialog::save().file_name("Untitled.txt");
                picker().dialog(row, "Save as", save);
            });
        });
        col.slot(total, 40, |ui, bounds| {
            ui.row(bounds).gap(8).children(|row| {
                let picker = || {
                    controls::FilePicker::new()
                        .variant(variant)
                        .width(width)
                        .height(40)
                };
                picker().dialog(row, "Choose folders", FileDialog::folders());
                // Windows and Linux open the dialog for several files.
                let both = FileDialog::files_and_folders();
                picker().dialog(row, "Files or folders", both);
            });
        });
        col.slot(total, 96, |ui, [x, y, w, h]| {
            ui.panel([x, y, w, h], Fill::Card, radius);
            ui.dashed_border([x, y, w, h], Fill::Outline, radius, 1);
            let label = [x + 16, y + (h - 24) / 2, w - 32, 24];
            let count = s.get("drag");
            if count.is_empty() {
                ui.text(label, "Drop files here", Style::Muted);
            } else {
                ui.text(label, format!("Release to add: {count}"), Style::Accent);
            }
        });
    });
}

pub(super) fn requested_dialog(event: &Action) -> Option<FileDialog> {
    // In Application::dispatch, keep this and return it from
    // Application::take_file_dialog_request.
    event.get::<FileDialog>().cloned()
}

pub(super) fn file_result(result: Result<Option<Vec<std::path::PathBuf>>, String>) -> String {
    // Call this from Application::file_dialog_finished.
    match result {
        Ok(Some(paths)) => match paths.as_slice() {
            [path] => path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            _ => format!("Selected items: {}", paths.len()),
        },
        Ok(None) => "Cancelled".into(),
        Err(error) => error,
    }
}

pub(super) fn dropped_files(s: &mut State, event: FileDragEvent, zone: [i32; 4]) -> bool {
    // Call this from Application::file_drag, and return true from
    // Application::accepts_file_drops.
    let [left, top, width, height] = zone.map(f64::from);
    match event {
        FileDragEvent::Enter { x, y, paths } | FileDragEvent::Move { x, y, paths } => {
            let inside = x >= left && x < left + width && y >= top && y < top + height;
            let count = if inside {
                paths.len().to_string()
            } else {
                String::new()
            };
            s.set("drag", count);
            inside
        }
        FileDragEvent::Leave => {
            s.set("drag", "");
            false
        }
        FileDragEvent::Drop { paths, .. } => {
            s.set("drag", "");
            s.status = format!("Dropped items: {}", paths.len());
            true
        }
    }
}

fn font(ui: &mut Ui, s: &State) {
    let weight = if s.on("setting.0") {
        Weight::REGULAR
    } else {
        Weight::BOLD
    };
    let width = if s.on("setting.1") { 300 } else { 460 };
    let family = s.get("font.family");
    ui.flow().w(width).h(236).center().gap(4).children(|col| {
        col.slot(width, 38, |ui, bounds| {
            let style = Style::Custom(Font::new(28.).weight(weight));
            ui.text(bounds, "Quiet harbor 항구", style);
        });
        col.slot(width, 22, |ui, bounds| {
            let style = Style::Muted.with_font(Font::new(12.5).weight(Weight::MEDIUM));
            ui.text(bounds, "12.5 medium, muted 보조 글", style);
        });
        col.slot(width, 22, |ui, bounds| {
            let style = Style::Custom(Font::new(13.).monospace());
            ui.text(bounds, "let width = 80; // 고정폭", style);
        });
        col.slot(width, 24, |ui, bounds| {
            let style = Style::Custom(Font::new(16.).family(family));
            let label = if family.is_empty() {
                "App font: none loaded".to_owned()
            } else {
                format!("App font: {family}")
            };
            ui.text(bounds, label, style);
        });
        col.slot(width, 66, |ui, bounds| {
            let style = Style::Custom(Font::new(14.));
            let text = "긴 글은 글꼴 폭에 맞춰 줄을 나눕니다. Wrapped lines follow the font 🎉";
            ui.text(bounds, fonts::wrap(text, style, bounds[2]), style);
        });
        col.slot(width, 40, |ui, [x, y, _, h]| {
            let open = Action::message(FileDialog::open_file()).id("font-dialog");
            ui.button([x, y, 160, h], "Load font file", open, Button::Normal);
        });
    });
}

pub(super) fn loaded_font(s: &mut State, result: Result<Option<Vec<std::path::PathBuf>>, String>) {
    // Call this from Application::file_dialog_finished. The Font example asks
    // for its dialog the same way as the File Picker example.
    let family = result.and_then(|paths| match paths.and_then(|p| p.into_iter().next()) {
        Some(path) => fonts::load(path).map(|names| names.into_iter().next()),
        None => Ok(None),
    });
    match family {
        Ok(Some(name)) => {
            s.status = format!("Loaded font: {name}");
            s.set("font.family", name);
        }
        Ok(None) => s.status = "Cancelled".into(),
        Err(error) => s.status = error,
    }
}

fn gradient(ui: &mut Ui, s: &State) {
    let radius = if s.on("setting.0") { 0 } else { 16 };
    let angle = if s.on("setting.1") { 180 } else { 90 };
    ui.flow().w(516).h(212).center().gap(12).children(|col| {
        col.slot(516, 100, |ui, [x, y, w, h]| {
            let colors = Gradient::new(angle)
                .stop(0., 0x1d4ed8)
                .stop(0.6, 0x7c3aed)
                .stop(1., 0xbe185d);
            ui.panel([x, y, w, h], Fill::Gradient(colors), radius);
            let label = [x + 20, y + (h - 28) / 2, w - 40, 28];
            ui.text(label, "Three color stops", Style::Heading.colored(0xffffff));
        });
        col.slot(516, 100, |ui, [x, y, w, h]| {
            for (i, fill) in [Fill::Blue, Fill::Green, Fill::Amber, Fill::Red]
                .into_iter()
                .enumerate()
            {
                ui.panel([x + w / 2 + i as i32 * 62, y + 14, 50, h - 28], fill, 8);
            }
            let fade = Gradient::new(angle)
                .stop(0.35, 0x111827)
                .stop_alpha(1., 0x111827, 0.);
            ui.panel([x, y, w, h], Fill::Gradient(fade), radius);
            let label = [x + 20, y + (h - 28) / 2, w / 2 - 20, 28];
            ui.text(label, "Fades to clear", Style::Heading.colored(0xffffff));
        });
    });
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.button" => &["Hide delete", "Compact height", "Faded"],
        "ui.check" => &["Default digest", "Compact height"],
        "ui.field" => &["Hide heading", "Compact height", "Edit while typing"],
        "ui.password" => &["Hide heading", "Compact height", "Edit while typing"],
        "ui.progress" => &["Hide label", "Thin bar", "Busy bar"],
        "ui.icons" => &["Fewer icons", "Muted icons", "Vectors"],
        "ui.text" => &["Hide last line", "Center text"],
        "ui.code" => &["Plain removal", "Hide numbers"],
        "ui.description" => &["Hide license", "Hide dividers"],
        "ui.separator" => &["Inset line", "Accent line"],
        "ui.status" => &["Hide detail", "Extra padding"],
        "ui.image" => &["Inset image", "Actual size"],
        "ui.pictures" => &["Stretch", "Decorative"],
        "ui.canvas" => &["Thick stroke", "Close path"],
        "ui.clipboard" => &["Hide paste", "Neutral copy"],
        "ui.popup" => &["Inset button", "Outline"],
        "ui.menu_bar" => &["Korean labels", "Disable export", "Hide the bar"],
        "ui.cursor" => &["Compact tiles", "Resize shapes only"],
        "ui.popup_window" => &["Transparent", "No focus"],
        "ui.title_bar" => &["Tall bar", "Move buttons", "Min size"],
        "ui.file" => &["Inset button", "Outline", "Square drop zone"],
        "ui.font" => &["Regular weight", "Narrow column"],
        "ui.gradient" => &["Square corners", "Top to bottom"],
        _ => &[],
    }
}

pub(super) fn requested_window(event: &Action) -> Option<Box<dyn Application>> {
    // In Application::dispatch, keep this event and call RedrawHandle::request.
    // Return the window from Application::take_new_window.
    struct DemoWindow {
        floating: Option<Popup>,
        chrome: Option<TitleBar>,
        blended: Option<BlendedTitleBar>,
        limits: WindowLimits,
        insets: TitleBarInsets,
        size: (i32, i32),
        text: String,
        closing: bool,
        dialog: bool,
        minimizing: bool,
        redraw: Option<RedrawHandle>,
    }
    impl Application for DemoWindow {
        fn popup(&self) -> Option<Popup> {
            self.floating
        }
        fn dialog_window(&self) -> bool {
            self.dialog
        }
        fn take_window_minimize_request(&mut self) -> bool {
            std::mem::take(&mut self.minimizing)
        }
        fn title_bar(&self) -> Option<TitleBar> {
            self.chrome
        }
        fn title_bar_insets_changed(&mut self, insets: TitleBarInsets) {
            self.insets = insets;
        }
        fn blended_title_bar(&self) -> Option<BlendedTitleBar> {
            self.blended
        }
        fn window_limits(&self) -> WindowLimits {
            self.limits
        }
        fn observes_window_events(&self) -> bool {
            true
        }
        fn window_ready(&mut self, redraw: RedrawHandle) {
            self.redraw = Some(redraw);
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            if let WindowEvent::Resized { width, height, .. } = event {
                self.size = (width, height);
            }
            false
        }
        fn take_window_close_request(&mut self) -> bool {
            self.closing
        }
        fn title(&self) -> &str {
            "Onbit window"
        }
        fn size(&self) -> (i32, i32) {
            self.size
        }
        fn value(&self, _: &str) -> &str {
            &self.text
        }
        fn edit(&mut self, _: &str, value: String) {
            self.text = value;
        }
        fn dispatch(&mut self, action: &Action) {
            // The limits are read again after the render that follows.
            if action.key() == "lock" {
                self.limits.resizable = !self.limits.resizable;
            }
            if action.key() == "minimize"
                && let Some(redraw) = &self.redraw
            {
                self.minimizing = true;
                redraw.request();
            }
            // The title bar is read again after the render that follows.
            if let Some(blended) = &mut self.blended {
                if action.key() == "title" {
                    blended.hide_title = !blended.hide_title;
                }
                if action.key() == "tint" {
                    blended.fill = if blended.fill == Fill::Canvas {
                        Fill::Sidebar
                    } else {
                        Fill::Canvas
                    };
                }
            }
            if action.key() == "close"
                && let Some(redraw) = &self.redraw
            {
                self.closing = true;
                redraw.request();
            }
        }
        fn render(&self) -> Ui {
            let (width, height) = self.size;
            let mut ui = Ui::default();
            let close = Action::message(()).id("close");
            if let Some(blended) = self.blended {
                ui.panel([0, 0, width, height], blended.fill, 0);
                let note = "The system title bar takes the window color.";
                ui.text([24, 24, width - 48, 24], note, Style::Body);
                let title = Action::message(()).id("title");
                let label = if blended.hide_title {
                    "Show title"
                } else {
                    "Hide title"
                };
                ui.button([24, 60, 112, 32], label, title, Button::Normal);
                let tint = Action::message(()).id("tint");
                ui.button([144, 60, 112, 32], "Change color", tint, Button::Normal);
                ui.button([264, 60, 96, 32], "Close", close, Button::Primary);
                return ui;
            }
            let Some(chrome) = self.chrome else {
                // The margin stays clear in a transparent popup.
                let card = [12, 12, width - 24, height - 24];
                ui.panel(card, Fill::SurfaceContainer, 16);
                ui.drag_region([12, 12, width - 24, 48]);
                let heading = if self.dialog {
                    "Dialog window"
                } else {
                    "Drag here"
                };
                ui.text([28, 24, width - 56, 24], heading, Style::Heading);
                ui.field([28, 68, width - 56, 34], "Type here", "text", false);
                ui.button([28, 118, 96, 32], "Close", close, Button::Primary);
                return ui;
            };
            // The bar disappears in fullscreen.
            let top = self.insets.height.max(chrome.height);
            ui.panel([0, 0, width, height], Fill::Card, 0);
            ui.panel([0, 0, width, top], Fill::Sidebar, 0);
            ui.drag_region([0, 0, width, top]);
            let left = self.insets.left + 12;
            ui.text([left, (top - 24) / 2, 160, 24], "Documents", Style::Heading);
            let x = width - self.insets.right - 84;
            ui.button([x, (top - 32) / 2, 72, 32], "Close", close, Button::Normal);
            let taken = format!(
                "Window buttons take {} at the left and {} at the right.",
                self.insets.left, self.insets.right
            );
            ui.text([24, top + 24, width - 48, 24], taken, Style::Body);
            let lock = Action::message(()).id("lock");
            let label = if self.limits.resizable {
                "Lock size"
            } else {
                "Unlock size"
            };
            ui.button([24, top + 60, 112, 32], label, lock, Button::Normal);
            let minimize = Action::message(()).id("minimize");
            ui.button(
                [144, top + 60, 112, 32],
                "Minimize",
                minimize,
                Button::Normal,
            );
            ui
        }
    }
    let floating = event.get::<Popup>().copied();
    let sample = event.get::<(TitleBar, WindowLimits)>().copied();
    let chrome = sample.map(|sample| sample.0);
    let blended = event.get::<BlendedTitleBar>().copied();
    let dialog = event.get::<WindowLimits>().is_some();
    let size = match (floating, chrome) {
        (Some(_), _) => (320, 180),
        (None, Some(_)) => (560, 320),
        (None, None) if dialog => (360, 200),
        (None, None) if blended.is_some() => (480, 240),
        (None, None) => return None,
    };
    Some(Box::new(DemoWindow {
        floating,
        chrome,
        blended,
        limits: sample.map_or_else(WindowLimits::new, |sample| sample.1),
        insets: TitleBarInsets::default(),
        size,
        text: String::new(),
        closing: false,
        dialog,
        minimizing: false,
        redraw: None,
    }))
}
