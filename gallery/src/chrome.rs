use super::*;
impl Gallery {
    pub(super) fn lines(&self) -> Vec<(usize, String)> {
        let mut rows = vec![];
        for (i, l) in self.source().lines().enumerate() {
            let mut text = String::new();
            let mut n = i + 1;
            let mut width = 0;
            for c in l.chars() {
                let w = if c.is_ascii() { 1 } else { 2 };
                if width + w > 80 {
                    rows.push((n, text));
                    text = "    ".into();
                    width = 4;
                    n = 0;
                }
                text.push(c);
                width += w;
            }
            rows.push((n, text));
        }
        rows
    }
    pub(super) fn compose(&self) -> Ui {
        let mut ui = Ui::default();
        let active = |yes| if yes { Button::Selected } else { Button::Plain };
        ui.panel([0, 0, 1120, 790], Fill::Canvas, 0);
        ui.panel([0, 0, 244, 790], Fill::Sidebar, 0);
        ui.panel([243, 0, 1, 790], Fill::Line, 0);
        ui.icon([20, 16, 28, 28], Icon::Stack, Style::Accent);
        ui.button(
            [53, 13, 178, 34],
            "Naru UI   /   Overview",
            "@overview",
            active(self.overview_active),
        );
        ui.field([16, 64, 155, 34], "Find a component", "@search", false);
        ui.button(
            [174, 64, 59, 34],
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
            format!("COMPONENTS    {}", list.len()),
            Style::Muted,
        );
        if list.is_empty() {
            ui.text([22, 155, 204, 30], "No matches", Style::Body);
        }
        for (j, &i) in list.iter().skip(self.page * PAGE).take(PAGE).enumerate() {
            let d = &catalog()[i];
            ui.button(
                [12, 143 + j as i32 * 41, 219, 36],
                d.title,
                format!("go:{}", d.id),
                if !self.overview_active && i == self.index {
                    Button::ActiveRow
                } else {
                    Button::Row
                },
            );
        }
        ui.panel([18, 727, 208, 1], Fill::Line, 0);
        if self.page > 0 {
            ui.button([14, 742, 75, 32], "Back", "@back", Button::Normal);
        }
        ui.text(
            [100, 742, 61, 32],
            format!("{} / {pages}", self.page + 1),
            Style::Muted,
        );
        if self.page + 1 < pages {
            ui.button([154, 742, 75, 32], "More", "@more", Button::Normal);
        }
        ui.panel([244, 0, 876, 64], Fill::Card, 0);
        ui.panel([244, 63, 876, 1], Fill::Line, 0);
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
        ui.items.extend(preview.items.into_iter().map(|mut item| {
            item.rect[0] += 302;
            item.rect[1] += 183;
            item
        }));
        ui.gestures.extend(preview.gestures);
        ui.text([298, 433, 769, 26], &self.state.status, Style::Accent);
        ui.button(
            [272, 475, 116, 33],
            "Rust source",
            "@rust",
            active(!self.theme_code),
        );
        ui.button(
            [392, 475, 88, 33],
            "Theme",
            "@theme",
            active(self.theme_code),
        );
        let lines = self.lines();
        let pages = lines.len().div_ceil(LINES).max(1);
        let page = self.code.min(pages - 1);
        ui.button([972, 475, 120, 33], "Copy code", "@copy", Button::Normal);
        ui.panel([272, 518, 820, 250], Fill::Rgb(0x152034), 13);
        // Keep the same native text slots while switching tabs and pages.
        for j in 0..LINES {
            let (n, line) = lines
                .get(page * LINES + j)
                .map_or((0, ""), |(n, line)| (*n, line.as_str()));
            let y = 531 + 22 * j as i32;
            ui.text(
                [289, y, 34, 22],
                if n == 0 {
                    String::new()
                } else {
                    format!("{n:>2}")
                },
                Style::Ink(0x90a5bf),
            );
            ui.text(
                [332, y, 746, 22],
                line,
                if n == 1 {
                    Style::Ink(0x89e4cf)
                } else {
                    Style::Code
                },
            );
        }
        if pages > 1 {
            if page > 0 {
                ui.button([714, 475, 74, 33], "Up", "@up", Button::Normal);
            }
            ui.text(
                [804, 475, 66, 33],
                format!("{} / {}", page + 1, pages),
                Style::Muted,
            );
            if page + 1 < pages {
                ui.button([867, 475, 78, 33], "Down", "@down", Button::Normal);
            }
        }
        ui.apply_theme(self.theme());
        ui
    }
}
