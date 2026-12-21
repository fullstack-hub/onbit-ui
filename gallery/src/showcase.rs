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
        "ui.file",
        "File Picker",
        "Choose a file without reading its contents.",
        file
    ),
];

fn button(ui: &mut Ui, s: &State) {
    let height = if s.on("setting.1") { 32 } else { 40 };
    ui.flow()
        .row()
        .w(504)
        .h(height * 2 + 16)
        .center()
        .gap(12)
        .children(|row| {
            row.button("Save changes")
                .w(160)
                .h(height)
                .primary()
                .on_click(|s| s.status = "Saved".into());
            row.button("Cancel")
                .w(160)
                .h(height)
                .on_click(|s| s.status = "Cancelled".into());
            if !s.on("setting.0") {
                row.button("Delete")
                    .w(160)
                    .h(height)
                    .danger()
                    .on_click(|s| s.status = "Deleted".into());
            }
            row.button("Learn more")
                .w(160)
                .h(height)
                .outline()
                .on_click(|s| s.status = "Outline".into());
            row.button("Add to list")
                .w(160)
                .h(height)
                .soft()
                .on_click(|s| s.status = "Soft".into());
            row.button("Skip")
                .w(160)
                .h(height)
                .plain()
                .on_click(|s| s.status = "Plain".into());
        });
}
fn check(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(320)
        .h(146)
        .center()
        .gap(if s.on("alternate") { 2 } else { 10 })
        .children(|col| {
            col.heading("Notifications");
            controls::Checkbox::new()
                .checked(s.on("updates"))
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Product updates")
                .on_change(|s, checked| {
                    s.set("updates", if checked { "1" } else { "0" });
                });
            controls::Checkbox::new()
                .checked(if s.get("digest").is_empty() {
                    s.on("setting.0")
                } else {
                    s.on("digest")
                })
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Weekly digest")
                .on_change(|s, checked| {
                    s.set("digest", if checked { "1" } else { "0" });
                });
        });
}
fn field(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("alternate") { 240 } else { 360 })
        .h(84)
        .center()
        .gap(10)
        .children(|col| {
            controls::TextInput::new()
                .show_label(!s.on("setting.0"))
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Display name", "Enter your name", "name")
                .on_submit(|s| s.status = "Input committed".into());
        });
}
fn password(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("alternate") { 240 } else { 360 })
        .h(84)
        .center()
        .gap(10)
        .children(|col| {
            controls::PasswordInput::new()
                .show_label(!s.on("setting.0"))
                .height(if s.on("setting.1") { 32 } else { 40 })
                .show(col, "Password", "Enter sample text", "secret")
                .on_submit(|s| s.status = "Input committed".into());
        });
}
fn progress(ui: &mut Ui, s: &State) {
    let value = s.get("progress").parse::<u32>().unwrap_or(60);
    ui.flow()
        .w(if s.on("alternate") { 224 } else { 340 })
        .h(138)
        .center()
        .gap(14)
        .children(|col| {
            controls::Progress::new()
                .maximum(100.)
                .height(if s.on("setting.1") { 14 } else { 24 })
                .show_label(!s.on("setting.0"))
                .show(col, "Processing:", value as f64);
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
            for icon in Icon::ALL.iter().skip(page * per_page).take(per_page) {
                grid.slot(180, 62, |ui, r| {
                    ui.row(r).px(4).py(8).gap(4).children(|row| {
                        row.slot(26, 40, |ui, [x, y, w, _]| {
                            let inset = if s.on("alternate") { 5 } else { 0 };
                            controls::Symbol::new()
                                .size(26 - 2 * inset)
                                .style(if s.on("setting.1") {
                                    Style::Muted
                                } else {
                                    Style::Accent
                                })
                                .show(ui, [x, y + 7, w, 26], *icon)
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
                    .line_numbers(!s.on("setting.1"))
                    .diff_marks(true)
                    .show(
                        ui,
                        bounds,
                        &[
                            (Line::Keyword, "fn scale(value: i32) -> i32 {"),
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
                            ("License", "MIT"),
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
fn image(ui: &mut Ui, s: &State) {
    use onbit_ui::media::Raster;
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
                        .show(
                            ui,
                            [x, y, w, h],
                            &Raster::from_rgb(320, 120, pixels).unwrap(),
                        )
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
fn clipboard(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("alternate") { 310 } else { 440 })
        .h(138)
        .center()
        .gap(12)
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
        });
}

fn popup(ui: &mut Ui, s: &State) {
    let choices = &["New", "Duplicate", "Rename"];
    ui.flow()
        .w(if s.on("setting.0") { 180 } else { 220 })
        .h(40)
        .center()
        .children(|col| {
            controls::PopupMenu::new()
                .variant(if s.on("setting.1") {
                    Variant::Outline
                } else {
                    Variant::Default
                })
                .height(40)
                .show(col, "Open menu", choices, move |s, index| {
                    s.status = index.map_or("Cancelled", |i| choices[i]).into();
                });
        });
}

fn file(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(if s.on("setting.0") { 180 } else { 220 })
        .h(40)
        .center()
        .children(|col| {
            controls::FilePicker::new()
                .variant(if s.on("setting.1") {
                    Variant::Outline
                } else {
                    Variant::Default
                })
                .height(40)
                .show(col, "Choose file", |s, result| {
                    s.status = result
                        .map(|path| {
                            path.and_then(|p| {
                                p.file_name().map(|v| v.to_string_lossy().into_owned())
                            })
                            .unwrap_or_else(|| "Cancelled".into())
                        })
                        .unwrap_or_else(|e| e);
                });
        });
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.button" => &["Hide delete", "Compact height"],
        "ui.check" => &["Default digest", "Compact height"],
        "ui.field" => &["Hide heading", "Compact height"],
        "ui.password" => &["Hide heading", "Compact height"],
        "ui.progress" => &["Hide label", "Thin bar"],
        "ui.icons" => &["Fewer icons", "Muted icons"],
        "ui.text" => &["Hide last line", "Center text"],
        "ui.code" => &["Plain removal", "Hide numbers"],
        "ui.description" => &["Hide license", "Hide dividers"],
        "ui.separator" => &["Inset line", "Accent line"],
        "ui.status" => &["Hide detail", "Extra padding"],
        "ui.image" => &["Inset image", "Actual size"],
        "ui.canvas" => &["Thick stroke", "Close path"],
        "ui.clipboard" => &["Hide paste", "Neutral copy"],
        "ui.popup" => &["Inset button", "Outline"],
        "ui.file" => &["Inset button", "Outline"],
        _ => &[],
    }
}
