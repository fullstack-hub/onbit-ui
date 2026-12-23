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
            let base = ui.items.len();
            let (gestures, cursors) = (ui.gestures.len(), ui.cursors.len());
            let drags = ui.drag_regions.len();
            ui.scrolls
                .extend(preview.scrolls.into_iter().map(|mut area| {
                    let moved =
                        |range: std::ops::Range<usize>, by: usize| range.start + by..range.end + by;
                    area.rect[0] += 302;
                    area.rect[1] += 183;
                    area.items = moved(area.items, base);
                    area.gestures = moved(area.gestures, gestures);
                    area.cursors = moved(area.cursors, cursors);
                    // The preview does not take over drag regions.
                    area.drag_regions = drags..drags;
                    area
                }));
            ui.slides
                .extend(preview.slides.into_iter().map(|mut slide| {
                    slide.item += base;
                    slide
                }));
            ui.cursors
                .extend(preview.cursors.into_iter().map(|mut region| {
                    region.above += base;
                    region.rect[0] += 302;
                    region.rect[1] += 183;
                    region
                }));
            ui.items.extend(preview.items.into_iter().map(|mut item| {
                // Native trees retain their own selection and expansion state.
                // Only reset their identity when the demo starts over.
                if matches!(item.kind, Kind::Tree(_)) {
                    item.action = format!("{}-{}", item.action, self.tree_generation);
                    item.handler = item.handler.id(&item.action);
                }
                item.rect[0] += 302;
                item.rect[1] += 183;
                item
            }));
            ui.action_labels.extend(preview.action_labels);
            ui.surface_accessibility
                .extend(preview.surface_accessibility);
            ui.live_regions.extend(preview.live_regions);
            ui.typing_edits.extend(preview.typing_edits);
            ui.event_fields.extend(preview.event_fields);
            ui.focusable_surfaces.extend(preview.focusable_surfaces);
            ui.playback.extend(preview.playback);
            ui.gestures
                .extend(preview.gestures.into_iter().map(|g| match g {
                    Gesture::Wheel(prefix) => Gesture::WheelIn {
                        rect: [302, 183, 760, 248],
                        prefix,
                    },
                    Gesture::Rows {
                        key,
                        label,
                        mut rect,
                        rows,
                        draggable,
                    } => {
                        rect[0] += 302;
                        rect[1] += 183;
                        Gesture::Rows {
                            key,
                            label,
                            rect,
                            rows,
                            draggable,
                        }
                    }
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
            Command::Rust.action(),
            active(self.tab == CodeTab::Properties),
        );
        ui.button(
            [394, 475, 126, 33],
            "Full source",
            Command::Full.action(),
            active(self.tab == CodeTab::Full),
        );
        ui.button(
            [524, 475, 88, 33],
            "Theme",
            Command::Theme.action(),
            active(self.tab == CodeTab::Theme),
        );
        let settings = d.settings();
        // Three settings, or a long label, fit between the tabs and the copy
        // button only when each takes the width of its label.
        let long = settings.iter().any(|label| 40 + 8 * label.len() > 163);
        let width = |label: &str| match settings.len() {
            3 => 40 + 7 * label.len() as i32,
            _ if long => 40 + 8 * label.len() as i32,
            _ => 163,
        };
        let mut x = 961 - settings.iter().map(|l| width(l) + 5).sum::<i32>();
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
        let lines = self.lines();
        let max = lines.len().saturating_sub(LINES);
        let first = self.code_offset.min(max);
        ui.button(
            [972, 475, 120, 33],
            "Copy code",
            Command::Copy.action(),
            Button::Normal,
        );
        let panel = [272, 518, 820, 250];
        ui.panel(panel, Fill::SurfaceContainer, 13);
        ui.panel([324, 530, 1, 226], Fill::Line, 0);
        if lines.len() > LINES {
            let track = [1076, 530, 16, 226];
            let height = (track[3] * LINES as i32 / lines.len() as i32).max(24);
            let travel = track[3] - height;
            let top = track[1] + ((travel as usize * first + max / 2) / max) as i32;
            ui.panel([1080, top, 7, height], Fill::Line, 3);
            ui.gestures.push(Gesture::WheelIn {
                rect: panel,
                prefix: Command::CodeScroll.action(),
            });
            ui.gestures.push(Gesture::ScrollBar {
                track,
                thumb: [top, height],
                max: max as i32,
                prefix: Command::CodeSeek.action(),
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
                Style::Muted,
            );
            ui.text(
                [340, y, 738, 22],
                line,
                if n == 1 { Style::Accent } else { Style::Body },
            );
        }
        ui.apply_theme(self.theme());
        ui
    }
}
