fn button(ui: &mut Ui, _: &State) {
    ui.flow().row().w(504).h(96).center().gap(12).children(|row| {
        row.button("Save changes").w(160).primary().on_click(|s| s.status="Saved".into());
        row.button("Cancel").w(160).on_click(|s| s.status="Cancelled".into());
        row.button("Delete").w(160).danger().on_click(|s| s.status="Deleted".into());
        row.button("Learn more").w(160).outline().on_click(|s| s.status="Outline".into());
        row.button("Add to list").w(160).soft().on_click(|s| s.status="Soft".into());
        row.button("Skip").w(160).plain().on_click(|s| s.status="Plain".into());
    });
}

fn check(ui: &mut Ui, s: &State) {
    ui.flow().w(320).h(146).gap(pick!(10, 2)).children(|col| {
        col.heading("Notifications");
        col.checkbox("Product updates", s.on("updates")).on_change(|s, checked| {
            s.set("updates", if checked { "1" } else { "0" });
        });
        col.checkbox("Weekly digest", s.on("digest")).on_change(|s, checked| {
            s.set("digest", if checked { "1" } else { "0" });
        });
    });
}

fn field(ui: &mut Ui, _: &State) {
    ui.flow().w(pick!(360, 240)).h(84).gap(10).children(|col| {
        col.heading("Display name");
        col.field("Enter your name", "name")
            .on_submit(|s| s.status = "Input committed".into());
    });
}

fn password(ui: &mut Ui, _: &State) {
    ui.flow().w(pick!(360, 240)).h(84).gap(10).children(|col| {
        col.heading("Password");
        col.field("Enter sample text", "secret").secret()
            .on_submit(|s| s.status = "Input committed".into());
    });
}

fn progress(ui: &mut Ui, s: &State) {
    let value = s.get("progress").parse::<u32>().unwrap_or(60);
    ui.flow().w(pick!(340, 224)).h(138).gap(14).children(|col| {
        col.heading(&format!("Processing: {value}%"));
        col.progress(value as f64 / 100.0);
        col.button(if value == 100 { "Restart" } else { "Advance" })
            .on_click(|s| {
                let n = s.get("progress").parse::<usize>().unwrap_or(60);
                s.set("progress", ((n + 10) % 110).to_string());
            });
    });
}

fn icons(ui: &mut Ui, s: &State) {
    let size = pick!(26, 16);
    let page = s.get("icons").parse::<usize>().unwrap_or(0);
    for (i, icon) in Icon::ALL.iter().skip(page * 12).take(12).enumerate() {
        let x = (i % 4) as i32 * 180;
        let y = (i / 4) as i32 * 62;
        ui.icon([x, y, size, size], *icon, Style::Accent);
    }
}

fn typography(ui: &mut Ui, _: &State) {
    let w = pick!(390, 300);
    let step = 36 + pick!(5, 0);
    ui.text([0, 0, w, 36], "A quiet morning", Style::Title);
    ui.text([0, step, w, 36], "Chapter one", Style::Heading);
    ui.text([0, step * 2, w, 36], "The sun rises over the hills.", Style::Body);
    ui.text([0, step * 3, w, 36], "Continue reading", Style::Accent);
    ui.text([0, step * 4, w, 36], "Related stories", Style::Secondary);
}

fn code(ui: &mut Ui, _: &State) {
    let w = pick!(564, 426);
    ui.code_lines([0, 0, w, 132], &[
        (Line::Keyword, "fn scale(value: i32) -> i32 {"),
        (Line::Removed, "    value * 2"),
        (Line::Added, "    value * 3"),
        (Line::Plain, "}"),
    ]);
}

fn description(ui: &mut Ui, _: &State) {
    let w = pick!(540, 370);
    ui.description_list([0, 0, w, 156], &[
        ("Language", "Rust"), ("Backend", "Native"), ("License", "MIT"),
    ]);
}

fn separator(ui: &mut Ui, _: &State) {
    ui.text([0, 0, 404, 32], "General", Style::Heading);
    ui.separator([0, 50, 404, 1]);
    ui.text([0, 69, 404, 32], "Appearance", Style::Body);
}

fn status(ui: &mut Ui, _: &State) {
    ui.flow().w(588).h(132).bg(Fill::Sidebar).rounded(10).layers(|ui, b| {
        ui.text(b.at(18, 15, 520, 32), "Notes.txt", Style::Heading);
        ui.status_bar(b.at(0, 91, 588, 41), "Ready", "UTF-8");
    });
}

fn image(ui: &mut Ui, _: &State) {
    use onbit_ui::media::Raster;
    let w = pick!(480, 320);
    let h = pick!(180, 120);
    let pixels = vec![0x163651; 320 * 120];
    let image = Raster::from_rgb(320, 120, pixels).unwrap();
    ui.raster_image([0, 0, w, h], &image);
}

fn canvas(ui: &mut Ui, _: &State) {
    let color = pick!(Fill::Plot, Fill::Secondary);
    let points: Vec<_> = (0..=536).map(|i| {
        let angle = i as f32 * std::f32::consts::TAU / 268.;
        [2. + i as f32, 90. - 66. * angle.sin()]
    }).collect();
    Canvas::stroke(ui, [0, 0, 540, 180], &points, 3., color);
}

fn clipboard(ui: &mut Ui, _: &State) {
    ui.flow().w(pick!(440, 310)).h(138).gap(12).children(|col| {
        col.field("Type or paste text", "clip")
            .on_submit(|s| s.status = "Input committed".into());
        col.slot(440, 40, |ui, bounds| {
            ui.row(bounds).gap(10).children(|row| {
                row.button("Copy").primary().on_click(|s| {
                    if s.interactive {
                        s.status = services::copy_text(s.get("clip"))
                            .map(|_| "Copied".into()).unwrap_or_else(|e| e);
                    }
                });
                row.button("Paste").on_click(|s| {
                    if s.interactive {
                        match services::paste_text() {
                            Ok(v) => s.set("clip", v),
                            Err(e) => s.status = e,
                        }
                    }
                });
            });
        });
    });
}

fn popup(ui: &mut Ui, _: &State) {
    ui.flow().w(220).h(40).center().children(|col| {
        col.button("Open menu").on_click(|s| {
            if s.interactive {
                let choices = ["New", "Duplicate", "Rename"];
                s.status = services::popup_menu(&choices)
                    .map_or("Cancelled", |i| choices[i]).into();
            }
        });
    });
}

fn file(ui: &mut Ui, _: &State) {
    ui.flow().w(220).h(40).center().children(|col| {
        col.button("Choose file").on_click(|s| {
            if s.interactive {
                s.status = services::pick_file().map(|opt| {
                    opt.and_then(|p| {
                        p.file_name().map(|v| v.to_string_lossy().into_owned())
                    })
                        .unwrap_or_else(|| "Cancelled".into())
                }).unwrap_or_else(|e| e);
            }
        });
    });
}
