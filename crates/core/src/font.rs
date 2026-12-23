//! Text size, weight and family, and the family names inside font files.
use crate::Style;
use std::sync::Mutex;

/// A CSS style weight from 100 to 900, in steps of 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Weight(u16);
impl Weight {
    pub const LIGHT: Self = Self(300);
    pub const REGULAR: Self = Self(400);
    pub const MEDIUM: Self = Self(500);
    pub const SEMIBOLD: Self = Self(600);
    pub const BOLD: Self = Self(700);
    /// Rounded to the nearest step, which every backend can express.
    pub fn new(value: u16) -> Self {
        Self((value.clamp(100, 900) + 50) / 100 * 100)
    }
    pub const fn value(self) -> u16 {
        self.0
    }
}
impl Default for Weight {
    fn default() -> Self {
        Self::REGULAR
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Family {
    /// The interface font of the operating system.
    #[default]
    System,
    /// The fixed width font of the operating system.
    Monospace,
    /// An installed font, or one registered by the application.
    Named(&'static str),
}

// The semantic text colors a custom font can follow across themes.
const TONES: [Style; 24] = [
    Style::Body,
    Style::Muted,
    Style::Accent,
    Style::Secondary,
    Style::Tertiary,
    Style::Red,
    Style::Green,
    Style::White,
    Style::OnPrimary,
    Style::OnAvatar,
    Style::OnSecondary,
    Style::OnSelected,
    Style::OnPrimaryContainer,
    Style::OnSecondaryContainer,
    Style::OnTertiaryContainer,
    Style::OnTertiary,
    Style::OnError,
    Style::Code,
    Style::NightTitle,
    Style::NightHeading,
    Style::NightMuted,
    Style::NightRed,
    Style::NightGreen,
    Style::NightAccent,
];

/// A text face for [`Style::Custom`] and [`Style::with_font`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Font {
    // Hundredths of a logical unit, so that styles stay comparable.
    size: u16,
    weight: Weight,
    family: Family,
    color: Option<u32>,
    tone: u8,
}
impl Font {
    /// The system font at a size in logical units, from 1 to 500.
    pub fn new(size: f64) -> Self {
        let size = if size.is_finite() { size } else { 14. };
        Self {
            size: (size.clamp(1., 500.) * 100.).round() as u16,
            weight: Weight::REGULAR,
            family: Family::System,
            color: None,
            tone: 0,
        }
    }
    pub fn weight(mut self, weight: Weight) -> Self {
        self.weight = weight;
        self
    }
    pub fn monospace(mut self) -> Self {
        self.family = Family::Monospace;
        self
    }
    /// Use a family by name. An empty name selects the system font. Each
    /// distinct name is retained for the life of the process.
    pub fn family(mut self, name: &str) -> Self {
        // Quotes and control characters are never part of a family name, and
        // the GTK backend places the name in a quoted CSS string.
        let name: String = name
            .chars()
            .filter(|c| !c.is_control() && !matches!(c, '"' | '\\'))
            .collect();
        self.family = match name.trim() {
            "" => Family::System,
            name => Family::Named(intern(name)),
        };
        self
    }
    /// A fixed `0xRRGGBB` text color, which themes do not change.
    pub fn color(mut self, rgb: u32) -> Self {
        self.color = Some(rgb & 0xffffff);
        self
    }
    pub fn size(self) -> f64 {
        f64::from(self.size) / 100.
    }
    pub fn face_weight(self) -> Weight {
        self.weight
    }
    pub fn face_family(self) -> Family {
        self.family
    }
    pub fn explicit_color(self) -> Option<u32> {
        self.color
    }
    pub(crate) fn tone(self) -> Style {
        TONES[usize::from(self.tone) % TONES.len()]
    }
    pub(crate) fn follow(mut self, style: Style) -> Self {
        match style {
            Style::Color(rgb) | Style::Ink(rgb) | Style::Tinted(rgb, _) => self.color(rgb),
            Style::Custom(other) => {
                self.color = other.color;
                self.tone = other.tone;
                self
            }
            style => {
                let tone = match style {
                    Style::Title | Style::Heading | Style::Mono => Style::Body,
                    Style::Small => Style::Muted,
                    style => style,
                };
                self.color = None;
                self.tone = TONES.iter().position(|&t| t == tone).unwrap_or(0) as u8;
                self
            }
        }
    }
}

fn intern(name: &str) -> &'static str {
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = names.iter().find(|n| **n == name) {
        return found;
    }
    let name: &'static str = Box::leak(name.into());
    names.push(name);
    name
}

/// The family names in a TrueType, OpenType or collection file. `typographic`
/// prefers the family that groups every weight (name 16) over the legacy
/// family (name 1), which is the one Win32 GDI selects by.
pub fn family_names(data: &[u8], typographic: bool) -> Vec<String> {
    let u16_at = |i: usize| {
        data.get(i..i.checked_add(2)?)
            .map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
    };
    let u32_at = |i: usize| {
        data.get(i..i.checked_add(4)?)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let faces: Vec<usize> = if data.starts_with(b"ttcf") {
        (0..u32_at(8).unwrap_or(0).min(256))
            .filter_map(|i| u32_at(12 + 4 * i))
            .collect()
    } else {
        vec![0]
    };
    let mut names = Vec::new();
    for face in faces {
        let Some(table) = (0..u16_at(face.saturating_add(4)).unwrap_or(0))
            .map(|i| face.saturating_add(12 + 16 * i))
            .find(|&r| data.get(r..r.saturating_add(4)) == Some(&b"name"[..]))
            .and_then(|r| u32_at(r + 8))
        else {
            continue;
        };
        let strings = table.saturating_add(u16_at(table.saturating_add(4)).unwrap_or(0));
        let mut best: Option<((bool, bool), String)> = None;
        for i in 0..u16_at(table.saturating_add(2)).unwrap_or(0) {
            let record = table.saturating_add(6 + 12 * i);
            let field = |n: usize| u16_at(record.saturating_add(2 * n));
            let (Some(platform), Some(language), Some(id), Some(length), Some(offset)) =
                (field(0), field(2), field(3), field(4), field(5))
            else {
                break;
            };
            if id != 1 && !(typographic && id == 16) {
                continue;
            }
            let start = strings.saturating_add(offset);
            let Some(bytes) = data.get(start..start.saturating_add(length)) else {
                continue;
            };
            let name = match platform {
                0 | 3 => String::from_utf16_lossy(
                    &bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&b| u16::from_be_bytes(b))
                        .collect::<Vec<_>>(),
                ),
                1 if bytes.is_ascii() => String::from_utf8_lossy(bytes).into_owned(),
                _ => continue,
            };
            // Name 16 over name 1, then US English over other languages.
            let rank = (id == 16, platform == 3 && language == 0x409);
            if !name.is_empty() && best.as_ref().is_none_or(|(held, _)| rank > *held) {
                best = Some((rank, name));
            }
        }
        if let Some((_, name)) = best
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Theme, Ui};

    #[test]
    fn custom_fonts_keep_size_weight_and_family() {
        let font = Font::new(12.5).weight(Weight::new(549)).family("A \"B\"\n");
        assert_eq!(font.size(), 12.5);
        assert_eq!(font.face_weight(), Weight::MEDIUM);
        assert_eq!(font.face_family(), Family::Named("A B"));
        assert_eq!(font, font.family("A B"));
        assert_ne!(font, Font::new(12.5));
        assert_eq!(font.family(" ").face_family(), Family::System);
        assert_eq!(Style::Custom(font).font(), (13, false, false));
        let mono = Font::new(f64::NAN).weight(Weight::BOLD).monospace();
        assert_eq!(Style::Custom(mono).font(), (14, true, true));
        assert_eq!(Style::Title.custom_font(), None);
    }

    #[test]
    fn custom_fonts_follow_the_theme_unless_colored() {
        let font = Font::new(20.);
        let muted = Style::Muted.with_font(font);
        assert_eq!(Theme::Dark.ink(muted), Theme::Dark.ink(Style::Muted));
        assert_eq!(
            Theme::Dark.ink(Style::Custom(font)),
            Theme::Dark.ink(Style::Body)
        );
        let fixed = muted.colored(0x123456);
        assert_eq!(Theme::Dark.ink(fixed), 0x123456);
        assert_eq!(
            Theme::Dark.ink(Style::Color(0x654321).with_font(font)),
            0x654321
        );
        let mut ui = Ui::default();
        ui.text([0, 0, 90, 30], "follows", muted);
        ui.text([0, 30, 90, 30], "fixed", fixed);
        for theme in [Theme::Light, Theme::Dark, Theme::Light] {
            ui.apply_theme(theme);
            for (item, rgb) in ui.items.iter().zip([theme.ink(Style::Muted), 0x123456]) {
                let Kind::Text(style) = item.kind else {
                    panic!()
                };
                assert_eq!(style.rgb(), rgb);
                assert_eq!(style.custom_font().unwrap().size(), 20.);
            }
        }
    }

    // One face with a name table holding the given (platform, language, id, name).
    fn face(records: &[(u16, u16, u16, &str)]) -> Vec<u8> {
        let mut strings = Vec::new();
        let mut table = Vec::new();
        let header = 6 + 12 * records.len();
        for n in [0, records.len(), header] {
            table.extend((n as u16).to_be_bytes());
        }
        for &(platform, language, id, name) in records {
            let bytes: Vec<u8> = if platform == 1 {
                name.bytes().collect()
            } else {
                name.encode_utf16().flat_map(u16::to_be_bytes).collect()
            };
            for n in [
                platform,
                1,
                language,
                id,
                bytes.len() as u16,
                strings.len() as u16,
            ] {
                table.extend(n.to_be_bytes());
            }
            strings.extend(bytes);
        }
        table.extend(strings);
        let mut data = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        data.extend(b"name\0\0\0\0");
        data.extend(28_u32.to_be_bytes());
        data.extend((table.len() as u32).to_be_bytes());
        data.extend(table);
        data
    }

    #[test]
    fn reads_legacy_and_typographic_family_names() {
        let data = face(&[
            (1, 0, 1, "Mac Medium"),
            (3, 0x412, 1, "한글 Medium"),
            (3, 0x409, 1, "Sample Medium"),
            (3, 0x409, 16, "Sample"),
        ]);
        assert_eq!(family_names(&data, false), ["Sample Medium"]);
        assert_eq!(family_names(&data, true), ["Sample"]);
        assert!(family_names(b"not a font", true).is_empty());
        for cut in 0..data.len() {
            family_names(&data[..cut], true);
        }
    }
}
