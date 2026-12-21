use crate::{Button, Fill, Kind, Style, Ui};

/// Requested contrast strength for generated palettes.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Contrast {
    #[default]
    Standard,
    Medium,
    High,
}

/// Window appearance and optional RGB accents in `0xRRGGBB` format.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
    Custom {
        dark: bool,
        primary: u32,
        secondary: u32,
    },
    Configured {
        dark: bool,
        primary: u32,
        secondary: u32,
        contrast: Contrast,
    },
}

impl Theme {
    /// Keep the window appearance and set the two accent colors.
    pub const fn with_colors(self, primary: u32, secondary: u32) -> Self {
        Self::Custom {
            dark: self.is_dark(),
            primary: primary & 0xff_ffff,
            secondary: secondary & 0xff_ffff,
        }
    }

    pub const fn is_dark(self) -> bool {
        matches!(
            self,
            Self::Dark | Self::Custom { dark: true, .. } | Self::Configured { dark: true, .. }
        )
    }

    /// The unmodified primary accent.
    pub fn primary(self) -> u32 {
        match self {
            Self::Custom { primary, .. } | Self::Configured { primary, .. } => primary & 0xff_ffff,
            _ => Fill::Blue.rgb(),
        }
    }

    /// The unmodified secondary accent.
    pub fn secondary(self) -> u32 {
        match self {
            Self::Custom { secondary, .. } | Self::Configured { secondary, .. } => {
                secondary & 0xff_ffff
            }
            _ => Fill::Secondary.rgb(),
        }
    }

    /// Create a palette from an RGB seed, retaining the seed as primary.
    pub fn from_seed(seed: u32, dark: bool) -> Self {
        let seed = seed & 0xff_ffff;
        let secondary = mix(seed, ((seed << 8) & 0xff_ffff) | (seed >> 16), 35);
        Self::Configured {
            dark,
            primary: seed,
            secondary,
            contrast: Contrast::Standard,
        }
    }

    /// Select contrast for all semantic roles without changing the source accents.
    pub fn contrast(self, contrast: Contrast) -> Self {
        Self::Configured {
            dark: self.is_dark(),
            primary: self.primary(),
            secondary: self.secondary(),
            contrast,
        }
    }

    fn level(self) -> Contrast {
        match self {
            Self::Configured { contrast, .. } => contrast,
            _ => Contrast::Standard,
        }
    }

    /// Resolve a semantic background, preserving explicit RGB values.
    pub fn fill(self, fill: Fill) -> u32 {
        if let Fill::Rgb(rgb) = fill {
            return rgb & 0xff_ffff;
        }
        let dark = self.is_dark();
        let card = match (dark, self.level()) {
            (true, Contrast::Standard) => 0x262626,
            (true, Contrast::Medium) => 0x202020,
            (true, Contrast::High) => 0x101010,
            (false, _) => 0xffffff,
        };
        let (canvas, sidebar, line) = match (dark, self.level()) {
            (true, Contrast::Standard) => (0x171717, 0x202020, 0x454545),
            (true, Contrast::Medium) => (0x111111, 0x191919, 0x777777),
            (true, Contrast::High) => (0x000000, 0x080808, 0xb0b0b0),
            (false, Contrast::Standard) => {
                (Fill::Canvas.rgb(), Fill::Sidebar.rgb(), Fill::Line.rgb())
            }
            (false, Contrast::Medium) => (0xf3f3f3, 0xe7e7e7, 0x767676),
            (false, Contrast::High) => (0xffffff, 0xf2f2f2, 0x404040),
        };
        let custom = matches!(self, Self::Custom { .. } | Self::Configured { .. });
        match fill {
            // Initials sit on their own surface, frequently inside a sidebar.
            Fill::Avatar => readable_to(self.secondary(), sidebar, 3.0),
            Fill::Canvas => canvas,
            Fill::Card => card,
            Fill::Sidebar => sidebar,
            Fill::Line => line,
            Fill::Selected if custom => mix(card, self.primary(), 26),
            Fill::Tint if custom => mix(card, self.secondary(), 12),
            Fill::Selected if dark => 0x344356,
            Fill::Tint if dark => 0x293039,
            Fill::Blue if custom => self.primary(),
            Fill::Secondary if custom => self.secondary(),
            Fill::Plot if custom => readable_accent(self.primary(), card),
            Fill::Plot if dark => 0x89c1ff,
            Fill::Secondary if dark => 0xc8a9ff,
            _ => fill.rgb(),
        }
    }

