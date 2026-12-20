use crate::Demo;
use naru_ui::{widgets::*, *};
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
pub const CASES: &[&str] = &[
    "ui.check|updates",
    "ui.button|show:Saved",
    "ui.progress|advance",
    "ui.icons|icons.next",
    "ui.button|@dark",
    "ui.button|@theme",
];
fn button(ui: &mut Ui, _: &State) {
    ui.flow()
        .row()
        .w(444)
        .h(40)
        .center()
        .gap(12)
        .children(|row| {
            row.button("Save changes", "show:Saved").primary();
            row.button("Cancel", "show:Cancelled");
            row.button("Delete", "show:Deleted").danger();
        });
}
fn check(ui: &mut Ui, s: &State) {
    ui.flow().w(320).h(146).center().gap(10).children(|col| {
        col.heading("Notifications");
        col.checkbox("Product updates", "updates", s.on("updates"));
        col.checkbox("Weekly digest", "digest", s.on("digest"));
    });
}
fn field(ui: &mut Ui, _: &State) {
    ui.flow().w(360).h(84).center().gap(10).children(|col| {
        col.heading("Display name");
        col.field("Enter your name", "name");
    });
}
fn password(ui: &mut Ui, _: &State) {
    ui.flow().w(360).h(84).center().gap(10).children(|col| {
        col.heading("Password");
        col.field("Enter sample text", "secret").secret();
    });
}
fn progress(ui: &mut Ui, s: &State) {
    let value = s.get("progress").parse::<u32>().unwrap_or(60);
    ui.flow().w(340).h(138).center().gap(14).children(|col| {
        col.heading(&format!("Processing    {value}%"));
        col.progress(value as f64 / 100.0);
        col.button(if value == 100 { "Restart" } else { "Advance" }, "advance");
    });
}
fn icons(ui: &mut Ui, s: &State) {
    let page = s.get("icons").parse::<usize>().unwrap_or(0);
    for (i, icon) in Icon::ALL.iter().skip(page * 12).take(12).enumerate() {
        let x = i as i32 % 4 * 190;
        let y = i as i32 / 4 * 65;
        ui.icon([x + 6, y + 14, 26, 26], *icon, Style::Accent);
        ui.button(
            [x + 36, y + 8, 151, 40],
            format!("{icon:?}"),
            format!("show:{}", icon.as_str()),
            Button::Row,
        );
    }
    ui.button(
        [225, 202, 104, 32],
        "Previous",
        "icons.prev",
        Button::Normal,
    );
    ui.text(
        [355, 202, 76, 32],
        format!("{} / {}", page + 1, Icon::ALL.len().div_ceil(12)),
        Style::Body,
    );
    ui.button([430, 202, 104, 32], "Next", "icons.next", Button::Normal);
}
fn typography(ui: &mut Ui, _: &State) {
    for (i, (label, style)) in [
        ("A quiet morning", Style::Title),
        ("Chapter one", Style::Heading),
        ("The sun rises over the hills.", Style::Body),
        ("Continue reading", Style::Accent),
        ("Related stories", Style::Secondary),
    ]
    .into_iter()
    .enumerate()
    {
        ui.text([186, 20 + i as i32 * 41, 390, 36], label, style);
    }
}
fn code(ui: &mut Ui, _: &State) {
    ui.code_lines(
        [98, 56, 564, 132],
        &[
            (Line::Keyword, "fn scale(value: i32) -> i32 {"),
            (Line::Removed, "    value * 2"),
            (Line::Added, "    value * 3"),
            (Line::Plain, "}"),
        ],
    );
}
fn description(ui: &mut Ui, _: &State) {
    ui.description_list(
        [110, 46, 540, 156],
        &[
            ("Language", "Rust"),
            ("Backend", "Native"),
            ("License", "Example"),
        ],
    );
}
fn separator(ui: &mut Ui, _: &State) {
    ui.text([178, 72, 404, 32], "General", Style::Heading);
    ui.separator([178, 122, 404, 1]);
    ui.text([178, 140, 404, 32], "Appearance", Style::Body);
}
fn status(ui: &mut Ui, _: &State) {
    ui.panel([86, 55, 588, 132], Fill::Sidebar, 10);
    ui.text([104, 70, 520, 32], "Notes.txt", Style::Heading);
    ui.status_bar([86, 146, 588, 41], "Ready", "UTF-8");
}
fn image(ui: &mut Ui, _: &State) {
    use naru_ui::media::Raster;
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
    ui.raster_image(
        [140, 34, 480, 180],
        &Raster::from_rgb(320, 120, pixels).unwrap(),
    );
}
fn canvas(ui: &mut Ui, _: &State) {
    let mut c = Canvas::new(90, 30);
    for i in 1..90 {
        let f = |x: i32| 15 + (11. * (x as f64 / 8.).sin()) as i32;
        c.line([i - 1, f(i - 1)], [i, f(i)], Fill::Blue);
    }
    c.draw(ui, [110, 34, 540, 180]);
}
fn clipboard(ui: &mut Ui, _: &State) {
    ui.field([160, 65, 440, 40], "Sample text", "clip", false);
    ui.button([160, 124, 210, 36], "Copy", "clip.copy", Button::Primary);
    ui.button([390, 124, 210, 36], "Paste", "clip.paste", Button::Normal);
}
fn popup(ui: &mut Ui, _: &State) {
    ui.button([270, 99, 220, 40], "Open menu", "popup", Button::Normal);
}
fn file(ui: &mut Ui, _: &State) {
    ui.button([270, 99, 220, 40], "Choose file", "file", Button::Normal);
}
pub fn action(s: &mut State, a: &str, interactive: bool) -> bool {
    if let Some(label) = a.strip_prefix("show:") {
        s.status = label.into();
        return true;
    }
    match a {
        "updates" | "digest" => s.toggle(a),
        "advance" => {
            let n = s.get("progress").parse::<usize>().unwrap_or(60);
            s.set("progress", ((n + 10) % 110).to_string())
        }
        "icons.next" | "icons.prev" => {
            let p = s.get("icons").parse::<usize>().unwrap_or(0);
            let n = Icon::ALL.len().div_ceil(12);
            s.set(
                "icons",
                ((p + if a == "icons.next" { 1 } else { n - 1 }) % n).to_string(),
            )
        }
        "clip.copy" | "clip.paste" | "popup" | "file" if !interactive => {}
        "clip.copy" => {
            s.status = services::copy_text(s.get("clip"))
                .map(|_| "Copied".into())
                .unwrap_or_else(|e| e)
        }
        "clip.paste" => match services::paste_text() {
            Ok(v) => s.set("clip", v),
            Err(e) => s.status = e,
        },
        "popup" => {
            let choices = ["New", "Duplicate", "Rename"];
            s.status = services::popup_menu(&choices)
                .map_or("Cancelled", |i| choices[i])
                .into()
        }
        "file" => {
            s.status = services::pick_file()
                .map(|opt| {
                    opt.and_then(|p| p.file_name().map(|v| v.to_string_lossy().into_owned()))
                        .unwrap_or_else(|| "Cancelled".into())
                })
                .unwrap_or_else(|e| e)
        }
        _ => return false,
    }
    true
}
