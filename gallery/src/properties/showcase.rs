fn button(ui: &mut Ui, s: &State) {
    let height=if s.on("setting.1") {32} else {40};
    let opacity=if s.on("setting.2") {0.4} else {1.};
    ui.flow().row().w(504).h(height*2+16).center().gap(12).children(|row| {
        row.button("Save changes").tooltip("Write the changes to disk").w(160).h(height).opacity(opacity).primary().on_click(|s| s.status="Saved".into());
        row.button("Cancel").w(160).h(height).opacity(opacity).on_click(|s| s.status="Cancelled".into());
        if !s.on("setting.0") {
            row.button("Delete").w(160).h(height).opacity(opacity).danger()
                .on_click(|s| s.status="Deleted".into());
        }
        row.button("Learn more").w(160).h(height).opacity(opacity).outline().on_click(|s| s.status="Outline".into());
        row.button("Add to list").w(160).h(height).opacity(opacity).soft().on_click(|s| s.status="Soft".into());
        row.button("Skip").w(160).h(height).opacity(opacity).plain().on_click(|s| s.status="Plain".into());
    });
}

fn button_alt(ui: &mut Ui, s: &State) {
    // One button behind the whole card. Later items are drawn on it.
    let card = [0, 0, 360, 160];
    ui.panel(card, Fill::Card, 16);
    ui.button(card, "", Action::status("Opened").id("card"), Button::Plain);
    ui.label_action("card", "Open Studio");
    ui.text([16, 16, 200, 24], "Studio", Style::Heading);
    let info = Action::status("Info").id("info");
    ui.button([248, 112, 96, 32], "Info", info, Button::Normal);
}

fn check(ui: &mut Ui, s: &State) {
    ui.flow().w(320).h(196).gap(pick!(10, 2)).children(|col| {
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
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "All notifications")
            .on_change(|s, checked| {
                let value = if checked { "1" } else { "0" };
                s.set("updates", value);
                s.set("digest", value);
            });
        controls::Checkbox::new()
            .checked(updates)
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "Product updates")
            .on_change(|s, checked| {
                s.set("updates", if checked { "1" } else { "0" });
            });
        controls::Checkbox::new()
            .checked(digest)
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "Weekly digest")
            .on_change(|s, checked| {
                s.set("digest", if checked { "1" } else { "0" });
            });
    });
}

fn field(ui: &mut Ui, s: &State) {
    let typing = s.on("setting.2");
    // Lines come and go above the input, which moves and keeps its caret.
    let lines = if typing { s.get("name").chars().count() % 3 } else { 0 };
    ui.flow().w(pick!(360, 240)).h(if typing {118} else {84} + 36 * lines as i32).gap(10).children(|col| {
        for _ in 0..lines {
            col.text("The input moves as you type.");
        }
        let input = controls::TextInput::new()
            .show_label(!s.on("setting.0"))
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "Display name", "Enter your name", "name");
        let input = if typing { input.edit_while_typing() } else { input };
        input.on_submit(|s| s.status = "Input committed".into());
        if typing {
            col.text(&format!("Characters: {}", s.get("name").chars().count()));
        }
    });
}

fn password(ui: &mut Ui, s: &State) {
    let typing = s.on("setting.2");
    ui.flow().w(pick!(360, 240)).h(if typing {118} else {84}).gap(10).children(|col| {
        let input = controls::PasswordInput::new()
            .show_label(!s.on("setting.0"))
            .height(if s.on("setting.1") {32} else {40})
            .show(col, "Password", "Enter sample text", "secret");
        let input = if typing { input.edit_while_typing() } else { input };
        input.on_submit(|s| s.status = "Input committed".into());
        if typing {
            col.text(&format!("Characters: {}", s.get("secret").chars().count()));
        }
    });
}

