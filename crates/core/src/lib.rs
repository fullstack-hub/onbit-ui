use std::collections::BTreeMap;

mod icons;
pub use icons::{ICON_NAMES, Icon};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    NightTitle,
    NightHeading,
    NightMuted,
    NightAccent,
    NightRed,
    NightGreen,
    Ink(u32),
    Title,
    Heading,
    Body,
    Muted,
    Accent,
    Green,
    Red,
    Mono,
    White,
    Code,
    Small,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Rgb(u32),
    Canvas,
    Sidebar,
    Card,
    Selected,
    Line,
    Tint,
    Dark,
    Black,
    Blue,
    Green,
    Amber,
    Red,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Normal,
    Primary,
    Plain,
    Selected,
    Danger,
    Row,
    ActiveRow,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Text(Style),
    Box(Fill, i32),
    Icon(String, Style),
    Btn(Button),
    Field(bool),
    TextArea,
    Range(forms::SliderRange),
    Check(bool),
    Radio { group: String, on: bool },
    Switch(bool),
    Progress(f64),
    Image(media::Raster),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub rect: [i32; 4],
    pub text: String,
    pub action: String,
    pub kind: Kind,
}
/// Pointer bindings live with the rendered UI, so switching scenes discards them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gesture {
    Reorder { source: String, drop: String },
    Resize { handle: String, delta: String },
    Slider(String),
    Hover { enter: String, leave: String },
    Wheel(String),
}
#[derive(Default, Clone, Debug)]
pub struct Ui {
    pub dark: bool,
    pub gestures: Vec<Gesture>,
    pub items: Vec<Item>,
}
impl Ui {
    fn add(&mut self, r: [i32; 4], t: impl Into<String>, a: impl Into<String>, k: Kind) {
        self.items.push(Item {
            rect: r,
            text: t.into(),
            action: a.into(),
            kind: k,
        })
    }
    pub fn text(&mut self, r: [i32; 4], t: impl Into<String>, s: Style) {
        self.add(r, t, "", Kind::Text(s))
    }
    pub fn panel(&mut self, r: [i32; 4], c: Fill, radius: i32) {
        self.add(r, "", "", Kind::Box(c, radius))
    }
    pub fn icon(&mut self, r: [i32; 4], symbol: impl AsRef<str>, s: Style) {
        self.add(r, "", "", Kind::Icon(symbol.as_ref().into(), s))
    }
    pub fn button(
        &mut self,
        r: [i32; 4],
        t: impl Into<String>,
        action: impl Into<String>,
        s: Button,
    ) {
        self.add(r, t, action, Kind::Btn(s))
    }
    pub fn field(&mut self, r: [i32; 4], placeholder: &str, key: &str, secret: bool) {
        self.add(r, placeholder, key, Kind::Field(secret))
    }
    pub fn check(
        &mut self,
        r: [i32; 4],
        t: impl Into<String>,
        action: impl Into<String>,
        on: bool,
    ) {
        self.add(r, t, action, Kind::Check(on))
    }
    pub fn progress(&mut self, r: [i32; 4], fraction: f64) {
        self.add(r, "", "", Kind::Progress(fraction))
    }
}
#[derive(Clone, Debug, Default)]
pub struct State {
    pub page: String,
    pub values: BTreeMap<String, String>,
    pub status: String,
}
impl State {
    pub fn get(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }
    pub fn set(&mut self, key: &str, val: impl Into<String>) {
        self.values.insert(key.to_owned(), val.into());
    }
    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }
    pub fn toggle(&mut self, key: &str) {
        self.set(key, if self.on(key) { "0" } else { "1" })
    }
    pub fn go(&mut self, page: &str) {
        self.page = page.into();
        self.status.clear()
    }
}

/// 화면의 좌표는 왼쪽 위가 원점인 논리 포인트입니다.
pub trait Application {
    fn title(&self) -> &str;
    fn size(&self) -> (i32, i32);
    fn render(&self) -> Ui;
    /// Optional stable identity for a frequently revisited, non-sensitive view.
    /// Backends may discard cached views at any time. State belongs to the model.
    fn scene_key(&self) -> Option<&str> {
        None
    }
    fn value(&self, key: &str) -> &str;
    fn edit(&mut self, key: &str, value: String);
    fn dispatch(&mut self, action: &str);
    /// Request a 100 ms animation step. Idle views schedule no timer.
    fn animating(&self) -> bool {
        false
    }
    fn tick(&mut self) {
        self.dispatch("@tick")
    }
}

