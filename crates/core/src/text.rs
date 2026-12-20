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
