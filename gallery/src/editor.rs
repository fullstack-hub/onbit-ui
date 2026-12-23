use crate::Demo;
use onbit_ui::*;
use std::ops::Range;
const SOURCE: &str = include_str!("editor.rs");
pub const DEMOS: &[Demo] = &[demo!(
    "ui.text_input",
    "Custom Text Input",
    "Draw typed text and place the candidate window.",
    text_input
)];

/// The request for the editor window.
#[derive(Clone, Copy)]
pub(super) struct Editor {
    pub size: i32,
    pub show_area: bool,
    /// Show the keys as pressed, beside an ordinary text field.
    pub raw: bool,
}

fn text_input(ui: &mut Ui, s: &State) {
    let spec = Editor {
        size: if s.on("setting.0") { 24 } else { 17 },
        show_area: !s.on("setting.1"),
        raw: s.on("setting.2"),
    };
    ui.flow().w(440).h(112).center().gap(8).children(|col| {
        col.slot(440, 64, |ui, [x, y, w, _]| {
            // A composition after the typed text, as the window draws it.
            let line = [x, y, w, 36];
            // The window returns this from Application::ime_cursor_area.
            let area = caret_area(line, "Onbit ", 6, "한", 0..3, spec.size);
            draw_line(ui, line, "Onbit ", 6, "한", 0..3, 0..0, spec.size);
            if spec.show_area {
                draw_area(ui, area);
            }
            let hint = if spec.raw {
                "Press keys in the editor window, then type in its field."
            } else {
                "Type, compose and double click in the editor window."
            };
            ui.text([x, y + 42, w, 20], hint, Style::Muted);
        });
        col.slot(440, 40, |ui, [x, y, _, h]| {
            let open = Action::message(spec).id("open-editor");
            ui.button([x, y, 140, h], "Open editor", open, Button::Primary);
        });
    });
}

fn line_style(size: i32) -> Style {
    Style::Custom(Font::new(f64::from(size)).monospace())
}

/// The width of `text`, including its trailing spaces.
fn text_width(text: &str, size: i32) -> i32 {
    let style = line_style(size);
    fonts::measure(&format!("{text}|"), style).0 - fonts::measure("|", style).0
}

/// The rectangle of the converting clause, or the caret, in window coordinates.
/// Return it from `Application::ime_cursor_area`.
fn caret_area(
    [x, y, _, h]: [i32; 4],
    text: &str,
    caret: usize,
    preedit: &str,
    marked: Range<usize>,
    size: i32,
) -> [i32; 4] {
    let start = format!("{}{}", &text[..caret], &preedit[..marked.start]);
    let width = text_width(&preedit[marked], size).max(2);
    [x + 8 + text_width(&start, size), y + 4, width, h - 8]
}

/// Draw one line with the composition at the caret. The offsets are bytes.
#[allow(clippy::too_many_arguments)]
fn draw_line(
    ui: &mut Ui,
    [x, y, w, h]: [i32; 4],
    text: &str,
    caret: usize,
    preedit: &str,
    marked: Range<usize>,
    selected: Range<usize>,
    size: i32,
) {
    let at = |prefix: &str| x + 8 + text_width(prefix, size);
    ui.panel([x, y, w, h], Fill::SurfaceContainer, 8);
    if !selected.is_empty() {
        let left = at(&text[..selected.start]);
        let right = at(&text[..selected.end]);
        ui.panel([left, y + 4, right - left, h - 8], Fill::Secondary, 2);
    }
    let shown = format!("{}{preedit}{}", &text[..caret], &text[caret..]);
    let line = [x + 8, y + (h - size - 8) / 2, w - 16, size + 8];
    ui.text(line, shown.as_str(), line_style(size));
    // A thin line under the composition and a thick one under its selection.
    let under = |ui: &mut Ui, range: Range<usize>, thickness: i32| {
        let left = at(&shown[..caret + range.start]);
        let right = at(&shown[..caret + range.end]);
        let top = y + h - 3 - thickness;
        ui.panel([left, top, right - left, thickness], Fill::Blue, 0);
    };
    if !preedit.is_empty() {
        under(ui, 0..preedit.len(), 1);
        if !marked.is_empty() {
            under(ui, marked.clone(), 3);
        }
    }
    let cursor = at(&shown[..caret + marked.end]);
    ui.panel([cursor, y + 6, 2, h - 12], Fill::Blue, 0);
}