impl Style {
    pub fn font(self) -> (i32, bool, bool) {
        match self {
            Self::Title | Self::NightTitle => (24, true, false),
            Self::Heading | Self::NightHeading => (16, true, false),
            Self::NightMuted | Self::Muted | Self::Small => (12, false, false),
            Self::Code => (13, false, true),
            Self::Mono | Self::Ink(_) => (14, false, true),
            _ => (14, false, false),
        }
    }
    pub fn rgb(self) -> u32 {
        match self {
            Self::Ink(c) => c,
            Self::NightTitle | Self::NightHeading => 0xf5f8ff,
            Self::NightMuted => 0xb3c1d4,
            Self::NightAccent => 0x89c1ff,
            Self::NightRed => 0xff97a2,
            Self::NightGreen => 0x77e4af,
            Self::Muted => 0x616D7D,
            Self::Accent => 0x165DCA,
            Self::Green => 0x087C55,
            Self::Red => 0xBA3442,
            Self::White => 0xffffff,
            Self::Code => 0xD1E5F9,
            _ => 0x202938,
        }
    }
}
impl Fill {
    pub fn rgb(self) -> u32 {
        match self {
            Self::Rgb(value) => value & 0xffffff,
            Self::Canvas => 0xF8F9FC,
            Self::Sidebar => 0xEDF1F6,
            Self::Card => 0xFFFFFF,
            Self::Selected => 0xD9E9FF,
            Self::Line => 0xD8DFE8,
            Self::Tint => 0xEDF5FF,
            Self::Dark => 0x1F2A3A,
            Self::Black => 0x101824,
            Self::Blue => 0x2066D6,
            Self::Green => 0x119B70,
            Self::Amber => 0xD59119,
            Self::Red => 0xD84D52,
        }
    }
}
impl Item {
    pub fn event(&self) -> String {
        match self.kind {
            Kind::Field(_) | Kind::TextArea => format!("submit:{}", self.action),
            Kind::Range(_) => format!("change:{}", self.action),
            _ => self.action.clone(),
        }
    }
}

impl Ui {
    /// 인접한 아이콘과 라벨은 빈 행 버튼의 접근성 이름도 제공합니다.
    pub fn accessible_name(&self, index: usize) -> &str {
        let item = &self.items[index];
        if !item.text.trim().is_empty() {
            return item.text.trim();
        }
        let [x, y, w, h] = item.rect;
        let mut symbol = None;
        for overlay in &self.items[index + 1..] {
            let [a, b, c, d] = overlay.rect;
            if a < x || b < y || a + c > x + w + 2 || b + d > y + h + 2 {
                continue;
            }
            match &overlay.kind {
                Kind::Text(_) if !overlay.text.is_empty() => return overlay.text.trim(),
                Kind::Icon(name, _) => symbol = Some(name.as_str()),
                _ => {}
            }
        }
        symbol.unwrap_or(&item.action)
    }
}

/// 한 줄 또는 한 열에 컨트롤을 배치합니다. 할당 크기는 남은 영역을 넘지 않습니다.
pub struct Stack {
    pub remaining: [i32; 4],
    axis: usize,
    gap: i32,
}
impl Stack {
    pub fn row(rect: [i32; 4], gap: i32) -> Self {
        Self {
            remaining: rect,
            axis: 0,
            gap: gap.max(0),
        }
    }
    pub fn column(rect: [i32; 4], gap: i32) -> Self {
        Self {
            axis: 1,
            ..Self::row(rect, gap)
        }
    }
    pub fn take(&mut self, length: i32) -> [i32; 4] {
        let mut r = self.remaining;
        let i = self.axis;
        let max = r[i + 2].max(0);
        r[i + 2] = length.clamp(0, max);
        let advance = (r[i + 2] + self.gap).min(max);
        self.remaining[i] += advance;
        self.remaining[i + 2] -= advance;
        r
    }
}
#[test]
fn layout_gaps_and_limits() {
    let mut row = Stack::row([10, 20, 80, 32], 8);
    assert_eq!(row.take(30), [10, 20, 30, 32]);
    assert_eq!(row.take(100), [48, 20, 42, 32]);
    assert_eq!(row.remaining, [90, 20, 0, 32]);
}

