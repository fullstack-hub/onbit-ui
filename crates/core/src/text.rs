//! Numbered, column-clipped text. Callers supply the spans and styles.
use crate::{Style, Ui};
use unicode_width::UnicodeWidthChar;
#[derive(Clone, Copy, Debug)]
pub struct Span<'a> {
    pub text: &'a str,
    pub style: Style,
}
impl Ui {
    /// Returns the number of source lines, rendering only visible rows and columns.
    pub fn styled_lines(
        &mut self,
        [x, y, w, h]: [i32; 4],
        rows: &[&[Span<'_>]],
        first: usize,
        left: usize,
    ) -> usize {
        if w < 58 {
            return rows.len();
        }
        for (i, row) in rows
            .iter()
            .enumerate()
            .skip(first)
            .take((h / 26).max(0) as usize)
        {
            let top = y + (i - first) as i32 * 26;
            self.text([x, top, 52, 26], format!("{:>4}", i + 1), Style::Muted);
            let mut col = 0;
            let end = left.saturating_add((w - 58).max(0) as usize / 9);
            for span in *row {
                if col >= end {
                    break;
                }
                let mut text = String::new();
                let mut start = None;
                for c in span.text.chars() {
                    let width = if c == '\t' {
                        4 - col % 4
                    } else {
                        c.width().unwrap_or(0)
                    };
                    if col >= left && col + width <= end {
                        start.get_or_insert(col);
                        if c == '\t' {
                            text.push_str(&" ".repeat(width))
                        } else {
                            text.push(c)
                        }
                    }
                    col += width;
                    if col >= end {
                        break;
                    }
                }
                if let Some(n) = start
                    && !text.trim().is_empty()
                {
                    self.text(
                        [
                            x + 54 + ((n - left) * 9) as i32,
                            top,
                            ((col.min(end) - n) * 9) as i32 + 4,
                            26,
                        ],
                        text,
                        span.style,
                    );
                }
            }
        }
        rows.len()
    }
}

#[test]
fn clips_styled_columns() {
    let mut ui = Ui::default();
    let row = &[
        Span {
            text: "한글",
            style: Style::Accent,
        },
        Span {
            text: "abc",
            style: Style::Green,
        },
    ][..];
    let rows = &[row, row];
    assert_eq!(ui.styled_lines([0, 0, 103, 26], rows, 1, 2), 2);
    assert_eq!(ui.items.len(), 3);
    assert_eq!(ui.items[1].text, "글");
    assert_eq!(ui.items[2].text, "abc");
    assert_eq!(ui.items[2].kind, crate::Kind::Text(Style::Green));
}

/// Break text into lines no wider than `width`, as measured by `measure`.
/// Lines break at spaces, so Korean words stay whole, and between Chinese or
/// Japanese characters. Their closing punctuation stays with the text before it
/// and an opening bracket with the text after it. A longer word breaks between characters without
/// splitting an emoji or a combined letter. Explicit newlines are kept.
pub fn wrap(text: &str, width: f64, mut measure: impl FnMut(&str) -> f64) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut space = String::new();
        let mut fresh = true;
        for (unit, blank) in units(paragraph) {
            if blank {
                space.push_str(unit);
                continue;
            }
            // Indentation stays on the first line. Spaces at a break are dropped.
            let keep = !line.is_empty() || fresh;
            let candidate = format!("{line}{}{unit}", if keep { space.as_str() } else { "" });
            space.clear();
            if measure(&candidate) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                fresh = false;
            }
            for cluster in clusters(unit) {
                let candidate = format!("{line}{cluster}");
                if !line.is_empty() && measure(&candidate) > width {
                    lines.push(std::mem::replace(&mut line, cluster.to_owned()));
                    fresh = false;
                } else {
                    line = candidate;
                }
            }
        }
        lines.push(line);
    }
    lines
}