/// Show the rectangle that the input method receives.
fn draw_area(ui: &mut Ui, [x, y, w, h]: [i32; 4]) {
    for edge in [
        [x, y, w, 1],
        [x, y + h - 1, w, 1],
        [x, y, 1, h],
        [x + w - 1, y, 1, h],
    ] {
        ui.panel(edge, Fill::Red, 0);
    }
}

/// The byte offset in `text` nearest to `x` points from its start.
fn offset_at(text: &str, x: i32, size: i32) -> usize {
    text.char_indices()
        .map(|(byte, _)| byte)
        .chain([text.len()])
        .min_by_key(|&byte| text_width(&text[..byte], size).abs_diff(x))
        .unwrap_or(0)
}

/// The word, or the run of spaces, around `caret`.
fn word_at(text: &str, caret: usize) -> Range<usize> {
    let space = text[caret..].starts_with(char::is_whitespace);
    let other = |c: char| c.is_whitespace() != space;
    let start = text[..caret].rfind(other).map_or(0, |i| {
        i + text[i..].chars().next().map_or(1, char::len_utf8)
    });
    let end = text[caret..].find(other).map_or(text.len(), |i| caret + i);
    start..end
}

pub(super) fn editor_window(event: &Action) -> Option<Box<dyn Application>> {
    // In Application::dispatch, keep this event and call RedrawHandle::request.
    // Return the window from Application::take_new_window.
    struct EditorWindow {
        spec: Editor,
        width: i32,
        text: String,
        caret: usize,
        selected: Range<usize>,
        preedit: String,
        marked: Range<usize>,
        next_marked: Range<usize>,
        value: Option<String>,
        key: String,
        clicks: u32,
        button: Option<u8>,
        redraw: Option<RedrawHandle>,
        focus: Option<FocusRequest>,
        name: String,
    }
    impl EditorWindow {
        fn line(&self) -> [i32; 4] {
            [24, 56, self.width - 48, 40]
        }
        fn insert(&mut self, value: &str) {
            if !self.selected.is_empty() {
                self.caret = self.selected.start;
                self.text.replace_range(self.selected.clone(), "");
                self.selected = 0..0;
            }
            self.text.insert_str(self.caret, value);
            self.caret += value.len();
        }
        fn step(&self, forward: bool) -> usize {
            if forward {
                let next = self.text[self.caret..].chars().next();
                self.caret + next.map_or(0, char::len_utf8)
            } else {
                let previous = self.text[..self.caret].chars().next_back();
                self.caret - previous.map_or(0, char::len_utf8)
            }
        }
        fn key_down(&mut self, code: &str) -> bool {
            let to = match code {
                "ArrowLeft" => self.step(false),
                "ArrowRight" => self.step(true),
                "Home" => 0,
                "End" => self.text.len(),
                "Backspace" => {
                    if self.selected.is_empty() {
                        self.selected = self.step(false)..self.caret;
                    }
                    self.insert("");
                    return true;
                }
                _ => return false,
            };
            self.caret = to;
            self.selected = 0..0;
            true
        }
    }
    impl Application for EditorWindow {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn window_ready(&mut self, redraw: RedrawHandle) {
            self.redraw = Some(redraw);
        }
        fn take_focus_request(&mut self) -> Option<FocusRequest> {
            self.focus.take()
        }
        fn ime_cursor_area(&self) -> Option<[i32; 4]> {
            let (line, text, size) = (self.line(), &self.text, self.spec.size);
            let marked = self.marked.clone();
            Some(caret_area(
                line,
                text,
                self.caret,
                &self.preedit,
                marked,
                size,
            ))
        }
        fn ime_selection(&mut self, selection: Range<usize>) {
            self.next_marked = selection;
        }
        fn key_value(&mut self, value: Option<&str>) {
            self.value = value.map(str::to_owned);
        }
        fn click_count(&mut self, count: u32) {
            self.clicks = count;
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            let mut handled = false;
            match event {
                WindowEvent::Resized { width, .. } => self.width = width,
                WindowEvent::ImePreedit(preedit) => {
                    // ime_selection is not called for an empty composition.
                    self.marked = std::mem::take(&mut self.next_marked);
                    self.preedit = preedit;
                }
                WindowEvent::ImeCommit(value) => {
                    (self.preedit, self.marked) = (String::new(), 0..0);
                    self.insert(&value);
                }
                WindowEvent::Key {
                    code,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    let held = [
                        (modifiers.control, "Control "),
                        (modifiers.alt, "Alt "),
                        (modifiers.shift, "Shift "),
                        (modifiers.meta, "Meta "),
                    ];
                    let held: String = held.iter().filter_map(|k| k.0.then_some(k.1)).collect();
                    let value = self.value.as_deref().unwrap_or("no text");
                    self.key = format!("{held}{code}: {value}");
                    // The input method edits the composition itself.
                    handled = self.preedit.is_empty() && self.key_down(code);
                }
                WindowEvent::Pointer {
                    x,
                    y,
                    kind: PointerKind::Down(button),
                    ..
                } => {
                    self.button = Some(button);
                    let [left, top, w, h] = self.line();
                    let (x, y) = (x as i32, y as i32);
                    let inside = x >= left && x < left + w && y >= top && y < top + h;
                    if button == 0 && inside && self.preedit.is_empty() {
                        self.caret = offset_at(&self.text, x - left - 8, self.spec.size);
                        self.selected = match self.clicks {
                            1 => 0..0,
                            2 => word_at(&self.text, self.caret),
                            _ => 0..self.text.len(),
                        };
                    }
                }
                _ => return false,
            }
            if let Some(redraw) = &self.redraw {
                redraw.request();
            }
            handled
        }
        fn title(&self) -> &str {
            "Onbit editor"
        }
        fn size(&self) -> (i32, i32) {
            (560, 200)
        }
        fn value(&self, _: &str) -> &str {
            &self.name
        }
        fn edit(&mut self, _: &str, value: String) {
            self.name = value;
        }
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.panel([0, 0, self.width, 200], Fill::Card, 0);
            let title = if self.spec.raw {
                "Keys as pressed"
            } else {
                "Editor"
            };
            ui.text([24, 20, self.width - 48, 24], title, Style::Heading);
            let line = self.line();
            if self.spec.raw {
                // No input method on the picture. The field below keeps it.
                ui.raw_keyboard();
                ui.native_surface(line, "screen");
                ui.focusable_surface("screen");
                let field = [24, 168, self.width - 48, 28];
                ui.field(field, "Type here to compose", "name", false);
            } else {
                let marked = self.marked.clone();
                let selected = self.selected.clone();
                let size = self.spec.size;
                draw_line(
                    &mut ui,
                    line,
                    &self.text,
                    self.caret,
                    &self.preedit,
                    marked,
                    selected,
                    size,
                );
                if self.spec.show_area
                    && let Some(area) = self.ime_cursor_area()
                {
                    draw_area(&mut ui, area);
                }
            }
            let status = [24, 112, self.width - 48, 24];
            ui.text(status, format!("Key: {}", self.key), Style::Body);
            let status = [24, 140, 150, 24];
            ui.text(status, format!("Clicks: {}", self.clicks), Style::Body);
            // 0 left, 1 middle, 2 right, then the side buttons.
            let button = self.button.map_or("none".into(), |b| b.to_string());
            let status = [180, 140, self.width - 204, 24];
            ui.text(status, format!("Button: {button}"), Style::Body);
            ui
        }
    }
    Some(Box::new(EditorWindow {
        spec: *event.get::<Editor>()?,
        width: 560,
        text: "Type here".into(),
        caret: 9,
        selected: 0..0,
        preedit: String::new(),
        marked: 0..0,
        next_marked: 0..0,
        value: None,
        key: "none".into(),
        clicks: 0,
        button: None,
        redraw: None,
        // Keys show without a press first.
        focus: event
            .get::<Editor>()?
            .raw
            .then(|| FocusRequest::new("screen")),
        name: String::new(),
    }))
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.text_input" => &["Large text", "Hide caret area", "Raw keyboard"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(window: &dyn Application) -> Vec<String> {
        window.render().items.into_iter().map(|i| i.text).collect()
    }

    #[test]
    fn the_editor_composes_at_the_caret_and_selects_by_click_count() {
        let spec = Editor {
            size: 17,
            show_area: true,
            raw: false,
        };
        let mut window = editor_window(&Action::message(spec)).unwrap();
        let start = window.ime_cursor_area().unwrap();
        window.ime_selection(1..4);
        window.window_event(WindowEvent::ImePreedit(" 한글".into()));
        let composing = window.ime_cursor_area().unwrap();
        // " " and "한" come before the selected clause.
        assert!(composing[0] > start[0] && composing[2] > start[2]);
        assert!(text_of(&*window).contains(&"Type here 한글".into()));

        window.window_event(WindowEvent::ImePreedit(String::new()));
        window.window_event(WindowEvent::ImeCommit(" 글".into()));
        assert!(text_of(&*window).contains(&"Type here 글".into()));

        let key = |code| WindowEvent::Key {
            code,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                control: true,
                ..Modifiers::default()
            },
        };
        window.key_value(Some("c"));
        assert!(!window.window_event(key("KeyC")));
        assert!(text_of(&*window).contains(&"Key: Control KeyC: c".into()));
        window.key_value(None);
        assert!(window.window_event(key("Backspace")));
        assert!(text_of(&*window).contains(&"Type here ".into()));

        window.click_count(2);
        window.window_event(WindowEvent::Pointer {
            x: 33.,
            y: 70.,
            kind: PointerKind::Down(0),
            modifiers: Modifiers::default(),
        });
        window.window_event(WindowEvent::ImeCommit("Read".into()));
        assert!(text_of(&*window).contains(&"Read here ".into()));

        for button in [2, 3, 4] {
            window.window_event(WindowEvent::Pointer {
                x: 33.,
                y: 70.,
                kind: PointerKind::Down(button),
                modifiers: Modifiers::default(),
            });
            assert!(text_of(&*window).contains(&format!("Button: {button}")));
        }
        // Only the left button moves the caret.
        assert!(text_of(&*window).contains(&"Read here ".into()));
    }

    #[test]
    fn the_raw_editor_shows_keys_beside_a_text_field() {
        let spec = Editor {
            size: 17,
            show_area: true,
            raw: true,
        };
        let mut window = editor_window(&Action::message(spec)).unwrap();
        let ui = window.render();
        assert!(ui.raw_keyboard);
        assert!(ui.focus_target("screen").is_some() && ui.focus_target("name").is_some());
        assert_eq!(
            window.take_focus_request(),
            Some(FocusRequest::new("screen"))
        );
        window.key_value(Some("g"));
        window.window_event(WindowEvent::Key {
            code: "KeyG",
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        });
        assert!(text_of(&*window).contains(&"Key: KeyG: g".into()));
        window.edit("name", "한글".into());
        assert_eq!(window.value("name"), "한글");
    }

    #[test]
    fn words_end_at_spaces_and_character_boundaries() {
        assert_eq!(word_at("한글 입력", 3), 0..6);
        assert_eq!(word_at("한글 입력", 6), 6..7);
        assert_eq!(word_at("한글 입력", 13), 7..13);
        assert_eq!(word_at("", 0), 0..0);
    }
}