    /// Resolve both halves of a surface role. Use the paired ink on that surface.
    pub fn pair(self, role: Fill) -> (u32, u32) {
        let bg = self.fill(role);
        let preferred = match role {
            Fill::Selected => self.primary(),
            Fill::Tint => self.secondary(),
            Fill::Avatar | Fill::Blue | Fill::Secondary | Fill::Rgb(_) => contrasting_mono(bg),
            _ => self.ink(Style::Body),
        };
        (bg, readable_to(preferred, bg, self.target()))
    }

    fn target(self) -> f64 {
        match self.level() {
            Contrast::Standard => 4.5,
            Contrast::Medium => 7.0,
            Contrast::High => 10.0,
        }
    }

    /// Resolve a semantic foreground against the generated surface.
    pub fn ink(self, style: Style) -> u32 {
        if let Style::Ink(rgb) | Style::Color(rgb) | Style::Tinted(rgb, _) = style {
            return rgb & 0xff_ffff;
        }
        let surface = self.fill(Fill::Card);
        let target = self.target();
        let color = match style {
            Style::OnAvatar => return self.pair(Fill::Avatar).1,
            Style::OnSelected => return self.pair(Fill::Selected).1,
            Style::OnPrimary => return contrasting_mono(self.primary()),
            Style::Accent => self.primary(),
            Style::Secondary => self.secondary(),
            Style::Title | Style::Heading | Style::Body | Style::Mono if self.is_dark() => 0xf1f1f1,
            Style::Muted | Style::Small if self.is_dark() => 0xbfc3cd,
            _ => style.rgb(),
        };
        if matches!(
            style,
            Style::White
                | Style::Code
                | Style::NightTitle
                | Style::NightHeading
                | Style::NightMuted
                | Style::NightAccent
                | Style::NightRed
                | Style::NightGreen
        ) {
            return color;
        }
        readable_to(color, surface, target)
    }

    /// Background and readable foreground for custom accent buttons.
    pub fn button_colors(self, button: Button) -> Option<(u32, u32)> {
        let primary = match self {
            Self::Custom { primary, .. } | Self::Configured { primary, .. } => primary,
            _ => return None,
        };
        let primary = primary & 0xff_ffff;
        match button {
            Button::Primary => Some((primary, contrasting_mono(primary))),
            Button::Selected | Button::ActiveRow => Some(self.pair(Fill::Selected)),
            _ => None,
        }
    }
}

impl Ui {
    /// Resolve semantic colors once on a newly composed window, after adding its items.
    /// Explicit RGB fills and text colors keep their values across theme changes.
    pub fn apply_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.dark = theme.is_dark();
        // Keep only semantic primitives. Tinted rasters retain their semantic tint and
        // are recolored in place, so large pixel buffers are never snapshotted.
        for (index, item) in self.items.iter_mut().enumerate() {
            if let Some((_, original)) = self.original_kinds.iter().find(|(i, _)| *i == index) {
                item.kind = original.clone();
            } else if match &item.kind {
                Kind::Box(fill, _) => !matches!(fill, Fill::Rgb(_)),
                Kind::Text(style) | Kind::Icon(_, style) => {
                    !matches!(style, Style::Ink(_) | Style::Color(_) | Style::Tinted(..))
                }
                _ => false,
            } {
                self.original_kinds.push((index, item.kind.clone()));
            }
        }
        for item in &mut self.items {
            match &mut item.kind {
                Kind::Image(image) if image.tint.is_some() => {
                    image.recolor(theme.fill(image.tint.unwrap()));
                }
                Kind::Box(fill, _) if !matches!(fill, Fill::Rgb(_)) && theme != Theme::Light => {
                    *fill = Fill::Rgb(theme.fill(*fill));
                }
                Kind::Text(style) | Kind::Icon(_, style)
                    if !matches!(style, Style::Ink(_) | Style::Color(_) | Style::Tinted(..))
                        && theme != Theme::Light =>
                {
                    *style = style.colored(theme.ink(*style));
                }
                _ => {}
            }
        }
    }
}

