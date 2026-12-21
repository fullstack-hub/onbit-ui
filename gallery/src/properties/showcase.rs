fn button(ui: &mut Ui, s: &State) {
    let height=if s.on("setting.1") {32} else {40};
    ui.flow().row().w(504).h(height*2+16).center().gap(12).children(|row| {
        row.button("Save changes").w(160).h(height).primary().on_click(|s| s.status="Saved".into());
        row.button("Cancel").w(160).h(height).on_click(|s| s.status="Cancelled".into());
        if !s.on("setting.0") { row.button("Delete").w(160).h(height).danger().on_click(|s| s.status="Deleted".into()); }
        row.button("Learn more").w(160).h(height).outline().on_click(|s| s.status="Outline".into());
        row.button("Add to list").w(160).h(height).soft().on_click(|s| s.status="Soft".into());
        row.button("Skip").w(160).h(height).plain().on_click(|s| s.status="Plain".into());
    });
}

fn check(ui: &mut Ui, s: &State) {
    ui.flow().w(320).h(146).gap(pick!(10, 2)).children(|col| {
        col.heading("Notifications");
        controls::Checkbox::new()
            .checked(s.on("updates"))
            .height(if s.on("setting.1") {32} else {40})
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
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "Weekly digest")
            .on_change(|s, checked| {
                s.set("digest", if checked { "1" } else { "0" });
            });
    });
}

fn field(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(360, 240)).h(84).gap(10).children(|col| {
        controls::TextInput::new()
            .show_label(!s.on("setting.0"))
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "Display name", "Enter your name", "name")
            .on_submit(|s| s.status = "Input committed".into());
    });
}

fn password(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(360, 240)).h(84).gap(10).children(|col| {
        controls::PasswordInput::new()
            .show_label(!s.on("setting.0"))
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "Password", "Enter sample text", "secret")
            .on_submit(|s| s.status = "Input committed".into());
    });
}

fn progress(ui: &mut Ui, s: &State) {
    let value = s.get("progress").parse::<u32>().unwrap_or(60);
    ui.flow().w(pick!(340, 224)).h(138).gap(14).children(|col| {
        controls::Progress::new()
            .maximum(100.).height(if s.on("setting.1") {14} else {24})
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
    let size = pick!(26, 16);
    let per_page = if s.on("setting.0") { 8 } else { 12 };
    let page = s.get("icons").parse::<usize>().unwrap_or(0);
    for (i, icon) in Icon::ALL
        .iter()
        .skip(page * per_page)
        .take(per_page)
        .enumerate()
    {
        let x = (i % 4) as i32 * 180;
        let y = (i / 4) as i32 * 62;
        controls::Symbol::new()
            .size(size)
            .style(if s.on("setting.1") {Style::Muted} else {Style::Accent})
            .show(ui, [x, y, 26, 26], *icon);
    }
}

fn typography(ui: &mut Ui, s: &State) {
    let w = pick!(390, 300);
    let step = 36 + pick!(5, 0);
    controls::Typography::new()
        .style(Style::Title)
        .centered(s.on("setting.1"))
        .show(ui, [0, 0, w, 36], "A quiet morning");
    controls::Typography::new()
        .style(Style::Heading)
        .centered(s.on("setting.1"))
        .show(ui, [0, step, w, 36], "Chapter one");
    controls::Typography::new()
        .style(Style::Body)
        .centered(s.on("setting.1"))
        .show(ui, [0, step * 2, w, 36], "The sun rises over the hills.");
    controls::Typography::new()
        .style(Style::Accent)
        .centered(s.on("setting.1"))
        .show(ui, [0, step * 3, w, 36], "Continue reading");
    if !s.on("setting.0") {
        controls::Typography::new()
            .style(Style::Secondary)
            .centered(s.on("setting.1"))
            .show(ui, [0, step * 4, w, 36], "Related stories");
    }
}

fn code(ui: &mut Ui, s: &State) {
    let w = pick!(564, 426);
    controls::CodeBlock::new()
        .line_numbers(!s.on("setting.1"))
        .diff_marks(true)
        .show(
            ui,
            [0, 0, w, 132],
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
        );
}

fn description(ui: &mut Ui, s: &State) {
    let w = pick!(540, 370);
    controls::DescriptionList::new()
        .label_percent(33)
        .dividers(!s.on("setting.1"))
        .show(
            ui,
            [0, 0, w, 156],
            &[
                ("Language", "Rust"),
                ("Backend", "Native"),
                ("License", "MIT"),
            ][..if s.on("setting.0") { 2 } else { 3 }],
        );
}

fn separator(ui: &mut Ui, s: &State) {
    ui.text([0, 0, 404, 32], "General", Style::Heading);
    let inset = if s.on("setting.0") { 24 } else { 0 };
    controls::Separator::new()
        .inset(inset)
        .fill(if s.on("setting.1") {Fill::Plot} else {Fill::Line})
        .show(ui, [0, 50, 404, 1]);
    ui.text([0, 69, 404, 32], "Appearance", Style::Body);
}

fn status(ui: &mut Ui, s: &State) {
    ui.flow()
        .w(588)
        .h(132)
        .bg(Fill::Sidebar)
        .rounded(10)
        .layers(|ui, b| {
            ui.text(b.at(18, 15, 520, 32), "Notes.txt", Style::Heading);
            controls::StatusBar::new()
                .show_detail(!s.on("setting.0"))
                .padding(if s.on("setting.1") {22} else {10})
                .show(ui, b.at(0, 91, 588, 41), "Ready", "UTF-8");
        });
}

fn image(ui: &mut Ui, s: &State) {
    use onbit_ui::media::Raster;
    let w = pick!(480, 320);
    let h = pick!(180, 120);
    let pixels = vec![0x163651; 320 * 120];
    let image = Raster::from_rgb(320, 120, pixels).unwrap();
    controls::Image::new()
        .inset(if s.on("setting.0") { 20 } else { 0 })
        .upscale(!s.on("setting.1"))
        .show(ui, [0, 0, w, h], &image);
}

fn canvas(ui: &mut Ui, s: &State) {
    let color = pick!(Fill::Plot, Fill::Secondary);
    let points: Vec<_> = (0..=536)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::TAU / 268.;
            [2. + i as f32, 90. - 66. * angle.sin()]
        })
        .collect();
    controls::Stroke::new().closed(s.on("setting.1"))
        .width(if s.on("setting.0") { 6. } else { 3. })
        .color(color)
        .show(ui, [0, 0, 540, 180], &points);
}

fn clipboard(ui: &mut Ui, s: &State) {
    ui.flow().w(pick!(440, 310)).h(138).gap(12).children(|col| {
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
                .variant(if s.on("setting.1") {Variant::Outline} else {Variant::Default})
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
                .variant(if s.on("setting.1") {Variant::Outline} else {Variant::Default})
                .height(40)
                .show(col, "Choose file", |s, result| {
                    s.status = result
                        .map(|path| {
                            path.and_then(|p| {
                                p.file_name()
                                    .map(|v| v.to_string_lossy().into_owned())
                            })
                            .unwrap_or_else(|| "Cancelled".into())
                        })
                        .unwrap_or_else(|e| e);
                });
        });
}
