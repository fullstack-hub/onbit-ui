use super::*;
use onbit_ui::forms::SliderRange;
use std::collections::BTreeMap;

mod image;

const TONE_NUMBERS: [u8; 13] = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 99, 100];

#[derive(Clone)]
pub(super) struct Designer {
    primary: u32,
    secondary: Option<u32>,
    neutral: Option<u32>,
    contrast: Contrast,
    values: BTreeMap<String, String>,
    notice: String,
    has_error: bool,
}

pub(super) enum Outcome {
    Apply(Colors, Contrast),
    Cancel,
    Defaults,
}

#[derive(Clone, Copy)]
enum Command {
    Palette(u32),
    SecondaryAutomatic,
    SecondaryOverride,
    Neutral(Option<u32>),
    Image(usize),
    OpenImage,
    Contrast(Contrast),
    Apply,
    Cancel,
    Defaults,
    Copy,
}

impl Designer {
    pub(super) fn new(theme: Theme, contrast: Contrast) -> Self {
        let mut this = Self {
            primary: theme.seed(),
            secondary: theme.secondary_seed(),
            neutral: theme.neutral_seed(),
            contrast,
            values: BTreeMap::new(),
            notice: String::new(),
            has_error: false,
        };
        this.sync();
        this
    }

    fn theme(&self, dark: bool) -> Theme {
        let theme = match self.secondary {
            Some(secondary) => {
                (if dark { Theme::Dark } else { Theme::Light }).with_colors(self.primary, secondary)
            }
            None => Theme::from_seed(self.primary, dark),
        };
        self.neutral
            .map_or(theme, |tint| theme.neutral(tint))
            .contrast(self.contrast)
    }

    fn secondary_color(&self) -> u32 {
        self.secondary
            .unwrap_or_else(|| Theme::from_seed(self.primary, false).fill(Fill::Secondary))
    }

    fn sync(&mut self) {
        self.sync_color("primary", self.primary, false);
        self.sync_color("secondary", self.secondary_color(), false);
    }

    fn sync_color(&mut self, name: &str, color: u32, preserve_invalid: bool) {
        let key = format!("designer.{name}");
        if !preserve_invalid || parse_hex(self.value(&key)).is_some() {
            self.values.insert(key, format!("#{color:06X}"));
        }
        for (suffix, shift) in [("r", 16), ("g", 8), ("b", 0)] {
            self.values.insert(
                format!("designer.{name}.{suffix}"),
                ((color >> shift) & 255).to_string(),
            );
        }
    }

    pub(super) fn value(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }

    pub(super) fn edit(&mut self, key: &str, value: String) {
        let Some(field) = key.strip_prefix("designer.") else {
            return;
        };
        let (name, channel) = field.split_once('.').unwrap_or((field, ""));
        let current = match name {
            "primary" => self.primary,
            "secondary" if self.secondary.is_some() => self.secondary_color(),
            _ => return,
        };
        self.values.insert(key.to_owned(), value.clone());
        let parsed = if channel.is_empty() {
            parse_hex(&value)
        } else {
            let shift = match channel {
                "r" => 16,
                "g" => 8,
                "b" => 0,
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
                if self.secondary.is_none() {
                    self.sync_color("secondary", self.secondary_color(), false);
                }
            } else {
                self.secondary = Some(color);
            }
            self.sync_color(name, color, !channel.is_empty());
            self.validate();
        } else {
            self.set_notice(
                if channel.is_empty() {
                    "Enter a six-digit HEX color (#RRGGBB)."
                } else {
                    "RGB channels go from 0 to 255."
                },
                true,
            );
        }
    }

    fn valid(&self) -> bool {
        parse_hex(self.value("designer.primary")).is_some()
            && (self.secondary.is_none() || parse_hex(self.value("designer.secondary")).is_some())
    }

    fn validate(&mut self) {
        if self.valid() {
            self.set_notice("", false);
        } else {
            self.set_notice("Enter a six-digit HEX color (#RRGGBB).", true);
        }
    }

