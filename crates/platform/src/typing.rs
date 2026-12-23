//! Fields that report changes while the user types.

/// Where a caret at `caret` in `old` belongs in the text that replaced it: the
/// same distance from the end while the text after it is unchanged, and the
/// same distance from the start otherwise.
pub(crate) fn caret<T: PartialEq>(old: &[T], new: &[T], caret: usize) -> usize {
    let caret = caret.min(old.len());
    let rest = &old[caret..];
    if new.ends_with(rest) {
        new.len() - rest.len()
    } else {
        caret.min(new.len())
    }
}

/// The model of the window tests of the backends. `upper` is rewritten in
/// capitals, `code` is limited to four characters and then moves the focus to
/// `plain`, which is not chosen.
#[cfg(all(test, not(target_os = "macos")))]
pub(crate) mod fixture {
    use onbit_core::*;
    use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

    #[derive(Default)]
    pub(crate) struct Data {
        pub(crate) edits: RefCell<Vec<(String, String)>>,
    }

    #[derive(Default)]
    pub(crate) struct Model {
        pub(crate) data: Rc<Data>,
        pub(crate) values: BTreeMap<String, String>,
        pub(crate) focus: Option<FocusRequest>,
    }

    impl Application for Model {
        fn initially_visible(&self) -> bool {
            !cfg!(windows)
        }
        fn take_focus_request(&mut self) -> Option<FocusRequest> {
            self.focus.take()
        }
        fn title(&self) -> &str {
            "Typing"
        }
        fn size(&self) -> (i32, i32) {
            (320, 300)
        }
        fn value(&self, key: &str) -> &str {
            self.values.get(key).map_or("", String::as_str)
        }
        fn edit(&mut self, key: &str, value: String) {
            self.data
                .edits
                .borrow_mut()
                .push((key.into(), value.clone()));
            let value = match key {
                "upper" | "notes" => value.to_uppercase(),
                "code" => {
                    let value: String = value.chars().take(4).collect();
                    if value.chars().count() == 4 {
                        self.focus = Some(FocusRequest::new("plain"));
                    }
                    value
                }
                _ => value,
            };
            self.values.insert(key.into(), value);
        }
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            for (row, key) in ["upper", "code", "plain"].into_iter().enumerate() {
                ui.field([0, row as i32 * 40, 200, 30], key, key, key == "code");
            }
            ui.text_area([0, 120, 200, 100], "Notes", "notes");
            for key in ["upper", "code", "notes"] {
                ui.edit_while_typing(key);
            }
            ui
        }
    }
}

#[cfg(test)]
mod tests {
    use super::caret;

    #[test]
    fn caret_stays_with_the_text_around_it() {
        let map = |old: &str, new: &str, at| caret(old.as_bytes(), new.as_bytes(), at);
        assert_eq!(map("ab", "AB", 2), 2);
        assert_eq!(map("abc", "ABC", 1), 1);
        assert_eq!(map("abcde", "abcd", 5), 4);
        assert_eq!(map("abXcd", "abXc", 3), 3);
        assert_eq!(map("0101", "010-1", 4), 5);
        assert_eq!(map("x1234", "1234", 1), 0);
        assert_eq!(map("ab", "", 1), 0);
    }
}
