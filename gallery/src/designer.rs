use super::*;
use naru_ui::forms::SliderRange;
use std::collections::BTreeMap;

#[derive(Clone)]
pub(super) struct Designer {
    primary: u32,
    secondary: u32,
    contrast: Contrast,
    values: BTreeMap<String, String>,
    notice: String,
}

pub(super) enum Outcome {
    Apply(u32, u32, Contrast),
    Cancel,
    Defaults,
}
#[derive(Clone)]
enum Command {
    Palette(u32, u32),
    Recommend,
    Image(usize),
    Contrast(Contrast),
    Apply,
    Cancel,
    Defaults,
    Copy,
}

impl Designer {
    pub(super) fn new(theme: Theme, contrast: Contrast) -> Self {
        let mut this = Self {
            primary: theme.primary(),
            secondary: theme.secondary(),
            contrast,
            values: BTreeMap::new(),
            notice: String::new(),
        };
        this.sync();
        this
    }
    fn sync(&mut self) {
        self.sync_color("primary", false);
        self.sync_color("secondary", false);
    }
    fn sync_color(&mut self, name: &str, preserve_invalid: bool) {
        let color = if name == "primary" {
            self.primary
        } else {
            self.secondary
        };
        {
            let key = format!("designer.{name}");
            let invalid = preserve_invalid
                && self
                    .values
                    .get(&key)
                    .is_some_and(|v| parse_hex(v).is_none());
            if !invalid {
                self.values
                    .insert(format!("designer.{name}"), format!("#{color:06X}"));
            }
            for (suffix, shift) in [("r", 16), ("g", 8), ("b", 0)] {
                self.values.insert(
                    format!("designer.{name}.{suffix}"),
                    ((color >> shift) & 255).to_string(),
                );
            }
        }
    }
    pub(super) fn value(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }
    pub(super) fn edit(&mut self, key: &str, value: String) {
        if !key.starts_with("designer.") {
            return;
        }
        self.values.insert(key.to_owned(), value.clone());
        let name = if key.starts_with("designer.primary") {
            "primary"
        } else if key.starts_with("designer.secondary") {
            "secondary"
        } else {
            return;
        };
        let current = if name == "primary" {
            self.primary
        } else {
            self.secondary
        };
        let parsed = if key == format!("designer.{name}") {
            parse_hex(&value)
        } else {
            let shift = match key.rsplit('.').next() {
                Some("r") => 16,
                Some("g") => 8,
                Some("b") => 0,
                _ => return,
            };
            value
                .parse::<u32>()
                .ok()
                .filter(|v| *v <= 255)
                .map(|v| (current & !(255 << shift)) | (v << shift))
        };
        if let Some(color) = parsed {
            if name == "primary" {
                self.primary = color;
            } else {
                self.secondary = color;
            }
            self.sync_color(name, key != format!("designer.{name}"));
            self.notice = if self.valid() {
                String::new()
            } else {
                "Enter a six-digit HEX color (#RRGGBB).".into()
            };
        } else {
            self.notice = "Enter a six-digit HEX color (#RRGGBB).".into();
        }
    }
    fn valid(&self) -> bool {
        parse_hex(self.value("designer.primary")).is_some()
            && parse_hex(self.value("designer.secondary")).is_some()
    }
    pub(super) fn dispatch(&mut self, action: &Action, interactive: bool) -> Option<Outcome> {
        let command = action.get::<Command>()?;
        match *command {
            Command::Palette(primary, secondary) => {
                self.primary = primary;
                self.secondary = secondary;
                self.sync();
                self.notice.clear();
            }
            Command::Recommend => {
                self.secondary = Theme::from_seed(self.primary, false).secondary();
                self.sync_color("secondary", true);
                self.notice = if self.valid() {
                    String::new()
                } else {
                    "Enter a six-digit HEX color (#RRGGBB).".into()
                };
            }
            Command::Image(index) => {
                if let Some(image) = super::surfaces::landscape_images().get(index)
                    && let Some((primary, secondary)) = extract_colors(image)
                {
                    self.primary = primary;
                    self.secondary = secondary;
                    self.sync();
                    self.notice.clear();
                }
            }
            Command::Contrast(level) => self.contrast = level,
            Command::Apply => {
                if !self.valid() {
                    return None;
                }
                return Some(Outcome::Apply(self.primary, self.secondary, self.contrast));
            }
            Command::Cancel => return Some(Outcome::Cancel),
            Command::Defaults => return Some(Outcome::Defaults),
            Command::Copy => {
                if !interactive || !self.valid() {
                    return None;
                }
                let code = format!(
                    "use naru_ui::{{Theme, Contrast}};\nlet light = Theme::Light.with_colors(0x{p:06X}, 0x{s:06X}).contrast(Contrast::{level:?});\nlet dark = Theme::Dark.with_colors(0x{p:06X}, 0x{s:06X}).contrast(Contrast::{level:?});",
                    p = self.primary,
                    s = self.secondary,
                    level = self.contrast
                );
                self.notice = services::copy_text(&code)
                    .map(|_| "Rust code copied.".to_owned())
                    .unwrap_or_else(|_| "Could not copy Rust code.".to_owned());
            }
        }
        None
    }
    pub(super) fn render(&self, ui: &mut Ui) {
        ui.panel([244, 0, 876, 790], Fill::Canvas, 0);
        ui.text([270, 18, 650, 34], "Theme builder", Style::Title);
        ui.text(
            [270, 54, 700, 25],
            "Create a palette and compare light and dark appearances.",
            Style::Muted,
        );
        ui.panel([270, 92, 330, 620], Fill::Card, 12);
        ui.text([288, 105, 292, 27], "Color palette", Style::Heading);
        for (i, (primary, secondary)) in [
            (0x6750A4, 0x625B71),
            (0x006E5A, 0x4C635A),
            (0xB3261E, 0x775651),
            (0x005AC1, 0x535F70),
            (0x825500, 0x705C2E),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 288 + i as i32 * 56;
            ui.label_action(
                format!("designer.palette.{i}"),
                format!(
                    "Use {} palette",
                    ["Iris", "Jade", "Clay", "Ocean", "Honey"][i]
                ),
            );
            if (primary, secondary) == (self.primary, self.secondary) {
                ui.panel([x - 4, 137, 52, 38], Fill::Blue, 11);
                ui.panel([x - 2, 139, 48, 34], Fill::Card, 9);
            }
            ui.panel([x, 141, 44, 30], Fill::Rgb(primary), 8);
            ui.panel([x + 26, 153, 14, 14], Fill::Rgb(secondary), 7);
            ui.button(
                [x, 141, 44, 30],
                "",
                Action::message(Command::Palette(primary, secondary))
                    .id(format!("designer.palette.{i}")),
                Button::Plain,
            );
        }
        ui.text([288, 176, 292, 21], "Extract from image", Style::Small);
        for (i, image) in super::surfaces::landscape_images().iter().enumerate() {
            let x = 288 + i as i32 * 98;
            ui.raster_image([x, 200, 88, 44], image);
            let id = format!("designer.image.{i}");
            ui.label_action(&id, format!("Extract colors from image {}", i + 1));
            ui.button(
                [x, 200, 88, 44],
                "",
                Action::message(Command::Image(i)).id(id),
                Button::Plain,
            );
        }
        ui.button(
            [288, 252, 292, 30],
            "Suggest from primary",
            Action::message(Command::Recommend).id("designer.recommend"),
            Button::Normal,
        );
        self.editor(ui, "Primary", "primary", self.primary, 292);
        self.editor(ui, "Secondary", "secondary", self.secondary, 426);
        ui.text([288, 564, 292, 24], "Contrast", Style::Heading);
        for (i, (label, level)) in [
            ("Standard", Contrast::Standard),
            ("Medium", Contrast::Medium),
            ("High", Contrast::High),
        ]
        .into_iter()
        .enumerate()
        {
            ui.button(
                [288 + i as i32 * 97, 592, 90, 32],
                label,
                Action::message(Command::Contrast(level)).id(format!("designer.contrast.{i}")),
                if self.contrast == level {
                    Button::Selected
                } else {
                    Button::Normal
                },
            );
        }
        ui.text(
            [288, 647, 292, 48],
            &self.notice,
            if self.notice.starts_with("Enter") {
                Style::Red
            } else {
                Style::Muted
            },
        );
        self.preview(ui, [616, 92, 233, 620], false);
        self.preview(ui, [861, 92, 233, 620], true);
        for (x, w, label, command, style) in [
            (270, 100, "Reset", Command::Defaults, Button::Normal),
            (744, 112, "Copy Rust", Command::Copy, Button::Normal),
            (864, 100, "Cancel", Command::Cancel, Button::Normal),
            (972, 122, "Apply", Command::Apply, Button::Primary),
        ] {
            ui.button(
                [x, 735, w, 38],
                label,
                Action::message(command).id(format!("designer.{label}")),
                style,
            );
        }
    }
    fn editor(&self, ui: &mut Ui, title: &str, name: &str, color: u32, y: i32) {
        ui.text([288, y, 160, 24], title, Style::Heading);
        ui.panel([536, y, 44, 24], Fill::Rgb(color), 6);
        let key = format!("designer.{name}");
        ui.field([288, y + 30, 292, 32], "#RRGGBB", &key, false);
        for (i, (label, suffix)) in [("R", "r"), ("G", "g"), ("B", "b")].into_iter().enumerate() {
            let y = y + 65 + i as i32 * 23;
            let key = format!("designer.{name}.{suffix}");
            ui.text([288, y, 20, 21], label, Style::Small);
            ui.range_slider(
                [310, y, 215, 21],
                &format!("{title} {label}"),
                &key,
                // The live channel is supplied by value(). Keep a stable range so dragging
                // cannot destroy the native slider during its own change signal.
                SliderRange::new(0, 255, 0).unwrap(),
            );
            ui.text([534, y, 46, 21], self.value(&key), Style::Small);
        }
    }
    fn preview(&self, ui: &mut Ui, [x, y, w, h]: [i32; 4], dark: bool) {
        let theme = (if dark { Theme::Dark } else { Theme::Light })
            .with_colors(self.primary, self.secondary)
            .contrast(self.contrast);
        let canvas = theme.fill(Fill::Canvas);
        let card = theme.fill(Fill::Card);
        let foreground = theme.ink(Style::Body);
        let accent = theme.fill(Fill::Blue);
        let muted = Style::Muted.colored(theme.ink(Style::Muted));
        let heading = Style::Heading.colored(foreground);
        ui.panel([x, y, w, h], Fill::Line, 14);
        ui.panel([x + 1, y + 1, w - 2, h - 2], Fill::Rgb(canvas), 13);
        ui.text(
            [x + 16, y + 14, w - 32, 26],
            if dark { "Dark" } else { "Light" },
            heading,
        );
        ui.panel([x + 12, y + 52, w - 24, 195], Fill::Rgb(card), 12);
        let (selection, ink) = theme.pair(Fill::Selected);
        ui.panel([x + 24, y + 66, 88, 25], Fill::Rgb(selection), 12);
        ui.centered_text(
            [x + 24, y + 66, 88, 25],
            "In progress",
            Style::Small.colored(ink),
        );
        ui.text([x + 24, y + 100, w - 48, 27], "Design review", heading);
        ui.text(
            [x + 24, y + 128, w - 48, 24],
            "6 of 8 tasks complete",
            muted,
        );
        ui.panel([x + 24, y + 162, w - 48, 6], Fill::Rgb(selection), 3);
        ui.panel(
            [x + 24, y + 162, (w - 48) * 3 / 4, 6],
            Fill::Rgb(theme.ink(Style::Secondary)),
            3,
        );
        ui.panel([x + 24, y + 186, w - 48, 40], Fill::Rgb(accent), 10);
        ui.centered_text(
            [x + 24, y + 186, w - 48, 40],
            "View tasks",
            Style::Color(theme.ink(Style::OnPrimary)),
        );
        ui.text([x + 16, y + 261, w - 32, 26], "Color roles", heading);
        for (i, (label, role)) in [
            ("Primary", Fill::Blue),
            ("Secondary", Fill::Secondary),
            ("Selected", Fill::Selected),
            ("Tint", Fill::Tint),
            ("Surface", Fill::Card),
        ]
        .into_iter()
        .enumerate()
        {
            let sy = y + 300 + i as i32 * 49;
            let (bg, fg) = theme.pair(role);
            ui.panel([x + 14, sy, w - 28, 41], Fill::Rgb(bg), 9);
            ui.text([x + 23, sy, 92, 41], label, Style::Body.colored(fg));
            ui.text(
                [x + w - 101, sy, 89, 41],
                format!("#{bg:06X}"),
                Style::Mono.colored(fg),
            );
        }
        for (i, (label, role)) in [
            ("Body on surface", Fill::Card),
            ("Label on primary", Fill::Blue),
        ]
        .into_iter()
        .enumerate()
        {
            let (bg, fg) = theme.pair(role);
            let sy = y + 553 + i as i32 * 26;
            ui.text([x + 16, sy, 132, 22], label, muted);
            ui.text(
                [x + w - 76, sy, 64, 22],
                format!("{:.1}:1", contrast_ratio(fg, bg)),
                Style::Body.colored(foreground),
            );
        }
    }
}
// Quantize rendered RGB pixels into 32-level bins, then use the actual mean of
// each populated bin. Alpha is used as coverage, so invisible pixels do not bias it.
fn extract_colors(image: &naru_ui::media::Raster) -> Option<(u32, u32)> {
    let mut bins = BTreeMap::<u16, (u64, u64, u64, u64)>::new();
    for pixel in image.rgba().as_chunks::<4>().0 {
        let weight = u64::from(pixel[3]);
        if weight == 0 {
            continue;
        }
        let key = (u16::from(pixel[0] >> 5) << 6)
            | (u16::from(pixel[1] >> 5) << 3)
            | u16::from(pixel[2] >> 5);
        let bin = bins.entry(key).or_default();
        bin.0 += weight;
        bin.1 += u64::from(pixel[0]) * weight;
        bin.2 += u64::from(pixel[1]) * weight;
        bin.3 += u64::from(pixel[2]) * weight;
    }
    let mut colors: Vec<_> = bins
        .values()
        .map(|&(n, r, g, b)| {
            (
                n,
                ((r / n) as u32) << 16 | ((g / n) as u32) << 8 | (b / n) as u32,
            )
        })
        .collect();
    colors.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let primary = colors.first()?.1;
    let distance = |a: u32, b: u32| -> u64 {
        [16, 8, 0]
            .into_iter()
            .map(|s| {
                let d = ((a >> s) & 255) as i64 - ((b >> s) & 255) as i64;
                (d * d) as u64
            })
            .sum()
    };
    // Favor prominent colors while avoiding an almost identical second swatch.
    let secondary = colors
        .iter()
        .skip(1)
        .max_by_key(|&&(weight, color)| weight * distance(primary, color))
        .map(|v| v.1)
        .unwrap_or(primary);
    Some((primary, secondary))
}
fn parse_hex(value: &str) -> Option<u32> {
    let value = value.trim().strip_prefix('#').unwrap_or(value.trim());
    (value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(value, 16).ok())
        .flatten()
}
fn contrast_ratio(a: u32, b: u32) -> f64 {
    fn lum(c: u32) -> f64 {
        let f = |s: u32| {
            let v = ((c >> s) & 255u32) as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
    }
    let (a, b) = (lum(a) + 0.05, lum(b) + 0.05);
    a.max(b) / a.min(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn send(d: &mut Designer, cmd: Command) -> Option<Outcome> {
        d.dispatch(&Action::message(cmd), false)
    }
    #[test]
    fn commands_work_without_interactive_side_effects() {
        let mut d = Designer::new(Theme::Light, Contrast::Standard);
        send(&mut d, Command::Palette(0x123456, 0xabcdef));
        assert_eq!((d.primary, d.secondary), (0x123456, 0xabcdef));
        send(&mut d, Command::Contrast(Contrast::High));
        assert!(matches!(
            send(&mut d, Command::Apply),
            Some(Outcome::Apply(0x123456, 0xabcdef, Contrast::High))
        ));
        assert!(matches!(
            send(&mut d, Command::Cancel),
            Some(Outcome::Cancel)
        ));
        assert!(matches!(
            send(&mut d, Command::Defaults),
            Some(Outcome::Defaults)
        ));
        let notice = d.notice.clone();
        send(&mut d, Command::Copy);
        assert_eq!(d.notice, notice);
    }
    #[test]
    fn invalid_hex_survives_other_edits_and_slider_changes() {
        let mut d = Designer::new(Theme::Light, Contrast::Standard);
        d.edit("designer.primary", "#12Z".into());
        d.edit("designer.secondary", "#123456".into());
        d.edit("designer.primary.b", "255".into());
        assert_eq!(d.value("designer.primary"), "#12Z");
        assert!(send(&mut d, Command::Apply).is_none());
        d.edit("designer.primary", "#1234FF".into());
        assert!(matches!(
            send(&mut d, Command::Apply),
            Some(Outcome::Apply(0x1234ff, 0x123456, _))
        ));
    }
    #[test]
    fn extracts_from_pixels_and_ignores_transparent_pixels() {
        let image = naru_ui::media::Raster::from_rgba(
            3,
            1,
            vec![255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255],
        )
        .unwrap();
        assert_eq!(extract_colors(&image), Some((0xff0000, 0x0000ff)));
        let transparent = naru_ui::media::Raster::from_rgba(1, 1, vec![0, 255, 0, 0]).unwrap();
        assert_eq!(extract_colors(&transparent), None);
        let mut d = Designer::new(Theme::Light, Contrast::Standard);
        let expected = extract_colors(&super::super::surfaces::landscape_images()[0]).unwrap();
        send(&mut d, Command::Image(0));
        assert_eq!((d.primary, d.secondary), expected);
    }
    #[test]
    fn controls_fit_and_do_not_overlap() {
        let mut ui = Ui::default();
        Designer::new(Theme::Light, Contrast::Standard).render(&mut ui);
        let controls: Vec<_> = ui
            .items
            .iter()
            .filter(|it| matches!(it.kind, Kind::Btn(_) | Kind::Field(_) | Kind::Range(_)))
            .collect();
        for (i, a) in controls.iter().enumerate() {
            let [x, y, w, h] = a.rect;
            assert!(
                x >= 244 && y >= 0 && x + w <= 1120 && y + h <= 790 && w > 0 && h > 0,
                "{:?}",
                a.rect
            );
            for b in &controls[i + 1..] {
                let [bx, by, bw, bh] = b.rect;
                assert!(
                    x + w <= bx || bx + bw <= x || y + h <= by || by + bh <= y,
                    "{:?} {:?}",
                    a.rect,
                    b.rect
                );
            }
        }
    }
    #[test]
    fn edits_validate_hex_and_keep_channels_in_sync() {
        let mut d = Designer::new(Theme::Light, Contrast::Standard);
        d.edit("designer.primary", "#12AB34".into());
        assert_eq!(d.primary, 0x12ab34);
        assert_eq!(d.value("designer.primary.g"), "171");
        d.edit("designer.primary", "#12Z".into());
        assert!(d.dispatch(&Action::message(Command::Apply), true).is_none());
        d.edit("designer.primary.b", "255".into());
        assert_eq!(d.value("designer.primary"), "#12Z");
        assert_eq!(d.primary, 0x12abff);
    }
}