fn progress(ui: &mut Ui, s: &State) {
    let value = s.get("progress").parse::<u32>().unwrap_or(60);
    ui.flow().w(pick!(340, 224)).h(160).gap(14).children(|col| {
        controls::Progress::new()
            .maximum(100.).height(if s.on("setting.1") {14} else {24})
            .show_label(!s.on("setting.0"))
            .indeterminate(s.on("setting.2"))
            .accessibility_label(String::from("Processing"))
            .show(col, "Processing:", value as f64);
        col.slot(pick!(340, 224), 8, |ui, [x, y, w, h]| {
            // A bar drawn by the application. Screen readers find the system
            // bar that lies there unseen.
            ui.progress_accessibility([x, y, w, h], "Drawn progress", Some(value as f64 / 100.));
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
        let symbol = controls::Symbol::new()
            .size(size)
            .style(if s.on("setting.1") {Style::Muted} else {Style::Accent});
        if s.on("setting.2") {
            symbol.show(ui, [x, y, 26, 26], app_icon(i));
        } else {
            symbol.show(ui, [x, y, 26, 26], *icon);
        }
    }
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
            .rust(true)
        .line_numbers(!s.on("setting.1"))
        .diff_marks(true)
        .show(
            ui,
            [0, 0, w, 132],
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
                ("License", "GPL-3.0-only"),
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

fn cursor(ui: &mut Ui, s: &State) {
    let shapes = [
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
    let shapes = if s.on("setting.1") { &shapes[3..7] } else { &shapes[..] };
    for (i, &(name, shape)) in shapes.iter().enumerate() {
        let (column, row) = (i as i32 % 4, i as i32 / 4);
        let rect = [column * 188, row * (tile + 12), 180, tile];
        ui.panel(rect, Fill::Card, 8);
        ui.text([rect[0] + 16, rect[1] + (tile - 24) / 2, 148, 24], name, Style::Body);
        controls::CursorArea::new().cursor(shape).show(ui, rect);
    }
}

fn popup_window(ui: &mut Ui, s: &State) {
    let spec = Popup::new()
        .transparent(s.on("setting.0"))
        .focusable(!s.on("setting.1"))
        .always_on_top(pick!(false, true))
        .close_on_outside_click(true)
        .anchor(320, 200);
    let open = Action::message(spec).id("open-popup");
    ui.button([0, 0, 140, 40], "Open popup", open, Button::Primary);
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
    let open = Action::message((spec, limits)).id("open-title-bar");
    ui.button([0, 0, 140, height], "Open window", open, Button::Primary);
    // Screen readers report this window as a dialog.
    let dialog = Action::message(WindowLimits::new()).id("open-dialog");
    ui.button([148, 0, 140, height], "Open dialog", dialog, Button::Normal);
    // The system title bar in the color of the window.
    let bar = BlendedTitleBar::new(Fill::Canvas);
    let open = Action::message(bar).id("open-blended");
    ui.button([296, 0, 140, height], "Open blended", open, Button::Normal);
}

fn clipboard(ui: &mut Ui, s: &State) {
    let sample = swatch();
    ui.flow().w(pick!(440, 310)).h(214).gap(8).children(|col| {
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
                    .show_image(row, &sample, "Copy image", "Paste image", |s, picture| {
                        pasted(Some(picture));
                        s.set("pasted", "1");
                        s.status = "Image pasted".into();
                    });
            });
        });
        col.slot(440, 32, |ui, [x, y, _, _]| {
            ui.raster_image([x, y, 48, 32], &sample);
            if s.on("pasted") && let Some(kept) = pasted(None) {
                ui.raster_image([x + 64, y, 48, 32], &kept);
            }
        });
    });
}

fn popup(ui: &mut Ui, s: &State) {
    let items = vec![
        MenuItem::new("New", "New").shortcut(Shortcut::primary('n')),
        MenuItem::new("Duplicate", "Duplicate").enabled(false),
        MenuItem::separator(),
        MenuItem::new("Show details", "Show details").checked(true),
        MenuItem::submenu("Move to", vec![MenuItem::new("Archive", "Archive")]),
    ];
    ui.flow()
        .w(if s.on("setting.0") { 180 } else { 220 })
        .h(40)
        .center()
        .children(|col| {
            controls::PopupMenu::new()
                .variant(if s.on("setting.1") {Variant::Outline} else {Variant::Default})
                .height(40)
                .at(None)
                .show_items(col, "Open menu", items, |s, id| {
                    s.status = id.unwrap_or_else(|| "Cancelled".into());
                });
        });
}

fn menu_bar(ui: &mut Ui, s: &State) {
    // Return this from Application::menu_bar.
    let korean = s.on("setting.0");
    let export = MenuItem::new("export", if korean { "내보내기" } else { "Export" })
        .shortcut(Shortcut::primary('e'))
        .enabled(!s.on("setting.1"));
    let close = MenuItem::standard(
        StandardItem::Close,
        if korean { "윈도우 닫기" } else { "Close Window" },
    );
    let bar = MenuBar::new()
        .menu(Menu::new(if korean { "파일" } else { "File" }, vec![export, close]))
        .menu(Menu::edit(Vec::new()));
    ui.flow().w(440).h(40).center().children(|col| {
        col.button(&format!("Show {} menus", bar.menus.len()))
            .on_click(|s| s.toggle("menubar"));
    });
    if s.on("setting.2") {
        // Application::menu_bar_visible returns false. macOS keeps its menu.
        ui.text([0, 0, 320, 24], "Hidden on Windows and Linux", Style::Muted);
    }
}

fn file(ui: &mut Ui, s: &State) {
    let width = if s.on("setting.0") { 130 } else { 150 };
    let radius = if s.on("setting.2") { 0 } else { 8 };
    let variant = if s.on("setting.1") { Variant::Outline } else { Variant::Default };
    ui.flow().w(width * 4 + 24).h(200).gap(8).children(|col| {
        col.slot(width * 4 + 24, 40, |ui, bounds| {
            ui.row(bounds).gap(8).children(|row| {
                let picker = || controls::FilePicker::new().variant(variant).width(width);
                picker().show(row, "Choose file", |s, result| {
                    s.status = file_result(result.map(|path| path.map(|p| vec![p])));
                });
                picker().dialog(row, "Choose files", FileDialog::open_files());
                picker().dialog(row, "Choose folder", FileDialog::folder());
                picker().dialog(row, "Save as", FileDialog::save().file_name("Untitled.txt"));
            });
        });
        col.slot(width * 4 + 24, 40, |ui, bounds| {
            ui.row(bounds).gap(8).children(|row| {
                let picker = || controls::FilePicker::new().variant(variant).width(width);
                picker().dialog(row, "Choose folders", FileDialog::folders());
                // Windows and Linux open the dialog for several files.
                picker().dialog(row, "Files or folders", FileDialog::files_and_folders());
            });
        });
        col.slot(width * 4 + 24, 96, |ui, [x, y, w, h]| {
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

fn font(ui: &mut Ui, s: &State) {
    let weight = if s.on("setting.0") { Weight::REGULAR } else { Weight::BOLD };
    let width = if s.on("setting.1") { 300 } else { 460 };
    let title = Style::Custom(Font::new(28.).weight(weight));
    ui.text([0, 0, width, 38], "Quiet harbor 항구", title);
    let muted = Style::Muted.with_font(Font::new(12.5).weight(Weight::MEDIUM));
    ui.text([0, 42, width, 22], "12.5 medium, muted 보조 글", muted);
    let fixed = Style::Custom(Font::new(13.).monospace());
    ui.text([0, 68, width, 22], "let width = 80; // 고정폭", fixed);
    let family = s.get("font.family");
    let label = if family.is_empty() { "App font: none loaded".to_owned() } else { format!("App font: {family}") };
    ui.text([0, 94, width, 24], label, Style::Custom(Font::new(16.).family(family)));
    let body = Style::Custom(Font::new(14.));
    let text = "긴 글은 글꼴 폭에 맞춰 줄을 나눕니다. Wrapped lines follow the font 🎉";
    ui.text([0, 122, width, 66], fonts::wrap(text, body, width), body);
    let open = Action::message(FileDialog::open_file()).id("font-dialog");
    ui.button([0, 192, 160, 40], "Load font file", open, Button::Normal);
}

fn gradient(ui: &mut Ui, s: &State) {
    let radius = if s.on("setting.0") { 0 } else { 16 };
    let angle = if s.on("setting.1") { 180 } else { 90 };
    let colors = Gradient::new(angle).stop(0., 0x1d4ed8).stop(0.6, 0x7c3aed).stop(1., 0xbe185d);
    ui.panel([0, 0, 516, 100], Fill::Gradient(colors), radius);
    ui.text([20, 36, 476, 28], "Three color stops", Style::Heading.colored(0xffffff));
    for (i, fill) in [Fill::Blue, Fill::Green, Fill::Amber, Fill::Red].into_iter().enumerate() {
        ui.panel([258 + i as i32 * 62, 126, 50, 72], fill, 8);
    }
    let fade = Gradient::new(angle).stop(0.35, 0x111827).stop_alpha(1., 0x111827, 0.);
    ui.panel([0, 112, 516, 100], Fill::Gradient(fade), radius);
    ui.text([20, 148, 238, 28], "Fades to clear", Style::Heading.colored(0xffffff));
}

fn pictures(ui: &mut Ui, s: &State) {
    use media::{Image, ImageFit};
    static PNG: std::sync::OnceLock<Image> = std::sync::OnceLock::new();
    let png = PNG.get_or_init(|| Image::from_png(include_bytes!("sunset.png")).unwrap());
    let fit = if s.on("setting.0") { ImageFit::Stretch } else { ImageFit::Contain };
    let name = if s.on("setting.1") { "" } else { "Sunset over two hills" };
    ui.image([0, 0, pick!(320, 180), 160], png, fit, name);
}
