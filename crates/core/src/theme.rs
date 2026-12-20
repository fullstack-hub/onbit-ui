use crate::{Button, Fill, Kind, Style, Ui};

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
        matches!(self, Self::Dark | Self::Custom { dark: true, .. })
    }

    /// Background and readable foreground for custom accent buttons.
    pub fn button_colors(self, button: Button) -> Option<(u32, u32)> {
        let Self::Custom { dark, primary, .. } = self else {
            return None;
        };
        let primary = primary & 0xff_ffff;
        match button {
            Button::Primary => Some((primary, contrasting_mono(primary))),
            Button::Selected | Button::ActiveRow => {
                let background = mix(if dark { 0x202a38 } else { 0xffffff }, primary, 26);
                Some((background, readable_accent(primary, background)))
            }
            _ => None,
        }
    }
}

impl Ui {
    /// Resolve semantic colors once on a newly composed window, after adding its items.
    /// Explicit RGB fills and text colors keep their values. Recompose to change the theme.
    pub fn apply_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.dark = theme.is_dark();
        if theme == Theme::Light {
            return;
        }
        let accent_surfaces = match theme {
            Theme::Custom {
                primary, secondary, ..
            } => {
                let card = if self.dark {
                    0x202a38
                } else {
                    Fill::Card.rgb()
                };
                Some((
                    readable_accent(primary, card),
                    readable_accent(secondary, card),
                    mix(card, primary, 26),
                    mix(card, secondary, 12),
                    primary,
                    secondary,
                ))
            }
            _ => None,
        };
        for item in &mut self.items {
            match &mut item.kind {
                Kind::Image(image) if image.tint.is_some() => {
                    let tint = image.tint.unwrap();
                    let rgb = match (tint, accent_surfaces) {
                        (Fill::Blue, Some((_, _, _, _, primary, _))) => primary,
                        (Fill::Plot, Some((primary, ..))) => primary,
                        (Fill::Secondary, Some((_, secondary, ..))) => secondary,
                        (Fill::Secondary, None) if self.dark => 0xc8a9ff,
                        (Fill::Plot, None) if self.dark => 0x89c1ff,
                        _ => tint.rgb(),
                    };
                    if rgb != tint.rgb() {
                        image.recolor(rgb);
                    }
                }
                Kind::Box(fill, _) => {
                    if let Some((readable, _, selected, tint, primary, secondary)) = accent_surfaces
                    {
                        match fill {
                            Fill::Selected => *fill = Fill::Rgb(selected),
                            Fill::Tint => *fill = Fill::Rgb(tint),
                            Fill::Plot => *fill = Fill::Rgb(readable),
                            Fill::Blue => *fill = Fill::Rgb(primary),
                            Fill::Secondary => *fill = Fill::Rgb(secondary),
                            _ => {}
                        }
                    }
                    if self.dark {
                        *fill = match fill {
                            Fill::Plot => Fill::Rgb(0x89c1ff),
                            Fill::Canvas => Fill::Rgb(0x141b24),
                            Fill::Card => Fill::Rgb(0x202a38),
                            Fill::Sidebar => Fill::Rgb(0x192332),
                            Fill::Selected => Fill::Rgb(0x234571),
                            Fill::Tint => Fill::Rgb(0x1b324c),
                            Fill::Line => Fill::Rgb(0x394656),
                            Fill::Secondary => Fill::Rgb(0xc8a9ff),
                            _ => *fill,
                        };
                    }
                }
                Kind::Text(style) | Kind::Icon(_, style) => {
                    if let Some((primary, secondary, _, _, raw, _)) = accent_surfaces {
                        match style {
                            Style::OnPrimary => *style = Style::Color(contrasting_mono(raw)),
                            Style::Accent => *style = Style::Color(primary),
                            Style::Secondary => *style = Style::Color(secondary),
                            _ => {}
                        }
                    }
                    if self.dark {
                        *style = match style {
                            Style::Title => Style::NightTitle,
                            Style::Heading => Style::NightHeading,
                            Style::Small | Style::Muted => Style::NightMuted,
                            Style::Body => Style::White,
                            Style::Accent => Style::NightAccent,
                            Style::Secondary => Style::Color(0xc8a9ff),
                            Style::Red => Style::NightRed,
                            Style::Green => Style::NightGreen,
                            Style::Mono => Style::Ink(0xe5edf7),
                            _ => *style,
                        };
                    }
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
    let bg = luminance(background) + 0.05;
    let toward = contrasting_mono(background);
    // Preserve the requested hue where possible, adjusting only as much as needed for legibility.
    for percent in 0..=10 {
        let foreground = mix(color, toward, percent * 10);
        let fg = luminance(foreground) + 0.05;
        if fg.max(bg) / fg.min(bg) >= 4.5 {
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
    assert_eq!(ui.items[0].kind, Kind::Box(Fill::Rgb(0x141b24), 0));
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
