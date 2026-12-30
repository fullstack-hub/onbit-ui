use super::*;

// include_str! keeps the checkout's line endings. Normalize only the
// selected functions, before inserting variants and settings into Rust code.
fn rust_lines(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains('\r') {
        text.replace("\r\n", "\n").into()
    } else {
        text.into()
    }
}

impl Demo {
    pub(super) fn source(&self) -> String {
        let signature = format!("fn {}(", self.name);
        let start = self.file.find(&signature).expect("demo function");
        let rest = &self.file[start..];
        let end = rest.find("\n}").expect("function ending");
        rust_lines(&rest[..end + 2]).into_owned()
    }

    /// Include local functions referenced by the example, including their dependencies.
    pub(super) fn with_helpers(&self, mut source: String) -> String {
        let file = self.file;
        let mut functions = Vec::new();
        let mut offset = 0;
        for line in file.split_inclusive('\n') {
            let declaration = line
                .strip_prefix("fn ")
                .or_else(|| line.strip_prefix("pub fn "))
                .or_else(|| line.strip_prefix("pub(super) fn "));
            if let Some(declaration) = declaration
                && let Some(end) = declaration.find('(')
            {
                let name = &declaration[..end];
                if name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                    let rest = &file[offset..];
                    if let Some(end) = rest.find("\n}") {
                        functions.push((name, &rest[..end + 2]));
                    }
                }
            }
            offset += line.len();
        }
        // The application calls these functions, not the example's view.
        let callbacks: &[&str] = match self.id {
            "ui.native" => &["draw_surface", "sun_moves", "move_sun"],
            "ui.animation" => &["play", "play_frame", "start_work", "work_woken"],
            "ui.file" => &["requested_dialog", "file_result", "dropped_files"],
            "ui.scroll" => &["requested_focus", "requested_scroll", "visible_tasks"],
            "ui.rows" => &["rows_action", "rows_key"],
            "ui.font" => &["requested_dialog", "loaded_font"],
            "ui.popup_window" | "ui.title_bar" => &["requested_window"],
            "ui.text_input" => &["editor_window"],
            _ => &[],
        };
        let mut included = vec![self.name];
        loop {
            let code = without_strings_and_comments(&source);
            let next = functions.iter().find(|(name, _)| {
                !included.contains(name) && (callbacks.contains(name) || references(&code, name))
            });
            let Some(&(name, helper)) = next else { break };
            included.push(name);
            source.push_str("\n\n");
            let body = helper.strip_prefix("pub(super) ").unwrap_or(helper);
            source.push_str(&rust_lines(body));
        }
        source
    }
}

// Ignore comments and string contents when deciding which helper is referenced.
// Preserve bytes and offsets so identifier boundaries remain unambiguous.
fn without_strings_and_comments(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut result = bytes.to_vec();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            result[start..i].fill(b' ');
        } else if bytes[i..].starts_with(b"//") {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            result[start..i].fill(b' ');
        } else if bytes[i..].starts_with(b"/*") {
            let start = i;
            i += 2;
            let mut depth = 1;
            while i < bytes.len() && depth > 0 {
                if bytes[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            result[start..i].fill(b' ');
        } else {
            i += 1;
        }
    }
    result
}

fn references(code: &[u8], name: &str) -> bool {
    let name = name.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    code.windows(name.len()).enumerate().any(|(i, word)| {
        if word != name
            || (i > 0 && (ident(code[i - 1]) || code[i - 1] == b'.' || code[i - 1] == b':'))
            || code.get(i + name.len()).is_some_and(|&c| ident(c))
        {
            return false;
        }
        let before = code[..i]
            .iter()
            .rev()
            .copied()
            .find(|c| !c.is_ascii_whitespace());
        let after = code[i + name.len()..]
            .iter()
            .copied()
            .find(|c| !c.is_ascii_whitespace());
        // A declaration, such as a trait method, is not a use of another function.
        if code[..i].trim_ascii_end().ends_with(b"fn") {
            return false;
        }
        // Calls and callbacks passed as function values are both dependencies.
        after == Some(b'(')
            || (matches!(before, Some(b'(' | b',')) && matches!(after, Some(b')' | b',')))
    })
}
