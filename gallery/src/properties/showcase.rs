fn button(ui: &mut Ui, _: &State) {
    ui.flow().row().w(504).h(96).center().gap(12).children(|row| {
        row.button_width("Save changes", "show:Saved", 160).primary();
        row.button_width("Cancel", "show:Cancelled", 160);
        row.button_width("Delete", "show:Deleted", 160).danger();
        row.button_width("Learn more", "show:Outline", 160).outline();
        row.button_width("Add to list", "show:Soft", 160).soft();
        row.button_width("Skip", "show:Plain", 160).plain();
    });
}

fn check(ui: &mut Ui, s: &State) {
    ui.flow().w(320).h(146).gap(pick!(10, 2)).children(|col| {
        col.heading("Notifications");
        col.checkbox("Product updates", "updates", s.on("updates"));
        col.checkbox("Weekly digest", "digest", s.on("digest"));
    });
}

fn field(ui: &mut Ui, _: &State) {
    ui.flow().w(pick!(360, 240)).h(84).gap(10).children(|col| {
        col.heading("Display name");
        col.field("Enter your name", "name");
    });
}

fn password(ui: &mut Ui, _: &State) {
    ui.flow().w(pick!(360, 240)).h(84).gap(10).children(|col| {
        col.heading("Password");
        col.field("Enter sample text", "secret").secret();
    });
}

fn progress(ui: &mut Ui, s: &State) {
    let value = s.get("progress").parse::<u32>().unwrap_or(60);
    ui.flow().w(pick!(340, 224)).h(138).gap(14).children(|col| {
        col.heading(&format!("Processing: {value}%"));
        col.progress(value as f64 / 100.0);
        col.button(if value == 100 { "Restart" } else { "Advance" }, "advance");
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
    use naru_ui::media::Raster;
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
        col.field("Type or paste text", "clip");
        col.slot(440, 40, |ui, bounds| {
            ui.row(bounds).gap(10).children(|row| {
                row.button("Copy", "clip.copy").primary();
                row.button("Paste", "clip.paste");
            });
        });
    });
}

fn popup(ui: &mut Ui, _: &State) {
    ui.flow().w(220).h(40).center().children(|col| {
        col.button("Open menu", "popup");
    });
    // Invoke the system menu on the popup event.
    let _open = || services::popup_menu(&["New", "Duplicate", "Rename"]);
}

fn file(ui: &mut Ui, _: &State) {
    ui.flow().w(220).h(40).center().children(|col| {
        col.button("Choose file", "file");
    });
    // In the file event handler, call services::pick_file().
    let _pick = || services::pick_file();
}
