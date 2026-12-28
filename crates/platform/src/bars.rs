//! The scroll bars of every backend: a thin thumb over the content, without a
//! track, that shows while the content scrolls and then fades.
// The GTK bars keep their own length and fade.
#![cfg_attr(target_os = "linux", allow(dead_code))]
use onbit_core::{Style, Theme};

/// Width of the thumb, and under the pointer.
pub(crate) const WIDTH: i32 = 6;
pub(crate) const WIDE: i32 = 8;
/// Room between the thumb and the edge of the area, and at both ends.
pub(crate) const MARGIN: i32 = 2;
/// The strip that takes the pointer.
pub(crate) const STRIP: i32 = WIDE + 2 * MARGIN;
/// Shortest thumb.
#[cfg(any(windows, target_os = "linux"))]
pub(crate) const SHORTEST: i32 = 24;
/// How much of the color covers the content, at rest and in use.
pub(crate) const ALPHA: f64 = 0.28;
pub(crate) const ACTIVE_ALPHA: f64 = 0.5;
/// Time from the last scroll, or from when the pointer left the thumb, until the
/// thumb leaves.
pub(crate) const HIDE_MS: u32 = 1000;
pub(crate) const FADE_MS: u32 = 200;

/// The application's color, or the text color of the theme.
pub(crate) fn color(chosen: Option<u32>, theme: Theme) -> u32 {
    chosen.unwrap_or_else(|| theme.ink(Style::Body)) & 0xffffff
}

/// Whether the application chose its own accent, which native controls then
/// take instead of the one of the system. Windows draws them itself.
#[cfg(not(windows))]
pub(crate) fn app_accent(theme: Theme) -> bool {
    !matches!(theme, Theme::Light | Theme::Dark)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_follows_the_text_unless_the_application_chooses() {
        assert_eq!(
            color(None, Theme::Dark),
            Theme::Dark.ink(Style::Body) & 0xffffff
        );
        assert_ne!(color(None, Theme::Dark), color(None, Theme::Light));
        assert_eq!(color(Some(0x1234_5678), Theme::Dark), 0x34_5678);
        #[cfg(not(windows))]
        {
            assert!(!app_accent(Theme::Dark));
            assert!(app_accent(Theme::from_seed(0x245dd4, true)));
        }
    }
}
