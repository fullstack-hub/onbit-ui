//! Reusable composites. Actions are strings supplied by the caller. No platform types.
use crate::{Button, Fill, State, Style, Ui};
pub type Rect = [i32; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Navigation {
    Tabs,
    Toolbar,
    Sidebar,
    Breadcrumb,
    Menu,
    Command,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Alert,
    Dialog,
    Sheet,
    Popover,
    HoverCard,
    Tooltip,
    Notification,
    Group,
    Empty,
    Bubble,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Avatar,
    Badge,
    Tag,
    Marker,
    Shortcut,
    Link,
    Attachment,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Spinner,
    Skeleton,
    Shimmer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Plain,
    Added,
    Removed,
    Keyword,
}
#[derive(Clone, Copy)]
pub struct Choice<'a> {
    pub label: &'a str,
    pub event: &'a str,
}
impl<'a> Choice<'a> {
    pub fn new(label: &'a str, event: &'a str) -> Self {
        Self { label, event }
    }
}
impl Ui {
    pub fn navigation(
        &mut self,
        [x, y, w, h]: Rect,
        kind: Navigation,
        entries: &[Choice<'_>],
        active: Option<usize>,
    ) {
        let vertical = matches!(
            kind,
            Navigation::Sidebar | Navigation::Menu | Navigation::Command
        );
        let n = entries.len() as i32;
        for (i, item) in entries.iter().enumerate() {
            let k = i as i32;
            let r = if vertical {
                [x, y + h * k / n, w, h * (k + 1) / n - h * k / n - 3]
            } else {
                [x + w * k / n, y, w * (k + 1) / n - w * k / n - 5, h]
            };
            if r[2] < 1 || r[3] < 1 {
                continue;
            }
            let style = match (vertical, Some(i) == active) {
                (true, true) => Button::ActiveRow,
                (true, false) => Button::Row,
                (false, true) => Button::Selected,
                (false, false) if kind == Navigation::Toolbar => Button::Normal,
                _ => Button::Plain,
            };
            if item.event.is_empty() {
                self.text(r, item.label, Style::Muted)
            } else {
                self.button(r, item.label, item.event, style)
            }
        }
    }
    pub fn token(&mut self, [x, y, w, h]: Rect, kind: Token, text: &str, event: &str) {
        let r = [x, y, w, h];
        let fill = match kind {
            Token::Badge | Token::Marker => Fill::Blue,
            Token::Avatar | Token::Tag => Fill::Tint,
            _ => Fill::Sidebar,
        };
        if kind != Token::Link {
            self.panel(r, fill, if kind == Token::Avatar { h / 2 } else { 6 });
        }
        if event.is_empty() {
            self.text(
                [x + 8, y, (w - 12).max(1), h],
                text,
                match kind {
                    Token::Badge | Token::Marker => Style::White,
                    Token::Shortcut => Style::Mono,
                    _ => Style::Body,
                },
            )
        } else {
            self.button(r, text, event, Button::Plain)
        }
    }
    pub fn surface(
        &mut self,
        [x, y, w, h]: Rect,
        kind: Surface,
        title: &str,
        body: &str,
        choices: &[Choice<'_>],
    ) {
        let fill = match kind {
            Surface::Tooltip => Fill::Dark,
            Surface::Alert | Surface::Notification | Surface::Bubble => Fill::Tint,
            _ => Fill::Card,
        };
        self.panel([x, y, w, h], fill, 10);
        self.text(
            [x + 16, y + 10, w - 32, 26],
            title,
            if kind == Surface::Tooltip {
                Style::White
            } else {
                Style::Heading
            },
        );
        self.text(
            [
                x + 16,
                y + 38,
                w - 32,
                (h - if choices.is_empty() { 45 } else { 92 }).max(1),
            ],
            body,
            if kind == Surface::Tooltip {
                Style::White
            } else {
                Style::Body
            },
        );
        if !choices.is_empty() {
            self.navigation(
                [x + 14, y + h - 46, w - 28, 34],
                Navigation::Toolbar,
                choices,
                None,
            )
        }
    }
    pub fn disclosure(&mut self, r: Rect, label: &str, event: &str, expanded: bool) {
        self.button(
            r,
            format!("{}  {label}", if expanded { "−" } else { "+" }),
            event,
            if expanded {
                Button::ActiveRow
            } else {
                Button::Row
            },
        )
    }
    pub fn accordion(
        &mut self,
        [x, y, w, h]: Rect,
        entries: &[Choice<'_>],
        selected: Option<usize>,
        description: &str,
    ) {
        let mut top = y;
        for (i, c) in entries.iter().enumerate() {
            let open = Some(i) == selected;
            self.disclosure([x, top, w, 34], c.label, c.event, open);
            top += 36;
            if open {
                let space = (h - entries.len() as i32 * 36).max(1);
                self.text([x + 12, top, w - 24, space], description, Style::Muted);
                top += space;
            }
        }
    }
    pub fn description_list(&mut self, [x, y, w, h]: Rect, rows: &[(&str, &str)]) {
        let stride = h / (rows.len() as i32).max(1);
        for (i, (key, val)) in rows.iter().enumerate() {
            let top = y + i as i32 * stride;
            self.text([x, top, w / 3, stride], *key, Style::Muted);
            self.text([x + w / 3, top, w - w / 3, stride], *val, Style::Body);
            self.separator([x, top + stride - 1, w, 1]);
        }
    }
    pub fn separator(&mut self, r: Rect) {
        self.panel(r, Fill::Line, 0)
    }
    pub fn status_bar(&mut self, [x, y, w, h]: Rect, message: &str, detail: &str) {
        self.panel([x, y, w, h], Fill::Sidebar, 0);
        self.text([x + 10, y, w * 2 / 3 - 10, h], message, Style::Body);
        self.text([x + w * 2 / 3, y, w / 3 - 10, h], detail, Style::Muted)
    }
    pub fn activity(&mut self, [x, y, w, h]: Rect, kind: Activity, phase: usize) {
        match kind {
            Activity::Spinner => {
                for (i, (dx, dy)) in [
                    (0, -10),
                    (7, -7),
                    (10, 0),
                    (7, 7),
                    (0, 10),
                    (-7, 7),
                    (-10, 0),
                    (-7, -7),
                ]
                .into_iter()
                .enumerate()
                {
                    self.panel(
                        [x + w / 2 + dx - 3, y + h / 2 + dy - 3, 6, 6],
                        if i == phase % 8 {
                            Fill::Blue
                        } else {
                            Fill::Line
                        },
                        3,
                    );
                }
            }
            _ => {
                self.panel([x, y, w, h], Fill::Line, 6);
                if kind == Activity::Shimmer {
                    let wide = (w / 5).max(1);
                    self.panel(
                        [x + (w - wide) * (phase % 12) as i32 / 11, y, wide, h],
                        Fill::Card,
                        5,
                    );
                }
            }
        }
    }
    pub fn code_lines(&mut self, [x, y, w, h]: Rect, rows: &[(Line, &str)]) {
        let step = (h / rows.len().max(1) as i32).max(1);
        for (i, (kind, line)) in rows.iter().enumerate() {
            let (sign, style) = match kind {
                Line::Added => ("+", Style::Green),
                Line::Removed => ("-", Style::Red),
                Line::Keyword => (" ", Style::Accent),
                Line::Plain => (" ", Style::Mono),
            };
            self.text(
                [x, y + i as i32 * step, w, step],
                format!("{:>3} {sign} {line}", i + 1),
                style,
            );
        }
    }
    pub fn carousel(
        &mut self,
        [x, y, w, h]: Rect,
        titles: &[&str],
        index: usize,
        previous: &str,
        next: &str,
    ) {
        if titles.is_empty() {
            return;
        }
        let i = index % titles.len();
        self.button([x, y, 72, h], "이전", previous, Button::Normal);
        self.text(
            [x + 90, y, w - 175, h],
            format!("{} / {}    {}", i + 1, titles.len(), titles[i]),
            Style::Heading,
        );
        self.button([x + w - 72, y, 72, h], "다음", next, Button::Normal)
    }
}
/// A small pixel canvas. Horizontal spans are merged into a single panel.
#[derive(Clone)]
pub struct Canvas {
    width: usize,
    height: usize,
    cells: Vec<Option<Fill>>,
}
impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width > 0 && height > 0 && width <= 4096 && height <= 4096);
        Self {
            width,
            height,
            cells: vec![None; width * height],
        }
    }
    pub fn pixel(&mut self, x: i32, y: i32, fill: Fill) {
        if (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y) {
            self.cells[y as usize * self.width + x as usize] = Some(fill);
        }
    }
    pub fn line(&mut self, from: [i32; 2], to: [i32; 2], fill: Fill) {
        let [x, y] = from.map(|v| v.clamp(-8192, 8192));
        let [x2, y2] = to.map(|v| v.clamp(-8192, 8192));
        let (dx, dy) = (x2 - x, y2 - y);
        let n = dx.abs().max(dy.abs()).max(1);
        for i in 0..=n {
            self.pixel(x + dx * i / n, y + dy * i / n, fill)
        }
    }
    pub fn draw(&self, u: &mut Ui, [x, y, w, h]: Rect) {
        for (j, row) in self.cells.chunks_exact(self.width).enumerate() {
            let mut i = 0;
            while i < row.len() {
                let start = i;
                let c = row[i];
                while i < row.len() && row[i] == c {
                    i += 1
                }
                if let Some(fill) = c {
                    let xx = |a: usize| a as i32 * w / self.width as i32;
                    let yy = |a: usize| a as i32 * h / self.height as i32;
                    if xx(i) > xx(start) && yy(j + 1) > yy(j) {
                        u.panel(
                            [
                                x + xx(start),
                                y + yy(j),
                                xx(i) - xx(start),
                                yy(j + 1) - yy(j),
                            ],
                            fill,
                            0,
                        );
                    }
                }
            }
        }
    }
}
impl State {
    /// Bounded model log. Newlines separate entries.
    pub fn append_message(&mut self, key: &str, value: &str, limit: usize) {
        let mut rows: Vec<_> = self.get(key).lines().collect();
        rows.extend(value.lines());
        self.set(key, rows[rows.len().saturating_sub(limit)..].join("\n"));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_spans() {
        let mut c = Canvas::new(8, 3);
        c.line([-3, 1], [10, 1], Fill::Blue);
        let mut u = Ui::default();
        c.draw(&mut u, [0, 0, 80, 30]);
        assert_eq!(u.items.len(), 1);
        assert_eq!(u.items[0].rect, [0, 10, 80, 10]);
    }
    #[test]
    fn bounded_messages() {
        let mut s = State::default();
        s.append_message("log", "가\n나", 2);
        s.append_message("log", "다", 2);
        assert_eq!(s.get("log"), "나\n다");
    }
}
