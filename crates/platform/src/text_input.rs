//! Platform independent rules for text input events: offsets inside a
//! composition, the text of a key and consecutive clicks.
#[cfg(any(windows, target_os = "macos", test))]
use std::ops::Range;

/// The byte offset of the character holding the UTF-16 offset `units`.
/// An offset inside a surrogate pair moves back to the start of the character.
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) fn utf16_byte(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (byte, c) in text.char_indices() {
        seen += c.len_utf16();
        if seen > units {
            return byte;
        }
    }
    text.len()
}

/// A UTF-16 selection as a byte range of `text`. An offset past the end,
/// including AppKit's NSNotFound, is the end of the text.
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) fn utf16_range(text: &str, start: usize, length: usize) -> Range<usize> {
    let end = start.saturating_add(length);
    utf16_byte(text, start)..utf16_byte(text, end)
}

/// The byte offset after `characters` code points, as GTK counts its cursor.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn char_byte(text: &str, characters: usize) -> usize {
    text.char_indices()
        .nth(characters)
        .map_or(text.len(), |(byte, _)| byte)
}

/// Jamo, which Korean keyboard layouts type on letter keys.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn is_hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}')
}

/// Keep what a key types. Control codes and AppKit's private function key
/// characters are not text.
pub(crate) fn key_text(value: &str) -> Option<&str> {
    let text = !value.is_empty()
        && value
            .chars()
            .all(|c| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&c));
    text.then_some(value)
}

/// Consecutive presses of one button for systems that do not count them.
#[cfg(any(windows, target_os = "linux", test))]
#[derive(Default)]
pub(crate) struct Clicks {
    last: Option<(u8, u32, (i32, i32))>,
    count: u32,
}

#[cfg(any(windows, target_os = "linux", test))]
impl Clicks {
    /// `time` is in milliseconds and may wrap. `distance` is how far the
    /// pointer may move from the previous press on each axis.
    pub(crate) fn press(
        &mut self,
        button: u8,
        time: u32,
        at: (i32, i32),
        interval: u32,
        distance: (u32, u32),
    ) -> u32 {
        let repeated = self.last.is_some_and(|(previous, then, from)| {
            previous == button
                && time.wrapping_sub(then) <= interval
                && at.0.abs_diff(from.0) <= distance.0
                && at.1.abs_diff(from.1) <= distance.1
        });
        self.count = if repeated {
            self.count.saturating_add(1)
        } else {
            1
        };
        self.last = Some((button, time, at));
        self.count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_become_byte_boundaries() {
        // A Hangul syllable, a surrogate pair and an ASCII letter.
        let text = "한😀a";
        let bytes: Vec<_> = (0..=5).map(|units| utf16_byte(text, units)).collect();
        assert_eq!(bytes, [0, 3, 3, 7, 8, 8]);
        assert_eq!(utf16_range(text, 1, 2), 3..7);
        assert_eq!(utf16_range(text, 4, 0), 8..8);
        assert_eq!(utf16_range(text, isize::MAX as usize, 0), 8..8);
        assert_eq!(utf16_range(text, 0, usize::MAX), 0..8);
        assert_eq!(utf16_range("", 3, 1), 0..0);
    }

    #[test]
    fn character_offsets_become_byte_boundaries() {
        let bytes: Vec<_> = (0..=4).map(|n| char_byte("한😀a", n)).collect();
        assert_eq!(bytes, [0, 3, 7, 8, 8]);
    }

    #[test]
    fn hangul_jamo_are_recognized() {
        assert!(is_hangul('ㅊ') && is_hangul('ᄎ'));
        assert!(!is_hangul('c') && !is_hangul('한') && !is_hangul('ж'));
    }

    #[test]
    fn only_typed_text_is_a_key_value() {
        for value in ["c", "C", " ", "ㅊ", "´"] {
            assert_eq!(key_text(value), Some(value));
        }
        for value in ["", "\r", "\t", "\u{8}", "\u{1b}", "\u{7f}", "\u{f700}"] {
            assert_eq!(key_text(value), None, "{value:?}");
        }
    }

    #[test]
    fn clicks_count_while_button_time_and_place_match() {
        let mut clicks = Clicks::default();
        let mut press = |button, time, at| clicks.press(button, time, at, 500, (2, 2));
        assert_eq!(press(0, u32::MAX - 100, (10, 10)), 1);
        // The clock wraps and each press is compared with the one before it.
        assert_eq!(press(0, 100, (12, 8)), 2);
        assert_eq!(press(0, 600, (14, 8)), 3);
        assert_eq!(press(0, 1101, (14, 8)), 1);
        assert_eq!(press(2, 1110, (14, 8)), 1);
        assert_eq!(press(2, 1120, (17, 8)), 1);
        assert_eq!(press(2, 1130, (17, 11)), 1);
    }
}
