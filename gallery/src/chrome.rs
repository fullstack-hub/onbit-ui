use super::*;
use crate::embed;
impl Gallery {
    pub(super) fn code_start(&self) -> usize {
        self.code_block * LINES
    }

    pub(super) fn lines(&self) -> Vec<(usize, String)> {
        let mut rows = vec![];
        for (i, line) in self.source().lines().enumerate() {
            // Each non-ASCII character uses at least two UTF-8 bytes and
            // counts as two columns here. Short lines always fit as-is.
            if line.len() <= 80 {
                rows.push((i + 1, line.to_owned()));
                continue;
            }
            let indent = (line.len() - line.trim_start().len() + 4).min(24);
            let mut rest = line;
            let mut number = i + 1;
            loop {
                let pad = if number == 0 { indent } else { 0 };
                let (mut width, mut limit, mut boundary) = (pad, rest.len(), 0);
                for (offset, c) in rest.char_indices() {
                    width += if c.is_ascii() { 1 } else { 2 };
                    if width > 80 {
                        limit = offset;
                        break;
                    }
                    if c == ' ' && width > indent {
                        boundary = offset + 1;
                    }
                }
                // Keep the unwrapped source intact for Copy. Only split a token
                // when it cannot fit on an otherwise empty continuation line.
                let split = if limit < rest.len() && boundary > 0 {
                    boundary
                } else {
                    limit
                };
                let (part, tail) = rest.split_at(split);
                rows.push((number, format!("{:pad$}{part}", "")));
                if tail.is_empty() {
                    break;
                }
                rest = tail;
                number = 0;
            }
        }
        rows
    }
    pub(super) fn compose(&self) -> Ui {
        let mut ui = Ui::default();
        let active = |yes| if yes { Button::Selected } else { Button::Plain };
        ui.panel([0, 0, 1120, 790], Fill::Canvas, 0);
        ui.panel([0, 0, 244, 790], Fill::Sidebar, 0);

        ui.icon([20, 16, 28, 28], Icon::Stack, Style::Accent);
        ui.button(
            [53, 13, 178, 34],
            "Onbit UI    Overview",
            Command::Overview.action(),
            active(self.overview_active),
        );
        ui.field([16, 64, 146, 34], "Search library", "@search", false)
            .action(Command::Find.action());
        ui.button(
            [170, 64, 59, 34],
            if self.filter.is_empty() {
                "Find"
            } else {
                "Clear"
            },
            if self.filter.is_empty() {
                Command::Find.action()
            } else {
                Command::Clear.action()
            },
            Button::Normal,
        );
        let list = self.filtered();
        let pages = list.len().div_ceil(PAGE).max(1);
        ui.text(
            [22, 107, 200, 28],
            format!("Components    {}", list.len()),
            Style::Muted,
        );
        ui.separator([16, 137, 212, 1]);
        if list.is_empty() {
            ui.text([22, 200, 204, 30], "No matches", Style::Body);
        }
        for (j, &i) in list.iter().skip(self.page * PAGE).take(PAGE).enumerate() {
            let d = &catalog()[i];
            ui.button(
                [12, 191 + j as i32 * 41, 220, 36],
                d.title,
                Command::Go(d.id).action(),
                if !self.overview_active && i == self.index {
                    Button::ActiveRow
                } else {
                    Button::Row
                },
            );
        }

        if self.page > 0 {
            ui.button(
                [14, 146, 75, 32],
                "Prev",
                Command::Back.action(),
                Button::Normal,
            );
        }
        ui.text(
            [105, 146, 61, 32],
            format!("{} / {pages}", self.page + 1),
            Style::Muted,
        );
        if self.page + 1 < pages {
            ui.button(
                [154, 146, 75, 32],
                "Next",
                Command::More.action(),
                Button::Normal,
            );
        }
        ui.separator([243, 0, 1, 790]);
        if let Some(editor) = &self.designer {
            editor.render(&mut ui);
            ui.apply_theme(self.theme());
            return ui;
        }
        ui.panel([244, 0, 876, 64], Fill::Card, 0);
        ui.separator([244, 63, 876, 1]);
        ui.panel([272, 12, 152, 40], Fill::Sidebar, 10);
        ui.button(
            [275, 15, 72, 34],
            "Light",
            Command::Light.action(),
            active(!self.dark),
        );
        ui.button(
            [349, 15, 72, 34],
            "Dark",
            Command::Dark.action(),
            active(self.dark),
        );
        let theme = self.theme();
        for (i, color) in [
            theme.primary(),
            theme.secondary(),
            theme.fill(Fill::Selected),
            theme.fill(Fill::Sidebar),
            theme.ink(Style::Body),
        ]
        .into_iter()
        .enumerate()
        {
            ui.panel([758 + i as i32 * 28, 22, 20, 20], Fill::Rgb(color), 10);
        }
        ui.button(
            [914, 14, 178, 36],
            "Theme builder",
            Command::Designer.action(),
            Button::Normal,
        );
        if self.overview_active {
            self.overview(&mut ui);
            ui.apply_theme(self.theme());
            return ui;
        }
        let d = self.demo();
        ui.text([274, 74, 536, 36], d.title, Style::Title);
        ui.text([275, 110, 575, 25], d.description, Style::Muted);
        ui.button(
            [882, 85, 108, 32],
            "Previous",
            Command::Prev.action(),
            Button::Normal,
        );
        ui.button(
            [998, 85, 94, 32],
            "Next",
            Command::Next.action(),
            Button::Normal,
        );
        ui.panel([272, 146, 820, 319], Fill::Line, 14);
        ui.panel([273, 147, 818, 317], Fill::Card, 13);
        let platform = match std::env::consts::OS {
            "macos" => "macOS",
            "windows" => "Windows",
            _ => "Linux",
        };
        ui.text(
            [298, 153, 326, 27],
            format!(
                "{platform}   /   {}",
                if d.id == "ui.calendar" && self.option() == 1 {
                    "Onbit month grid"
                } else {
                    d.implementation()
                }
            ),
            Style::Muted,
        );
        if d.id == "ui.carousel" {
            let ms = self.interval();
            ui.check(
                [562, 151, 115, 30],
                "Caption",
                Command::Caption.action(),
                !self.state.on("hide_caption"),
            );
            ui.text([684, 151, 84, 30], "Autoplay", Style::Muted);
            for (x, delta, label, name) in [
                (769, -1000, "−", "Decrease interval"),
                (888, 1000, "+", "Increase interval"),
            ] {
                let action = Command::Playback(delta).action();
                ui.label_action(action.key().to_owned(), name);
                ui.button([x, 151, 36, 30], label, action, Button::Normal);
            }
            ui.centered_text(
                [806, 151, 80, 30],
                if ms == 0 {
                    "Off".into()
                } else {
                    format!("{} s", ms / 1000)
                },
                Style::Body,
            );
            ui.button(
                [930, 151, 58, 30],
                "Off",
                Command::Playback(-60000).action(),
                active(ms == 0),
            );
        }
        let options = d.options();
        let w = if options.len() == 2 { 116 } else { 88 };
        if options.len() > 1 {
            let width = options.len() as i32 * w;
            ui.panel([984 - width, 149, width + 3, 34], Fill::Canvas, 9);
        }
        for (i, label) in options.iter().enumerate() {
            let x = 987 - (options.len() - i) as i32 * w;
            ui.button(
                [x, 151, w - 3, 30],
                *label,
                Command::Variant(i).action(),
                active(self.option() == i),
            );
        }
        ui.button(
            [1001, 151, 78, 30],
            "Reset",
            Command::Reset.action(),
            Button::Plain,
        );
        let preview = self.paint();
        let caption = self.text_alternative(&preview);
        if let Some(text) = caption.as_ref() {
            let label = if self.state.on("view.text") {
                "Show preview"
            } else {
                "Description"
            };
            ui.button(
                [298, 426, 132, 30],
                label,
                Command::Describe.action(),
                Button::Normal,
            );
            ui.label_action("@describe", format!("{label}. {}. {text}", d.title));
        }
        if let Some(text) = caption.filter(|_| self.state.on("view.text")) {
            ui.text([338, 238, 660, 40], d.title, Style::Heading);
            let mut line = String::new();
            let mut y = 284;
            for word in text.split_whitespace() {
                if line.len() + word.len() > 74 {
                    ui.text([338, y, 660, 30], std::mem::take(&mut line), Style::Body);
                    y += 31;
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
            }
            ui.text([338, y, 660, 30], line, Style::Body);
        } else {
            embed::embed(&mut ui, preview, self.tree_generation);
        }
        let x = if ui.items.iter().any(|it| it.action == "@describe") {
            444
        } else {
            298
        };
        ui.text([x, 433, 1067 - x, 26], &self.state.status, Style::Accent);
        ui.button(
            [272, 475, 104, 33],
            "Properties",
            Command::Rust.action(),
            active(self.tab == CodeTab::Properties),
        );
        ui.button(
            [378, 475, 100, 33],
            "Full source",
            Command::Full.action(),
            active(self.tab == CodeTab::Full),
        );
        ui.button(
            [480, 475, 68, 33],
            "Theme",
            Command::Theme.action(),
            active(self.tab == CodeTab::Theme),
        );
        let settings = d.settings();
        // Three settings, or a long label, fit between the tabs and the copy
        // button only when each takes the width of its label.
        let long = settings.iter().any(|label| 40 + 8 * label.len() > 163);
        let letters = settings.iter().map(|label| label.len() as i32).sum::<i32>();
        // Room around the label of each of three settings: the box and its gap.
        // 412 is what the tabs and the copy button leave for the settings.
        let room = ((412 - 7 * letters) / 3).clamp(30, 40);
        let width = |label: &str| match settings.len() {
            3 => room + 7 * label.len() as i32,
            _ if long => 40 + 8 * label.len() as i32,
            _ => 163,
        };
        let mut x = 977 - settings.iter().map(|l| width(l) + 5).sum::<i32>();
        for (index, label) in settings.iter().enumerate() {
            let w = width(label);
            ui.check(
                [x, 475, w, 33],
                *label,
                Command::Setting(index).action(),
                self.state.on(&format!("setting.{index}")),
            );
            x += w + 5;
        }
        ui.button(
            [988, 475, 104, 33],
            "Copy code",
            Command::Copy.action(),
            Button::Normal,
        );
        let panel = [272, 518, 820, 250];
        ui.panel(panel, Fill::SurfaceContainer, 13);
        ui.panel([324, 530, 1, 226], Fill::Line, 0);
        // Keep the complete scroll extent but mount only the visible block
        // and its neighbours. Crossing a line within a block needs no render.
        let page = self.code_page();
        ui.scroll_area(
            SOURCE_AREA,
            "gallery.source",
            ScrollAxes::Vertical,
            [0, page.height],
            |ui, _| ui.items.extend_from_slice(&page.labels),
        );
        ui.apply_theme(self.theme());
        ui
    }
}

// Only the current window of unthemed code labels is retained. The visible
// items are copied into the new UI before its theme is applied. In particular,
// neither the preview itself nor any control with an action is cached.
#[derive(PartialEq)]
struct SourceKey {
    demo: usize,
    tab: CodeTab,
    option: usize,
    settings: Vec<bool>,
    hide_caption: bool,
    interval: u32,
    theme: Option<Theme>,
    block: usize,
}

pub(super) struct CodePage {
    key: SourceKey,
    height: i32,
    labels: Vec<Item>,
}

impl Gallery {
    fn code_page(&self) -> std::rc::Rc<CodePage> {
        let key = SourceKey {
            demo: self.index,
            tab: self.tab,
            option: self.option(),
            settings: (0..self.demo().settings().len())
                .map(|i| self.state.on(&format!("setting.{i}")))
                .collect(),
            hide_caption: self.state.on("hide_caption"),
            interval: self.interval(),
            theme: (self.tab == CodeTab::Theme).then(|| self.theme()),
            block: self.code_block,
        };
        if let Some(page) = &*self.code_page.borrow()
            && page.key == key
        {
            return page.clone();
        }
        let lines = self.lines();
        let stride = CODE_LINE as i32;
        let start = self.code_start().min(lines.len().saturating_sub(LINES));
        let rows = start.saturating_sub(LINES)..(start + 2 * LINES).min(lines.len());
        let mut content = Ui::default();
        let [x, y, ..] = SOURCE_AREA;
        content.items.reserve(2 * rows.len());
        for row in rows.clone() {
            let (n, _) = &lines[row];
            let y = y + stride * row as i32;
            if *n > 0 {
                content.text([x + 14, y, 34, stride], format!("{n:>3}"), Style::Muted);
            }
        }
        controls::CodeBlock::new()
            .line_numbers(false)
            .show_rust_window(
                &mut content,
                [
                    x + 68,
                    y + stride * rows.start as i32,
                    738,
                    stride * rows.len() as i32,
                ],
                &lines,
                rows,
            );
        let page = std::rc::Rc::new(CodePage {
            key,
            height: stride * lines.len() as i32,
            labels: content.items,
        });
        self.code_page.replace(Some(page.clone()));
        page
    }
}
const SOURCE_AREA: [i32; 4] = [272, 531, 820, CODE_LINE as i32 * LINES as i32];

#[test]
fn source_cache_follows_the_visible_code_and_only_retains_one_page() {
    use std::rc::Rc;
    fn verify(g: &Gallery) {
        let first = g.code_page();
        let before = g.compose();
        assert!(Rc::ptr_eq(&first, &g.code_page()));
        let mut uncached = g.clone();
        uncached.code_page = Default::default();
        let after = uncached.compose();
        let area = |ui: &Ui| {
            ui.scrolls
                .iter()
                .find(|s| s.key == "gallery.source")
                .unwrap()
                .items
                .clone()
        };
        assert_eq!(before.items[area(&before)], after.items[area(&after)]);
        assert_eq!(first.height, g.lines().len() as i32 * CODE_LINE as i32);
    }
    let mut gallery = Gallery::open("ui.button");
    verify(&gallery);
    let page = Rc::downgrade(&gallery.code_page());
    gallery.dark = true;
    gallery.state.status = "Clicked".into();
    verify(&gallery);
    assert!(page.upgrade().is_some(), "the code uses semantic colors");
    gallery.state.set("setting.0", "1");
    verify(&gallery);
    assert!(page.upgrade().is_none());
    gallery.state.set("variant", "1");
    verify(&gallery);
    gallery.tab = CodeTab::Theme;
    verify(&gallery);
    gallery.dark = false;
    verify(&gallery);
    gallery.contrast = Contrast::High;
    verify(&gallery);
    gallery.dispatch(&Command::Go("ui.carousel").action());
    gallery.tab = CodeTab::Full;
    verify(&gallery);
    gallery.state.set("interval_ms", "3000");
    verify(&gallery);
    gallery.state.set("hide_caption", "1");
    verify(&gallery);
    gallery.code_block = 1;
    verify(&gallery);
}