    fn set_notice(&mut self, notice: &str, is_error: bool) {
        self.notice = notice.into();
        self.has_error = is_error;
    }

    fn use_seed(&mut self, seed: u32) {
        self.primary = seed;
        self.secondary = None;
        self.sync();
        self.validate();
    }

    fn rust_code(&self) -> String {
        let tint = self
            .neutral
            .map_or(String::new(), |rgb| format!(".neutral(0x{rgb:06X})"));
        let build = |mode, dark| match self.secondary {
            Some(secondary) => format!(
                "Theme::{mode}.with_colors(0x{:06X}, 0x{secondary:06X}){tint}",
                self.primary
            ),
            None => format!("Theme::from_seed(0x{:06X}, {dark}){tint}", self.primary),
        };
        format!(
            "use onbit_ui::{{Contrast, Theme}};\nlet light = {}.contrast(Contrast::{:?});\nlet dark = {}.contrast(Contrast::{:?});",
            build("Light", false),
            self.contrast,
            build("Dark", true),
            self.contrast
        )
    }

    pub(super) fn dispatch(&mut self, action: &Action, interactive: bool) -> Option<Outcome> {
        match *action.get::<Command>()? {
            Command::Palette(seed) => self.use_seed(seed),
            Command::SecondaryAutomatic => {
                self.secondary = None;
                self.sync_color("secondary", self.secondary_color(), false);
                self.validate();
            }
            Command::SecondaryOverride if self.secondary.is_none() => {
                self.secondary = Some(self.secondary_color());
                self.validate();
            }
            Command::Image(index) => {
                if let Some(image) = super::surfaces::landscape_images().get(index)
                    && let Some(seed) = image::seed_from_rgba(image.rgba())
                {
                    self.use_seed(seed);
                }
            }
            Command::OpenImage if interactive => match services::pick_file() {
                Ok(Some(path)) => match image::read_seed(&path) {
                    Ok(seed) => self.use_seed(seed),
                    Err(error) => self.set_notice(error, true),
                },
                Ok(None) => {}
                Err(_) => self.set_notice("Could not open the file picker.", true),
            },
            Command::Contrast(level) => self.contrast = level,
            Command::Neutral(tint) => self.neutral = tint,
            Command::Apply if self.valid() => {
                let colors = Colors {
                    primary: self.primary,
                    secondary: self.secondary,
                    neutral: self.neutral,
                };
                return Some(Outcome::Apply(colors, self.contrast));
            }
            Command::Cancel => return Some(Outcome::Cancel),
            Command::Defaults => return Some(Outcome::Defaults),
            Command::Copy if interactive && self.valid() => {
                if services::copy_text(&self.rust_code()).is_ok() {
                    self.set_notice("Rust code copied.", false);
                } else {
                    self.set_notice("Could not copy Rust code.", true);
                }
            }
            _ => {}
        }
        None
    }
    pub(super) fn render(&self, ui: &mut Ui) {
        ui.panel([244, 0, 876, 790], Fill::Canvas, 0);
        ui.text([270, 18, 650, 34], "Theme builder", Style::Title);
        ui.text(
            [270, 54, 700, 25],
            "Generate a Material 3 palette and compare light and dark roles.",
            Style::Muted,
        );
        ui.panel([270, 92, 330, 620], Fill::Card, 12);
        ui.text([288, 105, 292, 27], "Seed palettes", Style::Heading);
        for (i, (name, seed)) in [
            ("Iris", 0x6750A4),
            ("Jade", 0x006E5A),
            ("Clay", 0xB3261E),
            ("Ocean", 0x005AC1),
            ("Honey", 0x825500),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 288 + i as i32 * 56;
            let id = format!("designer.palette.{i}");
            ui.label_action(&id, format!("Use {name} seed color"));
            if seed == self.primary {
                ui.panel([x - 4, 137, 52, 38], Fill::Blue, 11);
                ui.panel([x - 2, 139, 48, 34], Fill::Card, 9);
            }
            ui.panel([x, 141, 44, 30], Fill::Rgb(seed), 8);
            ui.button(
                [x, 141, 44, 30],
                "",
                Action::message(Command::Palette(seed)).id(id),
                Button::Plain,
            );
        }
        ui.text([288, 185, 155, 28], "Seed from image", Style::Small);
        ui.button(
            [446, 185, 134, 28],
            "Open image…",
            Action::message(Command::OpenImage).id("designer.image.open"),
            Button::Normal,
        );
        ui.text([288, 219, 292, 21], "Sample images", Style::Small);
        for (i, image) in super::surfaces::landscape_images().iter().enumerate() {
            let x = 288 + i as i32 * 98;
            ui.raster_image([x, 244, 88, 36], image);
            let id = format!("designer.image.{i}");
            ui.label_action(&id, format!("Extract a seed from example image {}", i + 1));
            ui.button(
                [x, 244, 88, 36],
                "",
                Action::message(Command::Image(i)).id(id),
                Button::Plain,
            );
        }
        self.editor(ui, "Seed color", "primary", self.primary, 298, true);
        let custom = self.secondary.is_some();
        self.editor(
            ui,
            "Secondary",
            "secondary",
            self.secondary_color(),
            431,
            custom,
        );
        for (x, label, id, command, selected) in [
            (
                395,
                "Automatic",
                "automatic",
                Command::SecondaryAutomatic,
                !custom,
            ),
            (
                490,
                "Custom",
                "override",
                Command::SecondaryOverride,
                custom,
            ),
        ] {
            ui.button(
                [x, 431, 90, 24],
                label,
                Action::message(command).id(format!("designer.secondary.{id}")),
                if selected {
                    Button::Selected
                } else {
                    Button::Normal
                },
            );
        }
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
        ui.text([288, 630, 292, 22], "Neutral tint", Style::Small);
        for (i, (label, tint)) in [
            ("From seed", None),
            ("Cool", Some(0x5A6B85)),
            ("Warm", Some(0x85705A)),
        ]
        .into_iter()
        .enumerate()
        {
            ui.button(
                [288 + i as i32 * 97, 652, 90, 28],
                label,
                Action::message(Command::Neutral(tint)).id(format!("designer.neutral.{i}")),
                if self.neutral == tint {
                    Button::Selected
                } else {
                    Button::Normal
                },
            );
        }
        ui.text(
            [288, 685, 292, 24],
            &self.notice,
            if self.has_error {
                Style::Red
            } else {
                Style::Muted
            },
        );

        let light = self.theme(false);
        let dark = self.theme(true);
        Self::preview(ui, 616, light, "Light");
        Self::preview(ui, 861, dark, "Dark");
        Self::tonal_palette(ui, light);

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

    fn editor(&self, ui: &mut Ui, title: &str, name: &str, color: u32, y: i32, editable: bool) {
        ui.text([288, y, 106, 24], title, Style::Heading);
        let key = format!("designer.{name}");
        if !editable {
            for (offset, mode, dark) in [(32, "Light", false), (65, "Dark", true)] {
                let rgb = self.theme(dark).secondary();
                ui.panel([288, y + offset, 26, 26], Fill::Rgb(rgb), 7);
                ui.text([325, y + offset, 85, 26], mode, Style::Body);
                ui.text(
                    [418, y + offset, 150, 26],
                    format!("#{rgb:06X}"),
                    Style::Mono,
                );
            }
            return;
        }

        ui.panel([536, y + 30, 44, 32], Fill::Rgb(color), 6);
        ui.field([288, y + 30, 236, 32], "#RRGGBB", &key, false);
        for (i, (label, suffix)) in [("R", "r"), ("G", "g"), ("B", "b")].into_iter().enumerate() {
            let y = y + 65 + i as i32 * 21;
            let key = format!("designer.{name}.{suffix}");
            ui.text([288, y, 20, 21], label, Style::Small);
            ui.range_slider(
                [310, y, 215, 21],
                &format!("{title} {label}"),
                &key,
                // The live value comes from value(). A stable range lets the native
                // slider survive its change signal.
                SliderRange::new(0, 255, 0).unwrap(),
            );
            ui.text([534, y, 46, 21], self.value(&key), Style::Small);
        }
    }

    fn preview(ui: &mut Ui, x: i32, theme: Theme, mode: &str) {
        let foreground = theme.ink(Style::Body);
        let heading = Style::Heading.colored(foreground);
        let muted = Style::Muted.colored(theme.ink(Style::Muted));
        ui.panel([x, 92, 233, 330], Fill::Line, 14);
        ui.panel(
            [x + 1, 93, 231, 328],
            Fill::Rgb(theme.fill(Fill::Canvas)),
            13,
        );
        ui.text([x + 16, 106, 201, 26], mode, heading);

        ui.panel(
            [x + 12, 135, 209, 103],
            Fill::Rgb(theme.fill(Fill::Card)),
            12,
        );
        ui.text([x + 24, 144, 185, 24], "Design review", heading);
        let (selection, on_selection) = theme.pair(Fill::Selected);
        ui.panel([x + 24, 176, 87, 24], Fill::Rgb(selection), 12);
        ui.centered_text(
            [x + 24, 176, 87, 24],
            "In progress",
            Style::Small.colored(on_selection),
        );
        let (primary, on_primary) = theme.pair(Fill::Blue);
        ui.panel([x + 24, 208, 185, 6], Fill::Rgb(selection), 3);
        ui.panel([x + 24, 208, 139, 6], Fill::Rgb(primary), 3);

        for (i, (label, role)) in [
            ("Primary", Fill::Blue),
            ("Secondary", Fill::Secondary),
            ("Tertiary", Fill::Tertiary),
            ("Selected", Fill::Selected),
            ("Surface", Fill::Card),
        ]
        .into_iter()
        .enumerate()
        {
            let sy = 249 + i as i32 * 29;
            let (background, ink) = theme.pair(role);
            ui.panel([x + 14, sy, 205, 25], Fill::Rgb(background), 8);
            ui.text([x + 23, sy, 96, 25], label, Style::Small.colored(ink));
            ui.centered_text(
                [x + 126, sy, 86, 25],
                format!("#{background:06X}"),
                Style::Mono.colored(ink),
            );
        }
        ui.text([x + 16, 395, 134, 20], "Primary contrast", muted);
        ui.centered_text(
            [x + 152, 395, 63, 20],
            format!("{:.1}:1", contrast_ratio(on_primary, primary)),
            Style::Small.colored(foreground),
        );
    }

    fn tonal_palette(ui: &mut Ui, theme: Theme) {
        ui.panel([616, 432, 478, 280], Fill::Card, 12);
        ui.text([632, 443, 446, 24], "Tonal palettes", Style::Heading);
        for (i, tone) in TONE_NUMBERS.into_iter().enumerate() {
            ui.centered_text(
                [
                    727 + i as i32 * 27,
                    471,
                    if tone == 100 { 38 } else { 27 },
                    20,
                ],
                tone.to_string(),
                Style::Small,
            );
        }
        for (i, (label, family)) in [
            ("Primary", TonalFamily::Primary),
            ("Secondary", TonalFamily::Secondary),
            ("Tertiary", TonalFamily::Tertiary),
            ("Neutral", TonalFamily::Neutral),
            ("Neutral variant", TonalFamily::NeutralVariant),
            ("Error", TonalFamily::Error),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 498 + i as i32 * 32;
            ui.text([632, y, 92, 23], label, Style::Small);
            for (column, color) in theme.tones(family).into_iter().enumerate() {
                let x = 727 + column as i32 * 27;
                let width = if column + 1 == TONE_NUMBERS.len() {
                    37
                } else {
                    26
                };
                // Keep the sampled tone exact, including white on light and black on dark.
                if matches!(TONE_NUMBERS[column], 0 | 10 | 95 | 99 | 100) {
                    ui.panel([x, y, width, 23], Fill::Outline, 3);
                    ui.panel([x + 1, y + 1, width - 2, 21], Fill::Rgb(color), 2);
                } else {
                    ui.panel([x, y, width, 23], Fill::Rgb(color), 3);
                }
            }
        }
    }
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
        send(&mut d, Command::Palette(0x123456));
        assert_eq!((d.primary, d.secondary), (0x123456, None));
        send(&mut d, Command::Contrast(Contrast::High));
        assert!(matches!(
            send(&mut d, Command::Apply),
            Some(Outcome::Apply(
                Colors {
                    primary: 0x123456,
                    secondary: None,
                    neutral: None,
                },
                Contrast::High
            ))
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
        send(&mut d, Command::OpenImage);
        assert_eq!(d.notice, notice);
    }
    #[test]
    fn invalid_hex_survives_other_edits_and_slider_changes() {
        let mut d = Designer::new(Theme::Light, Contrast::Standard);
        d.edit("designer.primary", "#12Z".into());
        send(&mut d, Command::SecondaryOverride);
        d.edit("designer.secondary", "#123456".into());
        d.edit("designer.primary.b", "255".into());
        assert_eq!(d.value("designer.primary"), "#12Z");
        assert!(send(&mut d, Command::Apply).is_none());
        d.edit("designer.primary", "#1234FF".into());
        assert!(matches!(
            send(&mut d, Command::Apply),
            Some(Outcome::Apply(
                Colors {
                    primary: 0x1234ff,
                    secondary: Some(0x123456),
                    ..
                },
                _
            ))
        ));
        send(&mut d, Command::SecondaryAutomatic);
        assert!(matches!(
            send(&mut d, Command::Apply),
            Some(Outcome::Apply(
                Colors {
                    primary: 0x1234ff,
                    secondary: None,
                    ..
                },
                _
            ))
        ));
    }
    #[test]
    fn extracts_from_pixels_and_ignores_transparent_pixels() {
        let image = onbit_ui::media::Raster::from_rgba(
            3,
            1,
            vec![255, 0, 0, 255, 0, 255, 0, 0, 0, 255, 0, 0],
        )
        .unwrap();
        assert_eq!(image::seed_from_rgba(image.rgba()), Some(0xff0000));
        let transparent = onbit_ui::media::Raster::from_rgba(1, 1, vec![0, 255, 0, 0]).unwrap();
        assert_eq!(image::seed_from_rgba(transparent.rgba()), None);
        let mut d = Designer::new(Theme::Light, Contrast::Standard);
        let example = &super::super::surfaces::landscape_images()[0];
        let expected = image::seed_from_rgba(example.rgba()).unwrap();
        send(&mut d, Command::SecondaryOverride);
        send(&mut d, Command::Image(0));
        assert_eq!((d.primary, d.secondary), (expected, None));
    }
    #[test]
    fn last_tone_has_room_for_three_digits() {
        let mut ui = Ui::default();
        Designer::tonal_palette(&mut ui, Theme::Light);
        let last = ui.items.iter().find(|it| it.text == "100").unwrap();
        assert_eq!(
            ui.items
                .iter()
                .filter(|it| matches!(it.kind, Kind::Box(Fill::Outline, _)))
                .count(),
            6 * 5
        );
        assert!(last.rect[2] >= 36 && last.rect[0] + last.rect[2] <= 1094);
    }

    #[test]
    fn controls_fit_and_do_not_overlap() {
        let mut d = Designer::new(Theme::Light, Contrast::Standard);
        for command in [Command::SecondaryAutomatic, Command::SecondaryOverride] {
            send(&mut d, command);
            let mut ui = Ui::default();
            d.render(&mut ui);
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
