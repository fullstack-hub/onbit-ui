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
    Seeded {
        dark: bool,
        seed: u32,
        contrast: Contrast,
    },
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
    /// Neutral colors with a tint of their own. See [`Theme::neutral`].
    Tinted {
        dark: bool,
        primary: u32,
        secondary: Option<u32>,
        neutral: u32,
        contrast: Contrast,
    },
}

use material_colors::{
    color::Rgb,
    dynamic_color::{DynamicScheme, Variant},
    scheme::Scheme,
};
use std::{
    cell::{LazyCell, RefCell},
    ops::Deref,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TonalFamily {
    Primary,
    Secondary,
    Tertiary,
    Neutral,
    NeutralVariant,
    Error,
}

// A small per-render-thread cache keeps both appearances available without retaining UI trees.
thread_local! {
    static SCHEMES: RefCell<Vec<(Theme,Scheme)>> = const { RefCell::new(Vec::new()) };
}

impl Theme {
    pub const fn with_colors(self, primary: u32, secondary: u32) -> Self {
        Self::Custom {
            dark: self.is_dark(),
            primary: primary & 0xffffff,
            secondary: secondary & 0xffffff,
        }
    }
    pub const fn is_dark(self) -> bool {
        matches!(
            self,
            Self::Dark
                | Self::Custom { dark: true, .. }
                | Self::Configured { dark: true, .. }
                | Self::Seeded { dark: true, .. }
                | Self::Tinted { dark: true, .. }
        )
    }
    /// Source RGB, independent of the appearance and contrast level.
    pub const fn seed(self) -> u32 {
        match self {
            Self::Custom { primary, .. }
            | Self::Configured { primary, .. }
            | Self::Tinted { primary, .. } => primary & 0xffffff,
            Self::Seeded { seed, .. } => seed & 0xffffff,
            _ => 0x2066d6,
        }
    }
    pub const fn secondary_seed(self) -> Option<u32> {
        match self {
            Self::Custom { secondary, .. } | Self::Configured { secondary, .. } => {
                Some(secondary & 0xffffff)
            }
            Self::Tinted { secondary, .. } => secondary,
            _ => None,
        }
    }
    /// The RGB that tints the neutral colors, if the theme sets one.
    pub const fn neutral_seed(self) -> Option<u32> {
        match self {
            Self::Tinted { neutral, .. } => Some(neutral),
            _ => None,
        }
    }
    /// Takes the hue of the neutral colors (window, cards, bars, menus and
    /// outlines) from `neutral` instead of the accent. A vivid accent otherwise
    /// tints them. Accent colors do not change.
    pub const fn neutral(self, neutral: u32) -> Self {
        Self::Tinted {
            dark: self.is_dark(),
            primary: self.seed(),
            secondary: self.secondary_seed(),
            neutral: neutral & 0xffffff,
            contrast: self.contrast_level(),
        }
    }
    const fn contrast_level(self) -> Contrast {
        match self {
            Self::Configured { contrast, .. }
            | Self::Seeded { contrast, .. }
            | Self::Tinted { contrast, .. } => contrast,
            _ => Contrast::Standard,
        }
    }
    /// The track and knob colors of a switch that is off. It stays quieter than
    /// one that is on, except with raised contrast.
    #[doc(hidden)]
    pub fn switch_off(self) -> (u32, u32) {
        if self.contrast_level() != Contrast::Standard {
            return (self.fill(Fill::Outline), self.fill(Fill::Card));
        }
        let knob = if self.is_dark() {
            self.ink(Style::Body)
        } else {
            self.fill(Fill::Card)
        };
        (self.fill(Fill::Line), knob)
    }
    pub fn primary(self) -> u32 {
        self.fill(Fill::Blue)
    }
    pub fn secondary(self) -> u32 {
        self.fill(Fill::Secondary)
    }
    pub const fn from_seed(seed: u32, dark: bool) -> Self {
        Self::Seeded {
            dark,
            seed: seed & 0xffffff,
            contrast: Contrast::Standard,
        }
    }
    pub const fn contrast(self, contrast: Contrast) -> Self {
        if let Self::Tinted {
            dark,
            primary,
            secondary,
            neutral,
            ..
        } = self
        {
            return Self::Tinted {
                dark,
                primary,
                secondary,
                neutral,
                contrast,
            };
        }
        match self.secondary_seed() {
            Some(secondary) => Self::Configured {
                dark: self.is_dark(),
                primary: self.seed(),
                secondary,
                contrast,
            },
            None => Self::Seeded {
                dark: self.is_dark(),
                seed: self.seed(),
                contrast,
            },
        }
    }
    fn dynamic(self) -> DynamicScheme {
        let level = self.contrast_level();
        let generate = |seed| {
            DynamicScheme::by_variant(
                Rgb::from_u32(seed),
                &Variant::TonalSpot,
                self.is_dark(),
                Some(match level {
                    Contrast::Standard => 0.,
                    Contrast::Medium => 0.5,
                    Contrast::High => 1.,
                }),
            )
        };
        let mut dynamic = generate(self.seed());
        if let Some(seed) = self.secondary_seed() {
            dynamic.secondary_palette = generate(seed).primary_palette;
        }
        if let Some(seed) = self.neutral_seed() {
            let tint = generate(seed);
            dynamic.neutral_palette = tint.neutral_palette;
            dynamic.neutral_variant_palette = tint.neutral_variant_palette;
        }
        dynamic
    }
    /// HCT tones 0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 99 and 100.
    pub fn tones(self, family: TonalFamily) -> [u32; 13] {
        let d = self.dynamic();
        let palette = match family {
            TonalFamily::Primary => d.primary_palette,
            TonalFamily::Secondary => d.secondary_palette,
            TonalFamily::Tertiary => d.tertiary_palette,
            TonalFamily::Error => d.error_palette,
            TonalFamily::Neutral => d.neutral_palette,
            TonalFamily::NeutralVariant => d.neutral_variant_palette,
        };
        [0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 99, 100].map(|t| palette.tone(t).as_u32())
    }
    fn scheme(self) -> Scheme {
        SCHEMES.with_borrow_mut(|cache| {
            if let Some((_, s)) = cache.iter().rev().find(|(key, _)| *key == self) {
                return *s;
            }
            let s = Scheme::from(self.dynamic());
            if cache.len() >= 8 {
                cache.remove(0);
            }
            cache.push((self, s));
            s
        })
    }
    pub fn fill(self, role: Fill) -> u32 {
        // A resolved color needs neither a palette nor a contrasting label.
        match role {
            Fill::Rgb(rgb) => rgb & 0xffffff,
            Fill::Gradient(g) => g.stops().first().map_or(0, |stop| stop.rgb()),
            _ => self.pair(role).0,
        }
    }
    pub fn pair(self, role: Fill) -> (u32, u32) {
        self.pair_in(role, &self.scheme())
    }
    #[inline]
    fn pair_in(self, role: Fill, s: &Scheme) -> (u32, u32) {
        let (bg, fg) = match role {
            Fill::Rgb(rgb) => return (rgb & 0xffffff, contrasting_mono(rgb)),
            Fill::Gradient(gradient) => {
                let rgb = gradient.stops().first().map_or(0, |stop| stop.rgb());
                return (rgb, contrasting_mono(rgb));
            }
            Fill::Blue | Fill::Plot => (s.primary, s.on_primary),
            Fill::Secondary | Fill::Avatar => (s.secondary, s.on_secondary),
            Fill::Tertiary => (s.tertiary, s.on_tertiary),
            Fill::Red | Fill::Error => (s.error, s.on_error),
            Fill::Selected | Fill::PrimaryContainer => {
                (s.primary_container, s.on_primary_container)
            }
            Fill::Tint | Fill::SecondaryContainer => {
                (s.secondary_container, s.on_secondary_container)
            }
            Fill::TertiaryContainer => (s.tertiary_container, s.on_tertiary_container),
            Fill::Canvas => (s.surface, s.on_surface),
            Fill::Card => (
                if self.is_dark() {
                    s.surface_container_low
                } else {
                    s.surface_container_lowest
                },
                s.on_surface,
            ),
            Fill::Sidebar => (s.surface_container_high, s.on_surface),
            Fill::SurfaceContainer => (s.surface_container, s.on_surface),
            Fill::Outline => (s.outline, s.on_surface),
            Fill::Line => (s.outline_variant, s.on_surface),
            Fill::Dark | Fill::Black => (
                if self.is_dark() {
                    s.surface_container_lowest
                } else {
                    s.inverse_surface
                },
                if self.is_dark() {
                    s.on_surface
                } else {
                    s.inverse_on_surface
                },
            ),
            Fill::Amber | Fill::Green => {
                let bg = if role == Fill::Green {
                    if self.is_dark() { 0x78dbaf } else { 0x006c49 }
                } else if self.is_dark() {
                    0xffba46
                } else {
                    0x825500
                };
                return (bg, contrasting_mono(bg));
            }
        };
        (bg.as_u32(), fg.as_u32())
    }
    pub fn ink(self, style: Style) -> u32 {
        // Resolved labels are queried again when native controls are drawn.
        self.ink_in(style, &LazyCell::new(|| self.scheme()))
    }

    #[inline]
    fn ink_in(self, style: Style, s: &impl Deref<Target = Scheme>) -> u32 {
        match style {
            Style::Color(c) | Style::Ink(c) | Style::Tinted(c, _) => return c & 0xffffff,
            Style::Custom(font) => {
                return font
                    .explicit_color()
                    .unwrap_or_else(|| self.ink_in(font.tone(), s));
            }
            Style::OnPrimary => s.on_primary,
            Style::OnAvatar | Style::OnSecondary => s.on_secondary,
            Style::OnSelected | Style::OnPrimaryContainer => s.on_primary_container,
            Style::OnSecondaryContainer => s.on_secondary_container,
            Style::OnTertiaryContainer => s.on_tertiary_container,
            Style::OnTertiary => s.on_tertiary,
            Style::OnError => s.on_error,
            Style::Accent => s.primary,
            Style::Secondary => s.secondary,
            Style::Tertiary => s.tertiary,
            Style::Muted | Style::Small => s.on_surface_variant,
            Style::Red => s.error,
            Style::Green => return self.pair_in(Fill::Green, s).0,
            Style::White => return 0xffffff,
            Style::NightTitle | Style::NightHeading | Style::Code => {
                return self.pair_in(Fill::Black, s).1;
            }
            Style::NightMuted | Style::NightRed | Style::NightGreen | Style::NightAccent => {
                let dark = Self::from_seed(self.seed(), true);
                return dark.ink(match style {
                    Style::NightMuted => Style::Muted,
                    Style::NightRed => Style::Red,
                    Style::NightGreen => Style::Green,
                    _ => Style::Accent,
                });
            }
            Style::Title | Style::Heading | Style::Body | Style::Mono => s.on_surface,
        }
        .as_u32()
    }
    pub fn button_colors(self, button: Button) -> Option<(u32, u32)> {
        match button {
            Button::Primary => Some(self.pair(Fill::Blue)),
            Button::Danger => Some(self.pair(Fill::Error)),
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
        // Popup ordering can permute the saved indices. Restore them once
        // before collecting the semantic primitives, including newly
        // appended ones. Do not scan a growing list for every item.
        while let Some((index, original)) = self.original_kinds.pop() {
            if let Some(item) = self.items.get_mut(index) {
                item.kind = original;
            }
        }
        // Share the palette lookup across this pass. A window of controls
        // with explicit colors should never have to resolve a scheme.
        let scheme = LazyCell::new(|| theme.scheme());
        for (index, item) in self.items.iter_mut().enumerate() {
            if match &item.kind {
                Kind::Box(fill, _) => !explicit_fill(*fill),
                Kind::Text(style) | Kind::Icon(_, style) => !explicit_ink(*style),
                _ => false,
            } {
                self.original_kinds.push((index, item.kind.clone()));
            }
            resolve_in(&mut item.kind, theme, &scheme);
        }
    }
}

/// Replace a semantic color by that of the theme.
pub(crate) fn resolve(kind: &mut Kind, theme: Theme) {
    resolve_in(kind, theme, &LazyCell::new(|| theme.scheme()))
}

#[inline]
fn resolve_in(kind: &mut Kind, theme: Theme, scheme: &impl Deref<Target = Scheme>) {
    match kind {
        Kind::Image(image) => image.recolor(theme),
        Kind::Box(fill, _) if !explicit_fill(*fill) => {
            *fill = Fill::Rgb(theme.pair_in(*fill, scheme).0);
        }
        Kind::Text(style) | Kind::Icon(_, style) if !explicit_ink(*style) => {
            *style = style.colored(theme.ink_in(*style, scheme));
        }
        _ => {}
    }
}

fn explicit_fill(fill: Fill) -> bool {
    matches!(fill, Fill::Rgb(_) | Fill::Gradient(_))
}
fn explicit_ink(style: Style) -> bool {
    match style {
        Style::Ink(_) | Style::Color(_) | Style::Tinted(..) => true,
        Style::Custom(font) => font.explicit_color().is_some(),
        _ => false,
    }
}

#[cfg(test)]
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

#[cfg(test)]
fn readable_accent(color: u32, background: u32) -> u32 {
    readable_to(color, background, 4.5)
}

#[cfg(test)]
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
    assert_eq!(
        ui.items[0].kind,
        Kind::Box(Fill::Rgb(palette.fill(Fill::Canvas)), 0)
    );
    assert_eq!(
        ui.items[1].kind,
        Kind::Box(Fill::Rgb(palette.secondary()), 0)
    );
    assert_eq!(ui.items[2].kind, Kind::Box(Fill::Rgb(0x223344), 0));
    assert!(matches!(ui.items[3].kind, Kind::Icon(_, Style::Color(_))));
    assert_eq!(ui.items[4].kind, Kind::Text(Style::Ink(0x332211)));
    assert_eq!(
        ui.items[5].kind,
        Kind::Text(Style::Color(palette.secondary()))
    );
}

#[test]
fn a_neutral_seed_tints_the_neutral_colors_and_leaves_the_accents() {
    let blueish = |rgb: u32| (rgb & 255) > (rgb >> 16);
    for dark in [false, true] {
        for lime in [
            Theme::from_seed(0xc8f04a, dark),
            (if dark { Theme::Dark } else { Theme::Light }).with_colors(0xc8f04a, 0x117766),
        ] {
            let tinted = lime.neutral(0x5a6b85);
            assert_eq!(tinted.neutral_seed(), Some(0x5a6b85));
            for role in [
                Fill::Canvas,
                Fill::SurfaceContainer,
                Fill::Outline,
                Fill::Line,
            ] {
                assert!(!blueish(lime.fill(role)), "{role:?}");
                assert!(blueish(tinted.fill(role)), "{role:?}");
            }
            for role in [Fill::Blue, Fill::Secondary, Fill::Selected] {
                assert_eq!(tinted.pair(role), lime.pair(role), "{role:?}");
            }
            let high = tinted.contrast(Contrast::High);
            assert_eq!(high, lime.contrast(Contrast::High).neutral(0x5a6b85));
            assert_eq!(high.is_dark(), dark);
            assert_ne!(high.fill(Fill::Outline), tinted.fill(Fill::Outline));
        }
    }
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
fn shared_scheme_follows_the_current_theme_and_each_text_role() {
    let mut ui = Ui::default();
    let rect = [0, 0, 20, 20];
    ui.panel(rect, Fill::Card, 3);
    ui.panel(rect, Fill::Black, 0);
    ui.icon(rect, crate::Icon::Info, Style::Secondary);
    for style in [
        Style::NightAccent,
        Style::Green,
        Style::Code,
        Style::Custom(crate::Font::new(15.)),
        Style::Ink(0x123456),
    ] {
        ui.text(rect, "Title", style);
    }
    let original = ui.items.clone();
    for theme in [
        Theme::Light,
        Theme::Dark
            .with_colors(0x2c689a, 0x82958f)
            .neutral(0x515658)
            .contrast(Contrast::Medium),
        Theme::Light.with_colors(0x725683, 0x6a7196),
    ] {
        ui.apply_theme(theme);
        for (source, item) in original.iter().zip(&ui.items) {
            let mut expected = source.kind.clone();
            resolve(&mut expected, theme);
            assert_eq!(item.kind, expected);
        }
        assert_eq!(ui.original_kinds.len(), original.len() - 1);
    }
}

#[test]
fn explicit_colors_and_white_need_no_scheme() {
    let mut ui = Ui::default();
    let rect = [0, 0, 20, 20];
    ui.panel(rect, Fill::Rgb(0x152633), 0);
    ui.text(rect, "Fixed", Style::Color(0xf1f2f3));
    ui.text(
        rect,
        "Font",
        Style::Custom(crate::Font::new(14.).color(0x123456)),
    );
    ui.icon(rect, crate::Icon::Info, Style::White);
    // Any lookup would require an exclusive borrow of the palette cache.
    SCHEMES.with_borrow(|_| ui.apply_theme(Theme::Dark));
    assert_eq!(ui.original_kinds.len(), 1);
}

#[test]
fn semantic_colors_follow_reordered_and_appended_items() {
    let mut ui = Ui::default();
    let rect = [0, 0, 20, 20];
    ui.panel(rect, Fill::Selected, 0);
    ui.text(rect, "Accent", Style::Accent);
    ui.apply_theme(Theme::Light);
    ui.items.swap(0, 1);
    for (i, _) in &mut ui.original_kinds {
        *i = 1 - *i;
    }
    ui.panel(rect, Fill::Card, 1);
    ui.text(rect, "Fixed", Style::Color(0x445566));
    for theme in [Theme::Dark, Theme::Light, Theme::Dark] {
        ui.apply_theme(theme);
        assert_eq!(ui.original_kinds.len(), 3);
        assert_eq!(
            ui.items[0].kind,
            Kind::Text(Style::Accent.colored(theme.ink(Style::Accent)))
        );
        assert_eq!(
            ui.items[1].kind,
            Kind::Box(Fill::Rgb(theme.fill(Fill::Selected)), 0)
        );
        assert_eq!(
            ui.items[2].kind,
            Kind::Box(Fill::Rgb(theme.fill(Fill::Card)), 1)
        );
        assert_eq!(ui.items[3].kind, Kind::Text(Style::Color(0x445566)));
    }
    assert_eq!(Theme::Dark.fill(Fill::Rgb(0xab112233)), 0x112233);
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
    ui.apply_theme(Theme::Light);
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
    assert_eq!(
        ui.items[0].kind,
        Kind::Box(Fill::Rgb(Theme::Dark.fill(Fill::Canvas)), 0)
    );
    assert_eq!(ui.items[2].kind, original[2]);
    assert_eq!(ui.items[4].kind, original[4]);
}

#[test]
fn extreme_accents_keep_text_and_selection_readable() {
    for base in [Theme::Light, Theme::Dark] {
        for color in [0, 0xffffff, 0x888888, 0xff0000, 0x00ff00, 0x0000ff] {
            let theme = base.with_colors(color, color);
            assert_eq!(theme.seed(), color);
            assert_eq!(theme.secondary_seed(), Some(color));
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
                assert_eq!(theme.seed(), seed);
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

#[test]
fn tonal_spot_shares_ramps_and_selects_mode_specific_roles() {
    for seed in [0x6750a4, 0x2066d6, 0x00ab82, 0xff9900] {
        let light = Theme::from_seed(seed, false);
        let dark = Theme::from_seed(seed, true);
        for (family, fill, container) in [
            (TonalFamily::Primary, Fill::Blue, Fill::PrimaryContainer),
            (
                TonalFamily::Secondary,
                Fill::Secondary,
                Fill::SecondaryContainer,
            ),
            (
                TonalFamily::Tertiary,
                Fill::Tertiary,
                Fill::TertiaryContainer,
            ),
            (TonalFamily::Error, Fill::Error, Fill::Red),
        ] {
            let ramp = light.tones(family);
            assert_eq!(ramp, dark.tones(family));
            assert!(ramp.windows(2).all(|p| luminance(p[0]) < luminance(p[1])));
            assert_eq!(light.pair(fill), (ramp[4], ramp[12]));
            assert_eq!(dark.pair(fill), (ramp[8], ramp[2]));
            if family != TonalFamily::Error {
                assert_eq!(light.fill(container), ramp[9]);
                assert_eq!(dark.fill(container), ramp[3]);
            }
        }
        let manual = light.with_colors(seed, 0xff00aa);
        assert_eq!(manual.primary(), light.primary());
        assert_ne!(manual.secondary(), light.secondary());
        assert_eq!(manual.secondary(), manual.tones(TonalFamily::Secondary)[4]);
    }
}

#[test]
fn gradients_keep_their_colors_across_themes() {
    let gradient = crate::Gradient::new(90)
        .stop(0., 0x112233)
        .stop(1., 0x445566);
    let mut ui = Ui::default();
    ui.panel([0, 0, 20, 20], Fill::Gradient(gradient), 4);
    ui.apply_theme(Theme::Dark);
    assert_eq!(ui.items[0].kind, Kind::Box(Fill::Gradient(gradient), 4));
    assert_eq!(Fill::Gradient(gradient).rgb(), 0x112233);
}

#[test]
fn a_switch_that_is_off_is_quieter_than_one_that_is_on() {
    for dark in [false, true] {
        let theme = Theme::from_seed(0xc8f04b, dark).neutral(0x94a3b8);
        let (track, knob) = theme.switch_off();
        let card = luminance(theme.fill(Fill::Card));
        let apart = |rgb: u32| {
            let l = luminance(rgb);
            (l.max(card) + 0.05) / (l.min(card) + 0.05)
        };
        assert!(apart(track) < apart(theme.fill(Fill::Blue)), "{track:06x}");
        assert!(luminance(knob) > luminance(track), "{knob:06x}");
        let raised = theme.contrast(Contrast::High);
        assert_eq!(raised.switch_off().0, raised.fill(Fill::Outline));
    }
}
