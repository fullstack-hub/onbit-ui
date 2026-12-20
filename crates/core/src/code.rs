//! UTF-8 Rust source view and line-based edit script.
use crate::{Style, Ui};
use rustc_lexer::TokenKind;
use similar::{Algorithm, DiffTag, capture_diff_slices};
use unicode_width::UnicodeWidthChar;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Class {
    Normal,
    Keyword,
    Comment,
    Literal,
    Lifetime,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Span<'a> {
    pub class: Class,
    pub text: &'a str,
}
pub fn highlight(source: &str) -> Vec<Vec<Span<'_>>> {
    let mut rows = vec![vec![]];
    let mut rest = source;
    for token in rustc_lexer::tokenize(source) {
        let (value, next) = rest.split_at(token.len);
        rest = next;
        let class = match token.kind {
            TokenKind::LineComment | TokenKind::BlockComment { .. } => Class::Comment,
            TokenKind::Literal { .. } => Class::Literal,
            TokenKind::Lifetime { .. } => Class::Lifetime,
            TokenKind::Ident
                if matches!(
                    value,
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
                        | "yield"
                        | "try"
                        | "gen"
                        | "abstract"
                        | "become"
                        | "box"
                        | "do"
                        | "final"
                        | "macro"
                        | "override"
                        | "priv"
                        | "typeof"
                        | "unsized"
                        | "virtual"
                ) =>
            {
                Class::Keyword
            }
            _ => Class::Normal,
        };
        for (i, part) in value.split('\n').enumerate() {
            if i != 0 {
                rows.push(vec![]);
            }
            if !part.is_empty() {
                rows.last_mut().unwrap().push(Span { class, text: part });
            }
        }
    }
    rows
}
#[derive(Debug, PartialEq, Eq)]
pub struct Change<'a> {
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: &'a str,
}
pub fn changes<'a>(old: &'a str, new: &'a str) -> Vec<Change<'a>> {
    let a: Vec<_> = old.split_inclusive('\n').collect();
    let b: Vec<_> = new.split_inclusive('\n').collect();
    let mut out = Vec::new();
    for op in capture_diff_slices(Algorithm::Myers, &a, &b) {
        let (tag, orig, edit) = op.as_tag_tuple();
        if tag != DiffTag::Equal {
            for i in orig.clone() {
                out.push(Change {
                    old: Some(i + 1),
                    new: None,
                    text: a[i],
                });
            }
        }
        for j in edit.clone() {
            out.push(Change {
                old: (tag == DiffTag::Equal).then(|| orig.start + 1 + (j - edit.start)),
                new: Some(j + 1),
                text: b[j],
            });
        }
    }
    out
}
impl Ui {
    /// Returns the number of source lines, rendering only visible rows and columns.
    pub fn rust_source(
        &mut self,
        [x, y, w, h]: [i32; 4],
        source: &str,
        first: usize,
        left: usize,
    ) -> usize {
        let rows = highlight(source);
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
            for span in row {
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
                    let ink = match span.class {
                        Class::Keyword => 0x195bc2,
                        Class::Normal => 0x202938,
                        Class::Literal => 0x067754,
                        Class::Lifetime => 0xa22c42,
                        Class::Comment => 0x646b77,
                    };
                    self.text(
                        [
                            x + 54 + ((n - left) * 9) as i32,
                            top,
                            ((col.min(end) - n) * 9) as i32 + 4,
                            26,
                        ],
                        text,
                        Style::Ink(ink),
                    );
                }
            }
        }
        rows.len()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rust_lexical_boundaries() {
        let rows = highlight("/* fn\n /* let */ */ pub fn 한글() { let x = r#\"let\"#; }");
        assert_eq!(rows[1][0].class, Class::Comment);
        assert_eq!(
            rows[1].iter().filter(|s| s.class == Class::Keyword).count(),
            3
        );
        assert!(rows[1].iter().any(|s| s.class == Class::Literal));
    }
    #[test]
    fn replay_both_sides() {
        for (a, b) in [
            ("첫째\n둘째\n셋째\n", "첫째\n추가\n셋째"),
            ("", "a"),
            ("a", ""),
            ("a\na\n", "a\n"),
        ] {
            let edits = changes(a, b);
            assert_eq!(
                edits
                    .iter()
                    .filter(|e| e.old.is_some())
                    .map(|e| e.text)
                    .collect::<String>(),
                a
            );
            assert_eq!(
                edits
                    .iter()
                    .filter(|e| e.new.is_some())
                    .map(|e| e.text)
                    .collect::<String>(),
                b
            );
        }
    }
}
