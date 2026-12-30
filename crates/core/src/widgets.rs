//! Reusable composites without platform types.
use crate::{Action, Button, Fill, Icon, Style, Ui, Variant};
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
#[derive(Clone)]
pub struct Choice<'a> {
    pub label: &'a str,
    pub action: Option<Action>,
}
impl<'a> Choice<'a> {
    pub fn new(label: &'a str, action: Action) -> Self {
        Self {
            label,
            action: Some(action),
        }
    }
    pub fn label(label: &'a str) -> Self {
        Self {
            label,
            action: None,
        }
    }
}
/// One image and its accessible title in a carousel.
pub struct CarouselSlide<'a> {
    pub title: &'a str,
    pub image: &'a crate::media::Raster,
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
            let r = if kind == Navigation::Breadcrumb {
                // Reserve a separate gutter for each separator, including
                // the two adjacent keyboard focus outlines.
                let gap = 28.min((w / n / 2).max(0));
                let usable = w - gap * (n - 1);
                let left = x + usable * k / n + gap * k;
                let width = usable * (k + 1) / n - usable * k / n;
                if k > 0 && gap >= 18 && h >= 14 {
                    self.icon(
                        [left - (gap + 12) / 2, y + (h - 12) / 2, 12, 12],
                        Icon::ChevronRight,
                        Style::Muted,
                    );
                }
                [left, y, width, h]
            } else if vertical {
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
            if item.action.is_none() {
                self.text(r, item.label, Style::Muted)
            } else {
                if self.variant != Variant::Default && Some(i) == active {
                    self.decoration(r, 7);
                    self.button(
                        r,
                        "",
                        item.action.clone().unwrap(),
                        if vertical { Button::Row } else { Button::Plain },
                    );
                    let ink = self.foreground(Style::Accent);
                    if vertical {
                        self.text([r[0] + 8, r[1], r[2] - 8, r[3]], item.label, ink);
                    } else {
                        self.centered_text(r, item.label, ink);
                    }
                } else {
                    self.button(r, item.label, item.action.clone().unwrap(), style)
                }
            }
        }
    }
    /// Render centered initials in an avatar.
    pub fn avatar(&mut self, rect: Rect, initials: &str) {
        self.token(rect, Token::Avatar, initials, None);
    }

    /// Keep the initials centered while changing the corner radius.
    pub fn avatar_rounded(&mut self, rect: Rect, initials: &str, radius: i32) {
        self.token_rounded(rect, Token::Avatar, initials, None, radius);
    }
    /// Cap a numeric badge (for example, 99+).
    pub fn count_badge(&mut self, rect: Rect, value: u32, max: u32) {
        let value = if value > max {
            format!("{max}+")
        } else {
            value.to_string()
        };
        self.badge(rect, &value);
    }

    /// Render a high-contrast count or status badge.
    pub fn badge(&mut self, rect: Rect, text: &str) {
        self.token(rect, Token::Badge, text, None);
    }

    /// Render a content-sized tag. An action adds a remove icon and makes it clickable.
    pub fn tag(&mut self, [x, y, max_width, h]: Rect, text: &str, remove: Option<Action>) {
        let cells = unicode_width::UnicodeWidthStr::width(text) as i32;
        let width =
            (cells.saturating_mul(8) + if remove.is_some() { 40 } else { 20 }).min(max_width);
        if width < 16 || h < 16 {
            return;
        }
        let rect = [x, y, width, h];
        if self.variant == Variant::Default {
            self.panel(rect, Fill::Tint, h.min(width) / 2);
        } else {
            self.decoration(rect, h.min(width) / 2);
        }
        let label_width = width - if remove.is_some() { 20 } else { 0 };
        if let Some(action) = remove {
            let action = if action.key().is_empty() {
                action.id(format!("tag:{x}:{y}"))
            } else {
                action
            };
            self.label_action(action.key(), format!("Remove {text}"));
            self.button(rect, "", action, Button::Plain);
            let side = (h - 12).clamp(1, 14);
            self.icon(
                [x + width - side - 9, y + (h - side) / 2, side, side],
                Icon::Close,
                self.foreground(Style::Body),
            );
        }
        self.centered_text(
            [x, y, label_width.max(1), h],
            text,
            self.foreground(Style::Body),
        );
    }

    pub fn token(&mut self, rect: Rect, kind: Token, text: &str, action: Option<Action>) {
        self.token_rounded(rect, kind, text, action, rect[2].min(rect[3]) / 2);
    }
    fn token_rounded(
        &mut self,
        [x, y, w, h]: Rect,
        kind: Token,
        text: &str,
        action: Option<Action>,
        radius: i32,
    ) {
        let radius = radius.clamp(0, (h.min(w) / 2).max(0));
        if w < 16 || h < 16 {
            return;
        }
        let r = [x, y, w, h];
        if kind == Token::Badge {
            match self.variant {
                Variant::Default => self.panel(r, Fill::Blue, (h.min(w) / 4).max(2)),
                Variant::Filled => self.panel(r, Fill::Blue, h.min(w) / 2),
                Variant::Soft => self.panel(r, Fill::Selected, h.min(w) / 2),
                Variant::Outline => {
                    self.panel(r, Fill::Blue, h.min(w) / 2);
                    if w > 2 && h > 2 {
                        self.panel(
                            [x + 1, y + 1, w - 2, h - 2],
                            Fill::Tint,
                            (h.min(w) / 2 - 1).max(0),
                        );
                    }
                }
            }
        } else if self.variant != Variant::Default {
            self.decoration(
                r,
                match kind {
                    Token::Avatar | Token::Badge | Token::Tag => radius,
                    _ => 7,
                },
            );
        } else {
            match kind {
                Token::Avatar => self.panel(r, Fill::Avatar, radius),
                Token::Badge => self.panel(r, Fill::Tint, h.min(w) / 2),
                Token::Tag => self.panel(r, Fill::Sidebar, h.min(w) / 2),
                Token::Shortcut | Token::Attachment => {
                    self.panel(r, Fill::Line, 7);
                    self.panel([x + 1, y + 1, w - 2, h - 2], Fill::Card, 6);
                }
                Token::Marker | Token::Link => {}
            }
        }
        if let Some(action) = action {
            // Text and icons overlay a single focusable native button.
            let hit = if kind == Token::Shortcut || kind == Token::Attachment {
                [x + 1, y + 1, w - 2, h - 2]
            } else {
                r
            };
            self.button(hit, "", action, Button::Plain);
        }
        if matches!(kind, Token::Avatar | Token::Badge) {
            let style = match (kind, self.variant) {
                (Token::Avatar, Variant::Default) => Style::OnAvatar,
                (_, Variant::Soft) => Style::OnSelected,
                (_, Variant::Filled) | (Token::Badge, Variant::Default) => Style::OnPrimary,
                (Token::Badge, _) => Style::Body,
                _ if w < 48 => Style::Body,
                _ => Style::Heading,
            };
            self.centered_text(r, text, style);
            return;
        }
        let side = (h - 8).min(16);
        let center_y = y + (h - side) / 2;
        let icon = match kind {
            Token::Link => Some((Icon::OpenExternal, Style::Accent)),
            Token::Attachment => Some((Icon::Document, Style::Muted)),
            _ => None,
        };
        let mut inset = 9;
        if let Some((icon, style)) = icon
            && w >= 40
        {
            self.icon([x + 9, center_y, side, side], icon, self.foreground(style));
            inset = 15 + side;
        }
        if kind == Token::Marker && w >= 32 {
            self.panel([x + 8, y + (h - 8) / 2, 8, 8], Fill::Green, 4);
            inset = 23;
        }
        if kind == Token::Shortcut {
            let cells = unicode_width::UnicodeWidthStr::width(text).min(w as usize) as i32;
            let label_width = 8 * cells;
            inset = ((w - label_width) / 2).max(3);
        }
        if w > inset + 4 {
            self.text(
                [x + inset, y, w - inset - 4, h],
                text,
                self.foreground(match kind {
                    Token::Link => Style::Accent,
                    Token::Shortcut => Style::Mono,
                    _ => Style::Body,
                }),
            );
        }
    }

    /// Compose a styled surface within the given rectangle.
    pub fn surface(
        &mut self,
        [x, y, w, h]: Rect,
        kind: Surface,
        title: &str,
        body: &str,
        choices: &[Choice<'_>],
    ) {
        if w < 60 || h < 32 {
            return;
        }
        let (fill, rim, radius) = match kind {
            Surface::Tooltip => (Fill::Dark, Fill::Dark, 8),
            Surface::Alert => (Fill::Tint, Fill::Tint, 12),
            Surface::Notification => (Fill::Card, Fill::Line, 12),
            Surface::Bubble => (Fill::Tint, Fill::Tint, 17),
            Surface::Popover => (Fill::Card, Fill::Line, 10),
            Surface::Sheet | Surface::Dialog => (Fill::Card, Fill::Line, 16),
            Surface::HoverCard | Surface::Group => (Fill::Card, Fill::Line, 12),
            Surface::Empty => (Fill::Sidebar, Fill::Sidebar, 14),
        };
        if self.variant != Variant::Default {
            self.decoration([x, y, w, h], radius);
        } else {
            // A surface that floats over a page hides it from the pointer.
            if matches!(
                kind,
                Surface::Popover
                    | Surface::Sheet
                    | Surface::Dialog
                    | Surface::Notification
                    | Surface::HoverCard
            ) {
                self.blocking_panel([x, y, w, h], rim, radius);
            } else {
                self.panel([x, y, w, h], rim, radius);
            }
            if fill != rim {
                self.panel([x + 1, y + 1, w - 2, h - 2], fill, radius - 1);
            }
        }
        if kind == Surface::Alert {
            self.panel([x + 3, y + 12, 3, h - 24], Fill::Amber, 1);
        } else if kind == Surface::Sheet {
            self.panel([x + (w - 38) / 2, y + 8, 38, 4], Fill::Line, 2);
        }
        let icon = match kind {
            Surface::Alert => Some((Icon::Info, Style::Accent)),
            Surface::Dialog => Some((Icon::Trash, Style::Red)),
            Surface::Sheet => Some((Icon::Archive, Style::Accent)),
            Surface::Popover => Some((Icon::Sort, Style::Muted)),
            Surface::HoverCard => Some((Icon::PersonFilled, Style::Accent)),
            Surface::Notification => Some((Icon::CheckCircleFilled, Style::Green)),
            Surface::Group => Some((Icon::Settings, Style::Muted)),
            Surface::Empty => Some((Icon::Tray, Style::Accent)),
            Surface::Tooltip | Surface::Bubble => None,
        };
        let inset = if kind == Surface::Tooltip { 12 } else { 16 };
        let header_y = if kind == Surface::Sheet { 20 } else { 9 };
        let title_h = 27.min(h - header_y);
        let mut text_x = inset;
        if let Some((symbol, style)) = icon
            && w >= 144
        {
            let size = if kind == Surface::Empty || kind == Surface::HoverCard {
                30
            } else {
                21
            };
            if h >= header_y + size {
                self.icon(
                    [x + inset, y + header_y + 1, size, size],
                    symbol,
                    self.foreground(style),
                );
                text_x += size + 10;
            }
        }
        let text_w = w - text_x - inset;
        self.text(
            [x + text_x, y + header_y, text_w, title_h],
            title,
            self.foreground(match kind {
                Surface::Tooltip if self.variant == Variant::Default => Style::White,
                Surface::Bubble => Style::Accent,
                _ => Style::Heading,
            }),
        );
        let has_actions = !choices.is_empty() && h >= 92 && w >= 94;
        let body_y = header_y + title_h;
        let body_h = h - body_y - if has_actions { 51 } else { 8 };
        if body_h > 0 {
            self.text(
                [x + text_x, y + body_y, text_w, body_h.min(58)],
                body,
                if self.variant == Variant::Filled {
                    Style::OnPrimary
                } else if kind == Surface::Tooltip && self.variant == Variant::Default {
                    Style::NightMuted
                } else if kind == Surface::Bubble {
                    Style::Body
                } else {
                    Style::Muted
                },
            );
        }
        if has_actions {
            if self.variant != Variant::Filled
                && matches!(kind, Surface::Dialog | Surface::Sheet | Surface::Popover)
            {
                self.separator([x + inset, y + h - 48, w - 2 * inset, 1]);
            }
            let advance = ((w - 2 * inset) / choices.len() as i32).min(116);
            if advance < 34 {
                return;
            }
            let actions_x = x + w - inset - advance * choices.len() as i32;
            for (i, choice) in choices.iter().enumerate() {
                let style = if self.variant == Variant::Filled && kind != Surface::Dialog {
                    Button::Normal
                } else if i + 1 == choices.len() {
                    if kind == Surface::Dialog {
                        Button::Danger
                    } else {
                        Button::Primary
                    }
                } else {
                    Button::Normal
                };
                let rect = [
                    actions_x + i as i32 * advance + 3,
                    y + h - 43,
                    advance - 6,
                    32,
                ];
                if self.variant == Variant::Filled {
                    self.panel(rect, Fill::Card, 7);
                }
                if let Some(action) = &choice.action {
                    self.button(rect, choice.label, action.clone(), style);
                }
            }
        }
    }
    pub fn disclosure(&mut self, r: Rect, label: &str, action: Action, expanded: bool) {
        self.button(
            r,
            label,
            action,
            if expanded {
                Button::ActiveRow
            } else {
                Button::Row
            },
        );
        let [x, y, w, h] = r;
        if w >= 40 && h >= 16 {
            self.icon(
                [x + w - 26, y + (h - 14) / 2, 14, 14],
                if expanded {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                if expanded {
                    Style::Accent
                } else {
                    Style::Muted
                },
            );
        }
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
            if i > 0 {
                self.separator([x + 8, top - 1, w - 16, 1]);
            }
            if let Some(action) = &c.action {
                self.disclosure([x, top, w, 34], c.label, action.clone(), open);
            }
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
        self.activity_with_color([x, y, w, h], kind, phase, Fill::Blue)
    }
    pub fn activity_with_color(
        &mut self,
        [x, y, w, h]: Rect,
        kind: Activity,
        phase: usize,
        accent: Fill,
    ) {
        match kind {
            Activity::Spinner => {
                let side = w.min(h);
                if side < 2 {
                    return;
                }
                if side < 10 {
                    let dot = side / 2;
                    self.panel(
                        [x + w / 2 - dot, y + h / 2 - dot, 2 * dot, 2 * dot],
                        accent,
                        dot,
                    );
                    return;
                }
                let radius = (side.clamp(10, 80) * 3 / 10).max(4);
                let trail = (radius / 5).max(1);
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
                    let active = i == phase % 8;
                    let dot = if active && radius >= 6 {
                        trail + 1
                    } else {
                        trail
                    };
                    self.panel(
                        [
                            x + w / 2 + dx * radius / 10 - dot,
                            y + h / 2 + dy * radius / 10 - dot,
                            2 * dot,
                            2 * dot,
                        ],
                        if active { accent } else { Fill::Outline },
                        dot,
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
    pub fn code_lines(&mut self, rect: Rect, rows: &[(Line, &str)]) {
        self.code_lines_with(rect, rows, Some(1), true)
    }
    pub fn code_lines_with(
        &mut self,
        [x, y, w, h]: Rect,
        rows: &[(Line, &str)],
        first: Option<usize>,
        marks: bool,
    ) {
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
                {
                    let mut text = first
                        .map(|n| format!("{:>3} ", n.saturating_add(i)))
                        .unwrap_or_default();
                    if marks {
                        text.push_str(sign);
                        text.push(' ');
                    }
                    text.push_str(line);
                    text
                },
                style,
            );
        }
    }
    /// Render a slide, its position and previous/next controls.
    pub fn carousel(
        &mut self,
        rect: Rect,
        slides: &[CarouselSlide<'_>],
        index: usize,
        previous: Action,
        next: Action,
    ) {
        crate::Carousel::new().show(self, rect, slides, index, previous, next);
    }
}
// Repainting the surrounding controls often leaves the same chart in place.
// Keep at most one modestly sized stroke per UI thread, never its position.
struct Stroke {
    points: Box<[[f32; 2]]>,
    visits: usize,
    radius: f32,
    image: crate::media::Raster,
}
thread_local! {
    static LAST_STROKE: std::cell::RefCell<Option<Stroke>> = const { std::cell::RefCell::new(None) };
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
    /// Draw an antialiased polyline in local logical coordinates, with round
    /// caps and joins. Only allocate one image, regardless of segment count.
    pub fn stroke(ui: &mut Ui, rect: Rect, points: &[[f32; 2]], width: f32, fill: Fill) {
        let [_, _, w, h] = rect;
        if !(1..=2048).contains(&w)
            || !(1..=2048).contains(&h)
            || !width.is_finite()
            || width <= 0.
            || points.len() < 2
        {
            return;
        }
        let (cols, rows) = (2 * w, 2 * h);
        // In a 2x raster the radius in pixels equals the logical diameter.
        let radius = width.min(4096.);
        let bytes = (cols * rows * 4) as usize;
        let cacheable = bytes <= 4 * 1024 * 1024 && points.len() <= 8192;
        let previous = if cacheable {
            LAST_STROKE.with_borrow(|last| {
                let last = last.as_ref()?;
                (last.radius == radius
                    && last.image.dimensions() == (cols as usize, rows as usize)
                    && last.image.tint.map(|t| t.0) == Some(fill)
                    && points.starts_with(&last.points))
                .then(|| (last.points.len(), last.visits, last.image.clone()))
            })
        } else {
            None
        };
        let (mut pixels, start, mut visits) = match previous {
            Some((n, _, image)) if n == points.len() => {
                ui.raster_image(rect, &image);
                return;
            }
            // Round caps and joins take maximum coverage. Extending the path
            // can only increase it. For a sparse path, prefer replay over
            // copying a full raster for fewer than one test per eight pixels.
            Some((n, visits, image)) if visits >= bytes / 32 => {
                (image.rgba().to_vec(), n - 1, visits)
            }
            _ => (vec![0; bytes], 0, 0usize),
        };
        let rgb = fill.rgb();
        let [_, r, g, b] = rgb.to_be_bytes();
        let pad = radius + 1.;
        let solid = (radius - 0.5).max(0.).powi(2);
        let clear = (radius + 0.5).powi(2);
        for pair in points[start..].windows(2) {
            if !pair.iter().flatten().all(|v| v.is_finite()) {
                continue;
            }
            let [x, y] = pair[0].map(|v| 2. * v);
            let [end_x, end_y] = pair[1].map(|v| 2. * v);
            let (dx, dy) = (end_x - x, end_y - y);
            let len2 = (dx * dx + dy * dy).max(f32::EPSILON);
            // Sample at pixel centers. Half a pixel of antialiasing is
            // already covered by rounding the two edges outwards.
            // At very large positions, keep the extra pixel for rounding.
            let extent = x.abs().max(y.abs()).max(end_x.abs()).max(end_y.abs());
            let edge = if extent <= 2048. { radius } else { pad };
            let left = ((x.min(end_x) - edge).floor() as i32).max(0);
            let right = ((x.max(end_x) + edge).ceil() as i32).min(cols);
            let top = ((y.min(end_y) - edge).floor() as i32).max(0);
            let bottom = ((y.max(end_y) + edge).ceil() as i32).min(rows);
            // A diagonal can span the entire canvas. On each scanline
            // only visit the segment inside the stroke's padded envelope.
            // Keep the original bounds for short or near-horizontal edges
            // and when very large coordinates could lose subpixel precision.
            let strip = (dx.abs() > 8. && dy.abs() > 2. * pad && extent <= 65536.).then(|| {
                let slope = dx / dy;
                (slope, pad * (1. + slope.abs()))
            });
            for row in top..bottom {
                let b_y = row as f32 + 0.5 - y;
                let (start, end) = if let Some((slope, extent)) = strip {
                    let center = x + b_y * slope;
                    (
                        left.max((center - extent).floor() as i32),
                        right.min((center + extent).ceil() as i32),
                    )
                } else {
                    (left, right)
                };
                if start >= end {
                    continue;
                }
                visits = visits.saturating_add((end - start) as usize);
                let begin = ((row * cols + start) * 4) as usize;
                let stop = ((row * cols + end) * 4) as usize;
                for (col, pixel) in (start..end).zip(pixels[begin..stop].as_chunks_mut::<4>().0) {
                    // Coverage is the maximum across segments. Once solid,
                    // a round joint cannot add more ink to this pixel.
                    if pixel[3] == 255 {
                        continue;
                    }
                    let a = col as f32 + 0.5 - x;
                    let t = ((a * dx + b_y * dy) / len2).clamp(0., 1.);
                    let d2 = (a - t * dx).powi(2) + (b_y - t * dy).powi(2);
                    if d2 >= clear {
                        continue;
                    }
                    let alpha = if d2 < solid {
                        255
                    } else {
                        ((radius + 0.5 - d2.sqrt()).clamp(0., 1.) * 255.).round() as u8
                    };
                    if alpha > pixel[3] {
                        *pixel = [r, g, b, alpha];
                    }
                }
            }
        }
        if let Ok(mut image) = crate::media::Raster::from_rgba(cols as usize, rows as usize, pixels)
        {
            image.tint = Some((fill, rgb));
            ui.raster_image(rect, &image);
            if cacheable {
                LAST_STROKE.set(Some(Stroke {
                    points: points.into(),
                    visits,
                    radius,
                    image,
                }));
            }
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stroke_matches_full_canvas_coverage_for_clipped_and_overlapping_segments() {
        let paths: &[&[[f32; 2]]] = &[
            &[[-40., -12.], [32., 18.], [0., 18.], [24., -8.]],
            &[[33., -1.], [-2., 17.], [33., 4.], [20., 12.]],
            &[[2., 4.], [2., 4.], [8., 8.], [2., 4.], [10., 12.]],
            &[[0., 1.25], [29., 1.8], [12., 20.], [12., -1.]],
            &[[-62000., -31000.], [62000., 31000.]],
            &[[3.25, 4.75], [4.25, 4.75], [2., 4.5], [4.5, 4.]],
            &[[-13., 2.], [-8., 3.], [-8., -20.], [90., -20.]],
            &[[300000., 300000.], [-300000., -300000.]],
        ];
        for &points in paths {
            for radius in [0.2_f32, 0.499, 0.5, 0.501, 1., 2.5, 6., 11.] {
                let mut ui = Ui::default();
                Canvas::stroke(&mut ui, [3, 1, 32, 18], points, radius, Fill::Plot);
                let crate::Kind::Image(image) = &ui.items[0].kind else {
                    unreachable!()
                };
                for (index, &actual) in image.rgba().iter().skip(3).step_by(4).enumerate() {
                    let x = (index % 64) as f32 + 0.5;
                    let y = (index / 64) as f32 + 0.5;
                    // Reference coverage visits every pixel for every segment.
                    let expected = points
                        .windows(2)
                        .map(|pair| {
                            let [x0, y0] = pair[0].map(|v| v * 2.);
                            let [x1, y1] = pair[1].map(|v| v * 2.);
                            let (dx, dy) = (x1 - x0, y1 - y0);
                            let (a, b) = (x - x0, y - y0);
                            let t = ((a * dx + b * dy) / (dx * dx + dy * dy).max(f32::EPSILON))
                                .clamp(0., 1.);
                            let distance = ((a - t * dx).powi(2) + (b - t * dy).powi(2)).sqrt();
                            ((radius + 0.5 - distance).clamp(0., 1.) * 255.).round() as u8
                        })
                        .max()
                        .unwrap();
                    assert_eq!(actual, expected, "{points:?}, radius {radius}, ({x}, {y})");
                }
            }
        }
    }
    #[test]
    fn extending_a_stroke_matches_replay_and_does_not_modify_the_previous_image() {
        let draw = |path: &[[f32; 2]], width, fill| {
            let mut ui = Ui::default();
            Canvas::stroke(&mut ui, [4, 12, 32, 18], path, width, fill);
            let crate::Kind::Image(image) = ui.items.pop().unwrap().kind else {
                unreachable!()
            };
            image
        };
        let a = [
            [-2., -4.],
            [28., 17.],
            [4., 14.],
            [31., 0.],
            [2., 5.],
            [-2., -4.],
        ];
        let open = draw(&a[..3], 5., Fill::Plot);
        let original = open.rgba().to_vec();
        let closed = draw(&a, 5., Fill::Plot);
        assert_ne!(open, closed);
        assert_eq!(open.rgba(), original);
        let shorter = draw(&a[..3], 5., Fill::Plot);
        assert_eq!(shorter, open);
        let mut edited = a;
        edited[1] = [9., 7.];
        let moved = draw(&edited, 5., Fill::Plot);
        assert_ne!(moved, closed);
        LAST_STROKE.set(None);
        assert_eq!(closed, draw(&a, 5., Fill::Plot));
        LAST_STROKE.set(None);
        assert_eq!(moved, draw(&edited, 5., Fill::Plot));

        for (width, fill) in [(2., Fill::Plot), (5., Fill::Secondary)] {
            let _ = draw(&a[..3], 5., Fill::Plot);
            let changed = draw(&a, width, fill);
            LAST_STROKE.set(None);
            assert_eq!(changed, draw(&a, width, fill));
        }
    }

    #[test]
    fn strokes_share_pixels_across_placements_and_isolate_palette_changes() {
        use crate::{Kind, Theme};
        let draw = |x, w, last, width, color| {
            let mut ui = Ui::default();
            Canvas::stroke(
                &mut ui,
                [x, 12, w, 32],
                &[[4., 4.], [10., 12.], last],
                width,
                color,
            );
            ui.apply_theme(Theme::Light);
            ui
        };
        let raster = |ui: &Ui| {
            let Kind::Image(image) = &ui.items[0].kind else {
                panic!()
            };
            image.clone()
        };
        let end = [24., 16.];
        let base = raster(&draw(0, 32, end, 3., Fill::Plot));
        let mut next = draw(7, 32, end, 3., Fill::Plot);
        assert_eq!(next.items[0].rect, [7, 12, 32, 32]);
        assert_eq!(base.rgba().as_ptr(), raster(&next).rgba().as_ptr());
        next.apply_theme(Theme::Dark);
        let dark = raster(&next);
        assert_ne!(dark, base);
        assert_eq!(dark.pixel(8, 8), Some(Theme::Dark.fill(Fill::Plot)));
        assert_eq!(base.pixel(8, 8), Some(Theme::Light.fill(Fill::Plot)));
        assert!(
            base.rgba()
                .iter()
                .skip(3)
                .step_by(4)
                .eq(dark.rgba().iter().skip(3).step_by(4))
        );
        next.apply_theme(Theme::Dark);
        assert_eq!(dark.rgba().as_ptr(), raster(&next).rgba().as_ptr());
        next.apply_theme(Theme::Light);
        assert_eq!(base, raster(&next));
        for other in [
            draw(0, 33, end, 3., Fill::Plot),
            draw(0, 32, [20., 16.], 3., Fill::Plot),
            draw(0, 32, end, 4., Fill::Plot),
            draw(0, 32, end, 3., Fill::Secondary),
        ] {
            assert_ne!(base, raster(&other));
        }
    }

    #[test]
    fn spinner_has_a_distinct_head_and_readable_trail_at_both_gallery_sizes() {
        for (w, h, min_dot) in [(35, 34, 4), (53, 52, 6)] {
            for color in [Fill::Blue, Fill::Secondary] {
                for phase in 0..8 {
                    let mut ui = Ui::default();
                    ui.activity_with_color([0, 0, w, h], Activity::Spinner, phase, color);
                    assert_eq!(ui.items.len(), 8);
                    for (i, item) in ui.items.iter().enumerate() {
                        let [x, y, d, height] = item.rect;
                        assert!(d >= min_dot && d == height);
                        assert!(x >= 0 && y >= 0 && x + d <= w && y + d <= h);
                        let crate::Kind::Box(fill, radius) = item.kind else {
                            panic!()
                        };
                        assert_eq!(radius * 2, d);
                        assert_eq!(fill, if i == phase { color } else { Fill::Outline });
                        for prev in &ui.items[..i] {
                            let [a, b, size, _] = prev.rect;
                            let dx = 2 * (x - a) + d - size;
                            let dy = 2 * (y - b) + d - size;
                            assert!(dx * dx + dy * dy > (d + size) * (d + size));
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn removable_tags_size_to_unicode_text_and_invoke_action() {
        let mut ui = Ui::default();
        ui.tag([0, 0, 200, 36], "한글", Some(Action::set("removed", "1")));
        assert_eq!(ui.items[0].rect[2], 72);
        let button = ui
            .items
            .iter()
            .position(|item| matches!(item.kind, crate::Kind::Btn(_)))
            .unwrap();
        assert_eq!(ui.accessible_name(button), "Remove 한글");
        let mut state = crate::State::default();
        ui.items[button].event().run(&mut state);
        assert_eq!(state.get("removed"), "1");
        assert!(
            ui.items
                .iter()
                .any(|item| matches!(item.kind, crate::Kind::Icon(_, _)))
        );
    }

    #[test]
    fn badges_keep_distinct_surfaces_across_variants() {
        for variant in [
            Variant::Default,
            Variant::Filled,
            Variant::Soft,
            Variant::Outline,
        ] {
            let mut ui = Ui {
                variant,
                ..Ui::default()
            };
            ui.badge([0, 0, 46, 29], "24");
            assert!(matches!(
                ui.items[0].kind,
                crate::Kind::Box(Fill::Blue | Fill::Selected, _)
            ));
        }
    }

    #[test]
    fn carousel_selects_image_and_names_navigation() {
        let a = crate::media::Raster::from_rgb(1, 1, vec![0x112233]).unwrap();
        let b = crate::media::Raster::from_rgb(1, 1, vec![0x445566]).unwrap();
        let slides = [
            CarouselSlide {
                title: "First",
                image: &a,
            },
            CarouselSlide {
                title: "Second",
                image: &b,
            },
        ];
        let mut ui = Ui::default();
        ui.carousel([0, 0, 240, 100], &slides, 3, Action::none(), Action::none());
        assert!(matches!(&ui.items[0].kind, crate::Kind::Image(image) if image == &b));
        assert_eq!(ui.accessible_name(1), "Previous slide");
        assert_eq!(ui.accessible_name(2), "Next slide");
        assert!(ui.items.iter().any(|item| item.text == "2 / 2"));
    }

    #[test]
    fn clipped_spans() {
        let mut c = Canvas::new(8, 3);
        c.line([-3, 1], [10, 1], Fill::Blue);
        let mut u = Ui::default();
        c.draw(&mut u, [0, 0, 80, 30]);
        assert_eq!(u.items.len(), 1);
        assert_eq!(u.items[0].rect, [0, 10, 80, 10]);
    }
}