// Runs of spaces, words, and single Chinese or Japanese characters.
fn units(text: &str) -> Vec<(&str, bool)> {
    let east = |c: char| {
        matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
            | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}' | '\u{20000}'..='\u{3ffff}')
    };
    // Characters that never start a line, and those that never end one.
    let closes = |c: char| {
        "、。，．：；！？）」』】〕〉》｝］〗〙〛・ー〜々ゝゞヽヾぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ\
         ”’…‥％.,:;!?)]}%"
            .contains(c)
    };
    let opens = |c: char| "（「『【〔〈《｛［〖〘〚“‘([{".contains(c);
    let blank = |c: char| matches!(c, ' ' | '\t' | '\r');
    let mut units: Vec<(&str, bool)> = Vec::new();
    let mut start = 0;
    let mut previous = None;
    let mut opened = false;
    for cluster in clusters(text) {
        let at = cluster.as_ptr() as usize - text.as_ptr() as usize;
        let first = cluster.chars().next().unwrap_or(' ');
        let class = if blank(first) {
            0
        } else if east(first) {
            1
        } else {
            2
        };
        if let Some(held) = previous
            && (held != class || class == 1)
            && (held == 0 || class == 0 || !(opened || closes(first)))
        {
            units.push((&text[start..at], held == 0));
            start = at;
        }
        previous = Some(class);
        opened = opens(first);
    }
    if let Some(held) = previous {
        units.push((&text[start..], held == 0));
    }
    units
}

// An approximation of grapheme clusters: marks, joiners, variation selectors,
// Hangul vowels and finals, emoji modifiers and flag pairs stay attached.
fn clusters(text: &str) -> Vec<&str> {
    let mut clusters = Vec::new();
    let mut start = 0;
    let mut previous = None;
    let mut flags = 0;
    for (at, c) in text.char_indices() {
        let regional = ('\u{1f1e6}'..='\u{1f1ff}').contains(&c);
        let attached = (c.width() == Some(0))
            || matches!(c, '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
            || previous == Some('\u{200d}')
            || (regional && flags % 2 == 1);
        flags = if regional { flags + 1 } else { 0 };
        if previous.is_some() && !attached {
            clusters.push(&text[start..at]);
            start = at;
        }
        previous = Some(c);
    }
    if !text.is_empty() {
        clusters.push(&text[start..]);
    }
    clusters
}

#[test]
fn wraps_mixed_korean_and_emoji_without_splitting_characters() {
    // One column per narrow cluster and two per wide one.
    let measure = |s: &str| {
        clusters(s)
            .iter()
            .map(|c| c.chars().next().unwrap().width().unwrap_or(0))
            .sum::<usize>() as f64
    };
    let family = "👨‍👩‍👧‍👦";
    assert_eq!(clusters(&format!("가{family}🇰🇷🇺🇸👍🏽e\u{301}❤️")).len(), 7);
    assert_eq!(
        wrap("안녕하세요 반갑습니다 🎉 ok", 12., measure),
        ["안녕하세요", "반갑습니다", "🎉 ok"]
    );
    assert_eq!(
        wrap(&format!("{family}{family}{family}"), 4., measure),
        [format!("{family}{family}"), family.to_owned()]
    );
    assert_eq!(
        wrap("  a  b\n\n中文字", 4., measure),
        ["  a", "b", "", "中文", "字"]
    );
    assert_eq!(wrap("ab 中文", 5., measure), ["ab 中", "文"]);
    // Punctuation neither starts nor ends a line on the wrong side.
    assert_eq!(wrap("中文字。", 6., measure), ["中文", "字。"]);
    assert_eq!(wrap("用 vim。中", 6., measure), ["用", "vim。", "中"]);
    assert_eq!(
        wrap("中文（字）」文", 6., measure),
        ["中文", "（字）", "」文"]
    );
    assert_eq!(wrap("データ", 4., measure), ["デー", "タ"]);
    assert_eq!(wrap("한글", 0., measure), ["한", "글"]);
    assert_eq!(wrap("", 10., measure), [""]);
}

#[test]
fn punctuation_never_starts_or_ends_a_line_of_chinese_or_japanese() {
    let measure = |s: &str| clusters(s).len() as f64;
    for (text, lines) in [
        ("開いてください。", ["開いてくださ", "い。"]),
        ("中文中文中文中”", ["中文中文中文", "中”"]),
        ("中文中文中文中…", ["中文中文中文", "中…"]),
        ("中文中文中文中.", ["中文中文中文", "中."]),
        ("中文中文中“中”", ["中文中文中", "“中”"]),
    ] {
        let width = if text.ends_with('”') && text.contains('“') {
            6.
        } else {
            7.
        };
        assert_eq!(wrap(text, width, measure), lines, "{text}");
    }
}
