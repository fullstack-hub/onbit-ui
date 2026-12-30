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
        // A line is always a contiguous slice. Measure it in place to preserve
        // kerning across words, and only allocate the lines we return.
        let (mut start, mut end) = (0, 0);
        for unit in units(paragraph) {
            if measure(&paragraph[start..unit.end]) <= width {
                end = unit.end;
                continue;
            }
            if start != end {
                lines.push(paragraph[start..end].to_owned());
            }
            // Drop spaces at a break, including indentation that did not fit.
            start = unit.start;
            end = start;
            for cluster in clusters(&paragraph[unit]) {
                let next = end + cluster.len();
                if start != end && measure(&paragraph[start..next]) > width {
                    lines.push(paragraph[start..end].to_owned());
                    start = end;
                }
                end = next;
            }
        }
        lines.push(paragraph[start..end].to_owned());
    }
    lines
}

// Ranges of words or Chinese and Japanese characters. Gaps are whitespace.
fn units(text: &str) -> Vec<std::ops::Range<usize>> {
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
    let mut units = Vec::new();
    let mut start = 0;
    let mut previous = None;
    let mut opened = false;
    let mut at = 0;
    for cluster in clusters(text) {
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
            if held != 0 {
                units.push(start..at);
            }
            start = at;
        }
        previous = Some(class);
        opened = opens(first);
        at += cluster.len();
    }
    if let Some(1 | 2) = previous {
        units.push(start..text.len());
    }
    units
}

// An approximation of grapheme clusters: marks, joiners, variation selectors,
// Hangul vowels and finals, emoji modifiers and flag pairs stay attached.
fn clusters(text: &str) -> impl Iterator<Item = &str> {
    let mut chars = text.char_indices();
    let mut start = 0;
    let mut previous = None;
    let mut flags = 0;
    std::iter::from_fn(move || {
        for (at, c) in chars.by_ref() {
            let regional = ('\u{1f1e6}'..='\u{1f1ff}').contains(&c);
            let attached = (c.width() == Some(0))
                || matches!(c, '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
                || previous == Some('\u{200d}')
                || (regional && flags % 2 == 1);
            flags = if regional { flags + 1 } else { 0 };
            let split = previous.is_some() && !attached;
            previous = Some(c);
            if split {
                let cluster = &text[start..at];
                start = at;
                return Some(cluster);
            }
        }
        let last = &text[start..];
        start = text.len();
        (!last.is_empty()).then_some(last)
    })
}

#[test]
fn wraps_mixed_korean_and_emoji_without_splitting_characters() {
    // One column per narrow cluster and two per wide one.
    let measure = |s: &str| {
        clusters(s)
            .map(|c| c.chars().next().unwrap().width().unwrap_or(0))
            .sum::<usize>() as f64
    };
    let family = "👨‍👩‍👧‍👦";
    assert_eq!(clusters(&format!("가{family}🇰🇷🇺🇸👍🏽e\u{301}❤️")).count(), 7);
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
    let measure = |s: &str| clusters(s).count() as f64;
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

#[test]
fn breaks_keep_only_the_original_interior_spaces() {
    let width = |s: &str| s.chars().count() as f64;
    assert_eq!(
        wrap("  가  나    다   \n  \n", 6., width),
        ["  가  나", "다", "", ""]
    );
    assert_eq!(wrap("  ab\tcdef  ", 2., width), ["ab", "cd", "ef"]);
    assert_eq!(
        wrap(" A 가  매우긴단어", -1., width),
        ["A", "가", "매", "우", "긴", "단", "어"]
    );
}
