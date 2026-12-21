use super::*;
impl Gallery {
    pub(super) fn lines(&self) -> Vec<(usize, String)> {
        let mut rows = vec![];
        for (i, line) in self.source().lines().enumerate() {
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
            "Naru UI    Overview",
            "@overview",
            active(self.overview_active),
        );
        ui.field([16, 64, 146, 34], "Search library", "@search", false);
        ui.button(
            [170, 64, 59, 34],
            if self.filter.is_empty() {
                "Find"
            } else {
                "Clear"
            },
            if self.filter.is_empty() {
                "@find"
            } else {
                "@clear"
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
                format!("go:{}", d.id),
                if !self.overview_active && i == self.index {
                    Button::ActiveRow
                } else {
                    Button::Row
                },
            );
        }

        if self.page > 0 {
            ui.button([14, 146, 75, 32], "Prev", "@back", Button::Normal);
        }
        ui.text(
            [105, 146, 61, 32],
            format!("{} / {pages}", self.page + 1),
            Style::Muted,
        );
        if self.page + 1 < pages {
            ui.button([154, 146, 75, 32], "Next", "@more", Button::Normal);
        }
        ui.panel([244, 0, 876, 64], Fill::Card, 0);

        ui.separator([243, 0, 1, 790]);
        ui.separator([244, 63, 876, 1]);
        ui.panel([263, 12, 143, 40], Fill::Sidebar, 10);
        ui.button([266, 15, 67, 34], "Light", "@light", active(!self.dark));
        ui.button([336, 15, 67, 34], "Dark", "@dark", active(self.dark));
        for (x, title, fill, k) in [
            (427, "Primary", Fill::Blue, "@primary"),
            (646, "Secondary", Fill::Secondary, "@secondary"),
        ] {
            ui.panel([x, 25, 14, 14], fill, 7);
            ui.text([x + 21, 15, 79, 34], title, Style::Body);
            ui.field(
                [x + 101, 15, 102, 34],
                &format!("#{:06X}", fill.rgb()),
                k,
                false,
            );
        }
        ui.button([871, 15, 93, 34], "Apply", "@apply", Button::Primary);
        ui.button([970, 15, 126, 34], "Defaults", "@defaults", Button::Plain);
        if self.overview_active {
            self.overview(&mut ui);
            ui.apply_theme(self.theme());
            return ui;
        }
        let d = self.demo();
        ui.text([274, 74, 536, 36], d.title, Style::Title);
        ui.text([275, 110, 575, 25], d.description, Style::Muted);
        ui.button([882, 85, 108, 32], "Previous", "@prev", Button::Normal);
        ui.button([998, 85, 94, 32], "Next", "@next", Button::Normal);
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
                    "Naru month grid"
                } else {
                    d.implementation()
                }
            ),
            Style::Muted,
        );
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
                format!("@variant:{i}"),
                active(self.option() == i),
            );
        }
        ui.button([1001, 151, 78, 30], "Reset", "@reset", Button::Plain);
        let preview = self.paint();
        let caption = self.text_alternative(&preview);
        if let Some(text) = caption.as_ref() {
            let label = if self.state.on("view.text") {
                "Show preview"
            } else {
                "Description"
            };
            ui.button([298, 426, 132, 30], label, "@describe", Button::Normal);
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
            ui.items.extend(preview.items.into_iter().map(|mut item| {
                item.rect[0] += 302;
                item.rect[1] += 183;
                item
            }));
            ui.action_labels.extend(preview.action_labels);
            ui.gestures
                .extend(preview.gestures.into_iter().map(|g| match g {
                    Gesture::Wheel(prefix) => Gesture::WheelIn {
                        rect: [302, 183, 760, 248],
                        prefix,
                    },
                    other => other,
                }));
        }
        let x = if ui.items.iter().any(|it| it.action == "@describe") {
            444
        } else {
            298
        };
        ui.text([x, 433, 1067 - x, 26], &self.state.status, Style::Accent);
        ui.button(
            [272, 475, 118, 33],
            "Properties",
            "@rust",
            active(self.tab == CodeTab::Properties),
        );
        ui.button(
            [394, 475, 126, 33],
            "Full source",
            "@full",
            active(self.tab == CodeTab::Full),
        );
        ui.button(
            [524, 475, 88, 33],
            "Theme",
            "@theme",
            active(self.tab == CodeTab::Theme),
        );
        let lines = self.lines();
        let max = lines.len().saturating_sub(LINES);
        let first = self.code_offset.min(max);
        ui.button([972, 475, 120, 33], "Copy code", "@copy", Button::Normal);
        let panel = [272, 518, 820, 250];
        ui.panel(panel, Fill::Rgb(0x111c2e), 13);
        ui.panel([324, 530, 1, 226], Fill::Rgb(0x35445c), 0);
        if lines.len() > LINES {
            let track = [1076, 530, 16, 226];
            let height = (track[3] * LINES as i32 / lines.len() as i32).max(24);
            let travel = track[3] - height;
            let top = track[1] + ((travel as usize * first + max / 2) / max) as i32;
            ui.panel([1080, top, 7, height], Fill::Rgb(0x8195b1), 3);
            ui.gestures.push(Gesture::WheelIn {
                rect: panel,
                prefix: "@code-scroll:".into(),
            });
            ui.gestures.push(Gesture::ScrollBar {
                track,
                thumb: [top, height],
                max: max as i32,
                prefix: "@code-seek:".into(),
            });
        }
        // Reuse the same native text slots as the first visible row changes.
        for j in 0..LINES {
            let (n, line) = lines
                .get(first + j)
                .map_or((0, ""), |(n, line)| (*n, line.as_str()));
            let y = 531 + 22 * j as i32;
            ui.text(
                [286, y, 34, 22],
                if n == 0 {
                    String::new()
                } else {
                    format!("{n:>3}")
                },
                Style::Ink(0x9fb2cd),
            );
            ui.text(
                [340, y, 738, 22],
                line,
                if n == 1 {
                    Style::Ink(0x89e4cf)
                } else {
                    Style::Code
                },
            );
        }
        ui.apply_theme(self.theme());
        ui
    }
}