fn mix(background: u32, foreground: u32, percent: u32) -> u32 {
    let channel = |shift: u32| {
        let bg = (background >> shift) & 255;
        let fg = (foreground >> shift) & 255;
        ((bg * (100 - percent) + fg * percent + 50) / 100) << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn luminance(color: u32) -> f64 {
    let component = |shift: u32| {
        let c = f64::from((color >> shift) & 255) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    component(16) * 0.2126 + component(8) * 0.7152 + component(0) * 0.0722
}

fn contrasting_mono(background: u32) -> u32 {
    let l = luminance(background) + 0.05;
    if l / 0.05 >= 1.05 / l { 0 } else { 0xffffff }
}

fn readable_accent(color: u32, background: u32) -> u32 {
    readable_to(color, background, 4.5)
}

fn readable_to(color: u32, background: u32, target: f64) -> u32 {
    let bg = luminance(background) + 0.05;
    let toward = contrasting_mono(background);
    // Preserve the requested hue where possible, adjusting only as much as needed for legibility.
    for percent in 0..=10 {
        let foreground = mix(color, toward, percent * 10);
        let fg = luminance(foreground) + 0.05;
        if fg.max(bg) / fg.min(bg) >= target {
            return foreground;
        }
    }
    toward
}

#[test]
fn custom_theme_resolves_semantic_colors_and_keeps_explicit_colors() {
    let mut ui = Ui::default();
    let rect = [0, 0, 20, 20];
    ui.panel(rect, Fill::Canvas, 0);
    ui.panel(rect, Fill::Secondary, 0);
    ui.panel(rect, Fill::Rgb(0x223344), 0);
    ui.icon(rect, crate::Icon::Info, Style::Accent);
    ui.text(rect, "code", Style::Ink(0x332211));
    ui.text(rect, "text", Style::Secondary);
    let palette = Theme::Dark.with_colors(0x384d99, 0xaaa550);
    ui.apply_theme(palette);

    assert!(ui.dark);
    assert_eq!(ui.theme, palette);
    assert_eq!(ui.items[0].kind, Kind::Box(Fill::Rgb(0x171717), 0));
    assert_eq!(ui.items[1].kind, Kind::Box(Fill::Rgb(0xaaa550), 0));
    assert_eq!(ui.items[2].kind, Kind::Box(Fill::Rgb(0x223344), 0));
    assert!(matches!(ui.items[3].kind, Kind::Icon(_, Style::Color(_))));
    assert_eq!(ui.items[4].kind, Kind::Text(Style::Ink(0x332211)));
    assert_eq!(ui.items[5].kind, Kind::Text(Style::Color(0xaaa550)));
}

#[test]
fn custom_button_labels_have_readable_contrast_in_both_appearances() {
    for theme in [Theme::Light, Theme::Dark] {
        for color in [0, 0xffffff, 0x888888, 0xaa5599, 0x00ff00] {
            let custom = theme.with_colors(color, 0x550088);
            for button in [Button::Primary, Button::Selected, Button::ActiveRow] {
                let (background, foreground) = custom.button_colors(button).unwrap();
                let bg = luminance(background) + 0.05;
                let fg = luminance(foreground) + 0.05;
                assert!(bg.max(fg) / bg.min(fg) >= 4.5);
            }
        }
    }
}

#[test]
fn repeated_theme_application_restores_semantic_colors() {
    let mut ui = Ui::default();
    let rect = [0, 0, 20, 20];
    ui.panel(rect, Fill::Canvas, 0);
    ui.panel(rect, Fill::Selected, 0);
    ui.panel(rect, Fill::Rgb(0x123456), 0);
    ui.text(rect, "accent", Style::Accent);
    ui.text(rect, "explicit", Style::Color(0x123456));
    let original: Vec<_> = ui.items.iter().map(|item| item.kind.clone()).collect();
    ui.apply_theme(Theme::Dark);
    ui.apply_theme(Theme::Dark.with_colors(0, 0xffffff));
    ui.apply_theme(Theme::Light);
    assert_eq!(
        ui.items
            .iter()
            .map(|item| item.kind.clone())
            .collect::<Vec<_>>(),
        original
    );
    ui.apply_theme(Theme::Dark);
    assert_eq!(ui.items[0].kind, Kind::Box(Fill::Rgb(0x171717), 0));
    assert_eq!(ui.items[2].kind, original[2]);
    assert_eq!(ui.items[4].kind, original[4]);
}

#[test]
fn extreme_accents_keep_text_and_selection_readable() {
    for base in [Theme::Light, Theme::Dark] {
        for color in [0, 0xffffff, 0x888888, 0xff0000, 0x00ff00, 0x0000ff] {
            let theme = base.with_colors(color, color);
            assert_eq!(theme.primary(), color);
            assert_eq!(theme.secondary(), color);
            let surface = if base.is_dark() {
                0x262626
            } else {
                Fill::Card.rgb()
            };
            for foreground in [
                readable_accent(theme.primary(), surface),
                readable_accent(theme.secondary(), surface),
            ] {
                let a = luminance(surface) + 0.05;
                let b = luminance(foreground) + 0.05;
                assert!(a.max(b) / a.min(b) >= 4.5);
            }
            for button in [Button::Primary, Button::Selected, Button::ActiveRow] {
                let (background, foreground) = theme.button_colors(button).unwrap();
                let a = luminance(background) + 0.05;
                let b = luminance(foreground) + 0.05;
                assert!(a.max(b) / a.min(b) >= 4.5);
            }
            let a = luminance(color) + 0.05;
            let b = luminance(contrasting_mono(color)) + 0.05;
            assert!(a.max(b) / a.min(b) >= 4.5);
        }
    }
}

#[test]
fn generated_palettes_have_distinct_contrast_and_readable_text() {
    for dark in [false, true] {
        for seed in [0, 0xffffff, 0x888888, 0xff0000, 0x00ff00, 0x0000ff] {
            let base = Theme::from_seed(seed, dark);
            let levels = [Contrast::Standard, Contrast::Medium, Contrast::High];
            let borders: Vec<_> = levels
                .iter()
                .map(|&c| base.contrast(c).fill(Fill::Line))
                .collect();
            assert_ne!(borders[0], borders[1]);
            assert_ne!(borders[1], borders[2]);
            for level in levels {
                let theme = base.contrast(level);
                assert_eq!(theme.primary(), seed);
                let surface = theme.fill(Fill::Card);
                for role in [
                    Style::Body,
                    Style::Accent,
                    Style::Secondary,
                    Style::Red,
                    Style::Green,
                ] {
                    let a = luminance(surface) + 0.05;
                    let b = luminance(theme.ink(role)) + 0.05;
                    assert!(
                        a.max(b) / a.min(b) >= 4.5,
                        "{dark:?} {seed:x} {level:?} {role:?}"
                    );
                }
                for button in [Button::Primary, Button::Selected, Button::ActiveRow] {
                    let (bg, fg) = theme.button_colors(button).unwrap();
                    let a = luminance(bg) + 0.05;
                    let b = luminance(fg) + 0.05;
                    assert!(a.max(b) / a.min(b) >= 4.5);
                }
                assert_eq!(theme.fill(Fill::Rgb(0x123456)), 0x123456);
                assert_eq!(theme.ink(Style::Color(0x123456)), 0x123456);
            }
        }
    }
}

#[test]
fn palette_preserves_typographic_roles() {
    for role in [
        Style::Title,
        Style::Heading,
        Style::Body,
        Style::Muted,
        Style::Small,
        Style::Code,
        Style::Mono,
    ] {
        let mut ui = Ui::default();
        ui.text([0, 0, 100, 40], "Sample", role);
        for theme in [Theme::Dark, Theme::from_seed(0x645af3, false), Theme::Light] {
            ui.apply_theme(theme);
            let Kind::Text(actual) = ui.items[0].kind else {
                panic!()
            };
            assert_eq!(actual.font(), role.font());
        }
    }
}

#[test]
fn surface_pairs_remain_readable() {
    for dark in [false, true] {
        for seed in [0, 0xffffff, 0x009988, 0x6750a4, 0xff8800, 0x777777] {
            for contrast in [Contrast::Standard, Contrast::Medium, Contrast::High] {
                let theme = Theme::from_seed(seed, dark).contrast(contrast);
                for role in [
                    Fill::Card,
                    Fill::Canvas,
                    Fill::Blue,
                    Fill::Secondary,
                    Fill::Tint,
                    Fill::Selected,
                ] {
                    let (bg, fg) = theme.pair(role);
                    let (a, b) = (luminance(bg) + 0.05, luminance(fg) + 0.05);
                    assert!(a.max(b) / a.min(b) >= 4.5);
                }
            }
        }
    }
}

#[test]
fn avatar_edge_and_initials_have_independent_contrast() {
    let ratio = |a, b| {
        let a = luminance(a) + 0.05;
        let b = luminance(b) + 0.05;
        a.max(b) / a.min(b)
    };
    for base in [Theme::Light, Theme::Dark] {
        for secondary in [0xffffff, 0x000000, 0x777777, 0x7552a8, 0xeaecf0, 0x202020] {
            for level in [Contrast::Standard, Contrast::Medium, Contrast::High] {
                let theme = base.with_colors(0x2066d6, secondary).contrast(level);
                let mut ui = Ui::default();
                ui.avatar([0, 0, 58, 58], "AR");
                ui.apply_theme(theme);
                let Kind::Box(fill, 29) = ui.items[0].kind else {
                    panic!()
                };
                let Kind::Text(ink) = ui.items[1].kind else {
                    panic!()
                };
                assert!(ui.items[1].centered);
                assert_eq!(ui.items[1].rect, ui.items[0].rect);
                assert!(ratio(fill.rgb(), theme.fill(Fill::Sidebar)) >= 3.);
                assert!(ratio(ink.rgb(), fill.rgb()) >= 4.5);
            }
        }
    }
}