impl Ui {
    /// For each new item return its unchanged native view's old slot, if any.
    /// Input text lives in the application and must be synchronized separately.
    pub fn reuse_from(&self, old: &Ui) -> Vec<Option<usize>> {
        use std::{collections::HashMap, mem::discriminant};
        let mut result = vec![None; self.items.len()];
        if old.items.is_empty() {
            return result;
        }
        let same = |i: usize, j: usize| {
            let x = &self.items[i];
            *x == old.items[j]
                && (!matches!(x.kind, Kind::Btn(_))
                    || !x.text.trim().is_empty()
                    || self.accessible_name(i) == old.accessible_name(j))
        };
        // The common case (a selection, progress or status change) needs
        // only a linear scan. Index unmatched slots for insertions/removals.
        let mut unmatched = HashMap::new();
        for (j, x) in old.items.iter().enumerate() {
            if j < result.len() && same(j, j) {
                result[j] = Some(j);
                continue;
            }
            let key = (
                x.rect,
                discriminant(&x.kind),
                x.action.as_str(),
                x.text.as_str(),
            );
            unmatched.entry(key).or_insert_with(Vec::new).push(j);
        }
        if !unmatched.is_empty() {
            for (i, x) in self.items.iter().enumerate() {
                if result[i].is_some() {
                    continue;
                }
                let key = (
                    x.rect,
                    discriminant(&x.kind),
                    x.action.as_str(),
                    x.text.as_str(),
                );
                if let Some(slots) = unmatched.get_mut(&key)
                    && let Some(at) = slots.iter().rposition(|&j| same(i, j))
                {
                    result[i] = Some(slots.swap_remove(at));
                }
            }
        }
        result
    }
}
#[test]
fn reuse_preserves_identity_and_accessibility() {
    let mut old = Ui::default();
    let r = [0, 0, 200, 30];
    old.field(r, "검색", "query", false);
    old.button(r, "", "open", Button::Row);
    old.text(r, "문서", Style::Body);
    let mut new = old.clone();
    new.items[2].text = "사진".into();
    assert_eq!(new.reuse_from(&old), [Some(0), None, None]);
    new.items.insert(0, old.items[2].clone());
    assert_eq!(new.reuse_from(&old), [Some(2), Some(0), None, None]);
    new.items[1].kind = Kind::Field(true);
    new.items.push(old.items[2].clone());
    assert_eq!(new.reuse_from(&old), [Some(2), None, None, None, None]);
}

pub mod code;
pub mod data;
pub mod forms;
pub mod media;
pub mod widgets;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}
impl Ui {
    /// Finalize semantic colors once, after composing the window.
    pub fn apply_theme(&mut self, theme: Theme) {
        if theme == Theme::Light || self.dark {
            return;
        }
        self.dark = true;
        for it in &mut self.items {
            match &mut it.kind {
                Kind::Box(fill, _) => {
                    *fill = match fill {
                        Fill::Canvas => Fill::Rgb(0x141b24),
                        Fill::Card => Fill::Rgb(0x202a38),
                        Fill::Sidebar => Fill::Rgb(0x192332),
                        Fill::Selected => Fill::Rgb(0x234571),
                        Fill::Tint => Fill::Rgb(0x1b324c),
                        Fill::Line => Fill::Rgb(0x394656),
                        _ => continue,
                    }
                }
                Kind::Text(s) | Kind::Icon(_, s) => {
                    *s = match s {
                        Style::Title => Style::NightTitle,
                        Style::Heading => Style::NightHeading,
                        Style::Small | Style::Muted => Style::NightMuted,
                        Style::Body => Style::White,
                        Style::Accent => Style::NightAccent,
                        Style::Red => Style::NightRed,
                        Style::Green => Style::NightGreen,
                        Style::Ink(c) => Style::Ink(match *c {
                            0x195bc2 => 0x89c1ff,
                            0x067754 => 0x77e4af,
                            0xa22c42 => 0xff97a2,
                            0x646b77 => 0xa4b4c9,
                            _ => 0xe5edf7,
                        }),
                        Style::Mono => Style::Ink(0xe5edf7),
                        _ => continue,
                    }
                }
                _ => {}
            }
        }
    }
}
mod attachment;
pub use attachment::Attachment;
