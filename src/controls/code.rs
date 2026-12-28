//! Tokenize before clipping to the viewport so that a block comment or raw
//! string opened offscreen stays colored when scrolled into view.
use super::*;
use rustc_lexer::{LiteralKind, TokenKind};
use std::ops::Range;

impl CodeBlock {
    /// Render a window of wrapped Rust source. Row numbers start at one.
    /// Use zero for continuations. Only the requested rows create views.
    pub fn show_rust_window(
        self,
        ui: &mut Ui,
        [x, y, w, h]: Rect,
        rows: &[(usize, String)],
        visible: Range<usize>,
    ) {
        let Some(slice) = rows.get(visible.clone()) else {
            return;
        };
        let step = h / slice.len().max(1) as i32;
        if step <= 0 || w <= 0 {
            return;
        }
        let start = ui.items.len();
        for (i, (n, text)) in slice.iter().enumerate() {
            let line = match (self.line_numbers, *n) {
                (false, _) => text.clone(),
                (true, 0) => format!("    {text}"),
                (true, n) => format!("{:>3} {text}", self.first_line.saturating_add(n - 1)),
            };
            ui.text([x, y + i as i32 * step, w, step], line, Style::Mono);
        }
        highlight(
            &mut ui.items[start..],
            rows.iter().map(|(n, s)| (*n, s.as_str())),
            visible.start,
        );
    }
}

fn tone(kind: TokenKind, text: &str) -> Option<Style> {
    match kind {
        TokenKind::LineComment | TokenKind::BlockComment { .. } => Some(Style::Muted),
        TokenKind::Literal {
            kind: LiteralKind::Int { .. } | LiteralKind::Float { .. },
            ..
        } => Some(Style::Tertiary),
        TokenKind::Literal { .. } => Some(Style::Green),
        TokenKind::Ident
            if matches!(
                text,
                "as" | "async"
                    | "await"
                    | "break"
                    | "const"
                    | "continue"
                    | "crate"
                    | "dyn"
                    | "else"
                    | "enum"
                    | "extern"
                    | "false"
                    | "fn"
                    | "for"
                    | "if"
                    | "impl"
                    | "in"
                    | "let"
                    | "loop"
                    | "match"
                    | "mod"
                    | "move"
                    | "mut"
                    | "pub"
                    | "ref"
                    | "return"
                    | "self"
                    | "Self"
                    | "static"
                    | "struct"
                    | "super"
                    | "trait"
                    | "true"
                    | "type"
                    | "unsafe"
                    | "use"
                    | "where"
                    | "while"
            ) =>
        {
            Some(Style::Accent)
        }
        _ => None,
    }
}

pub(super) fn highlight<'a>(
    items: &mut [Item],
    rows: impl Iterator<Item = (usize, &'a str)>,
    first: usize,
) {
    if items.is_empty() {
        return;
    }
    let mut source = String::new();
    let mut bounds = Vec::with_capacity(items.len());
    for (i, (number, line)) in rows.take(first + items.len()).enumerate() {
        if number != 0 && i != 0 {
            source.push('\n');
        }
        let start = source.len();
        source.push_str(line);
        if i >= first {
            bounds.push(start..source.len());
        }
    }
    let mut cursor = 0;
    let mut tokens = rustc_lexer::tokenize(&source)
        .filter_map(|token| {
            let start = cursor;
            cursor += token.len;
            let color = tone(token.kind, &source[start..cursor])?;
            Some((start..cursor, color))
        })
        .peekable();
    for (item, line) in items.iter_mut().zip(bounds) {
        let prefix = item.text.len() - line.len();
        let mut spans = vec![];
        while let Some((range, color)) = tokens.peek() {
            if range.start >= line.end {
                break;
            }
            if range.end > line.start && !line.is_empty() {
                let start = prefix + range.start.saturating_sub(line.start);
                let end = prefix + range.end.min(line.end) - line.start;
                spans.push((start..end, *color));
            }
            if range.end > line.end {
                break;
            }
            tokens.next();
        }
        if !spans.is_empty() {
            item.syntax = Some(spans.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_colors_preserve_text_numbers_and_diff_marks() {
        let rows = [
            (Line::Plain, "let 값 = \"// 한글 🦀\"; // 주석"),
            (Line::Added, "fn main() {}"),
        ];
        let mut ui = Ui::default();
        CodeBlock::new()
            .first_line(7)
            .rust(true)
            .show(&mut ui, [0, 0, 400, 60], &rows);
        assert_eq!(ui.items.len(), 2);
        assert_eq!(ui.items[1].text, "  8 + fn main() {}");
        let line = &ui.items[0];
        let colored: Vec<_> = line
            .syntax
            .as_ref()
            .unwrap()
            .iter()
            .map(|(r, s)| (&line.text[r.clone()], *s))
            .collect();
        assert_eq!(
            colored,
            [
                ("let", Style::Accent),
                ("\"// 한글 🦀\"", Style::Green),
                ("// 주석", Style::Muted)
            ]
        );
        for theme in [Theme::Light, Theme::Dark] {
            let mut text = String::new();
            let mut colors = std::collections::HashSet::new();
            line.styled_parts(theme, Style::Mono, |part, rgb| {
                text.push_str(part);
                colors.insert(rgb);
            });
            assert_eq!(text, line.text);
            assert_eq!(colors.len(), 4);
        }
        let mut plain = Ui::default();
        CodeBlock::new().show(&mut plain, [0, 0, 400, 60], &rows);
        assert!(plain.items.iter().all(|i| i.syntax.is_none()));
    }

    #[test]
    fn rust_window_tracks_multiline_tokens_and_wraps() {
        let rows = [
            (1, "/* outer /* nested */".into()),
            (2, "end */ let s = r#\"".into()),
            (0, "    // still a string".into()),
            (3, "\"#; // end".into()),
        ];
        let mut ui = Ui::default();
        CodeBlock::new().line_numbers(false).show_rust_window(
            &mut ui,
            [0, 0, 400, 60],
            &rows,
            1..4,
        );
        assert_eq!(ui.items.len(), 3);
        for (item, expected) in ui.items.iter().zip([
            vec![Style::Muted, Style::Accent, Style::Green],
            vec![Style::Green],
            vec![Style::Green, Style::Muted],
        ]) {
            let colors: Vec<_> = item
                .syntax
                .as_ref()
                .unwrap()
                .iter()
                .map(|(_, s)| *s)
                .collect();
            assert_eq!(colors, expected);
        }
    }
}
