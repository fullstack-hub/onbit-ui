#![cfg_attr(windows, windows_subsystem = "windows")]
use naru_ui::*;
use properties::CodeTab;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
struct Demo {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    render: fn(&mut Ui, &State),
    file: &'static str,
    name: &'static str,
}
// The same function identifier drives the live preview and the source panel.
macro_rules! demo {
    ($id:literal,$title:literal,$description:literal,$render:ident $(,)?) => {
        Demo {
            id: $id,
            title: $title,
            description: $description,
            render: $render,
            file: self::SOURCE,
            name: stringify!($render),
        }
    };
}
mod chrome;
mod data;
mod forms;
mod layout;
mod overview;
mod probe;
mod properties;
mod showcase;
mod surfaces;
mod variants;

impl Demo {
    fn source(&self) -> &'static str {
        let signature = format!("fn {}(", self.name);
        let start = self.file.find(&signature).expect("demo function");
        let rest = &self.file[start..];
        let end = rest.find("\n}").expect("function ending");
        &rest[..end + 2]
    }
}
fn catalog() -> &'static [Demo] {
    static ALL: OnceLock<Vec<Demo>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v = showcase::DEMOS
            .iter()
            .chain(forms::DEMOS)
            .chain(data::DEMOS)
            .chain(layout::DEMOS)
            .chain(surfaces::DEMOS)
            .copied()
            .collect::<Vec<_>>();
        v.sort_by_key(|d| match d.id {
            "ui.button" => (0, ""),
            "ui.radio" => (1, ""),
            "ui.check" => (2, ""),
            "ui.switch" => (3, ""),
            "ui.field" => (4, ""),
            "ui.lines" => (5, ""),
            "ui.select" => (6, ""),
            "ui.slider" => (7, ""),
            "ui.icons" => (8, ""),
            _ => (9, d.title),
        });
        v
    })
}
const PAGE: usize = 14;
const LINES: usize = 10;
#[derive(Clone)]
struct Gallery {
    overview_page: usize,
    overview_active: bool,
    state: State,
    index: usize,
    interactive: bool,
    reduced_motion: bool,
    compare_theme_cache: bool,
    live_theme: bool,
    shared_theme: bool,
    page: usize,
    query: String,
    filter: String,
    code_offset: usize,
    tab: CodeTab,
    dark: bool,
    colors: Option<(u32, u32)>,
    primary: String,
    secondary: String,
}
impl Gallery {
    fn open(id: &str) -> Self {
        let index = catalog().iter().position(|d| d.id == id).unwrap_or(0);
        let mut g = Self {
            overview_active: id.is_empty(),
            overview_page: 0,
            state: State::default(),
            index,
            interactive: false,
            reduced_motion: false,
            compare_theme_cache: false,
            live_theme: true,
            shared_theme: true,
            page: index / PAGE,
            query: String::new(),
            filter: String::new(),
            code_offset: 0,
            tab: CodeTab::Properties,
            dark: false,
            colors: None,
            primary: String::new(),
            secondary: String::new(),
        };
        g.reset();
        g
    }
    fn demo(&self) -> &'static Demo {
        &catalog()[self.index]
    }
    fn reset(&mut self) {
        self.state = State::default();
        self.state.go(self.demo().id);
        if self.reduced_motion && matches!(self.demo().id, "ui.shimmer" | "ui.spinner") {
            self.state.set("paused", "1");
        }
        if self.demo().id == "ui.number" {
            self.state.set("forms.number", "1");
        }
        self.state
            .set("overview.ui.lines", "Meeting notes\nReview sketches");
        if self.demo().id == "ui.lines" {
            self.state.set(
                "forms.lines",
                "Meeting notes\nReview the sketches and share feedback.",
            );
        }
        self.code_offset = 0;
        self.tab = CodeTab::Properties;
    }
    fn text_alternative(&self, preview: &Ui) -> Option<String> {
        if preview
            .items
            .iter()
            .any(|i| !i.action.is_empty() || matches!(i.kind, Kind::Tree(_)))
        {
            return None;
        }
        let spoken = match self.demo().id {
            "ui.image" => "A pale sun above dark hills against a pink and gold sky.".into(),
            "ui.canvas" => "A continuous sine wave with two troughs and two peaks.".into(),
            "ui.bar" => {
                "Tasks completed. Monday 4, Tuesday 7, Wednesday 3, Thursday 9, Friday 6.".into()
            }
            "ui.scatter" => {
                "Completed tasks by day. Day 1, 2. Day 2, 5. Day 4, 3. Day 6, 8. Day 8, 6.".into()
            }
            "ui.grid" => if self.state.on("alternate") {
                "Six items in two columns and three rows."
            } else {
                "Six items in three columns and two rows."
            }
            .into(),
            _ => preview
                .items
                .iter()
                .filter(|i| matches!(i.kind, Kind::Text(_)))
                .map(|i| i.text.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(". "),
        };
        Some(spoken)
    }
    fn filtered(&self) -> Vec<usize> {
        catalog()
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                (self.filter.is_empty()
                    || d.title.to_lowercase().contains(&self.filter)
                    || d.id.contains(&self.filter))
                .then_some(i)
            })
            .collect()
    }
    fn theme(&self) -> Theme {
        let base = if self.dark { Theme::Dark } else { Theme::Light };
        self.colors.map_or(base, |(p, s)| base.with_colors(p, s))
    }
    fn source(&self) -> String {
        if self.tab == CodeTab::Properties {
            return self.properties();
        }
        if self.tab == CodeTab::Full {
            let demo = self.demo();
            let mut source = demo.source().to_owned();
            if demo.id == "ui.dialog" {
                let helper = Demo {
                    name: "confirm_draft",
                    ..*demo
                };
                source.push_str("\n\n");
                source.push_str(helper.source());
            }
            let variant = self.variant();
            if variant != Variant::Default {
                let (head, body) = source.split_once(" {\n").unwrap();
                let body = body
                    .strip_suffix("\n}")
                    .unwrap()
                    .lines()
                    .map(|l| format!("    {l}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                source = format!(
                    "{head} {{\n    ui.variant(Variant::{variant:?}, |ui| {{\n{body}\n    }});\n}}"
                );
            }
            if demo.options().len() == 2 {
                let selected = self.option() == 1;
                let option = if selected { "true" } else { "false" };
                source = source
                    .replacen(" {\n", &format!(" {{\n    let alternate = {option};\n"), 1)
                    .replace("s.on(\"alternate\")", "alternate");
            }
            return source;
        }
        let base = if self.dark { "Dark" } else { "Light" };
        let custom = self
            .colors
            .map(|(p, s)| format!(".with_colors(0x{p:06X}, 0x{s:06X})"))
            .unwrap_or_default();
        format!(
            "fn apply(ui: &mut Ui) {{\n    let theme = Theme::{base}{custom};\n    ui.apply_theme(theme);\n}}"
        )
    }
    fn clipboard_code(&self) -> String {
        if self.tab == CodeTab::Properties {
            return self.property_function();
        }
        let header = if self.tab == CodeTab::Theme {
            "use naru_ui::{Theme, Ui};"
        } else {
            "use naru_ui::*;\nuse naru_ui::widgets::*;\nuse naru_ui::forms::{Date, EditHistory, SliderRange};"
        };
        format!("{header}\n\n{}\n", self.source())
    }
    fn copy(&mut self) {
        let code = self.clipboard_code();
        self.state.status = if self.interactive {
            services::copy_text(&code)
                .map(|_| "Rust code copied".to_owned())
                .unwrap_or_else(|e| e)
        } else {
            "Copy requested".into()
        };
    }
    fn search(&mut self) {
        self.overview_page = 0;
        self.filter = self.query.trim().to_lowercase();
        self.page = 0;
        if let Some(i) = self.filtered().first() {
            self.index = *i;
            self.reset()
        }
    }
    fn paint(&self) -> Ui {
        let mut preview = Ui {
            viewport: Some([0, 0, 760, 248]),
            ..Default::default()
        };
        preview.variant(self.variant(), |ui| (self.demo().render)(ui, &self.state));
        preview
    }
}
impl Application for Gallery {
    fn size(&self) -> (i32, i32) {
        (1120, 790)
    }
    fn title(&self) -> &str {
        "Naru UI   /   Component Gallery"
    }
    fn system_window_appearance(&self) -> bool {
        true
    }
    fn alternate_preview(&self) -> Option<Ui> {
        if !self.share_theme_decorations() || self.tab == CodeTab::Theme {
            return None;
        }
        let mut preview = self.clone();
        preview.dark = !self.dark;
        Some(preview.compose())
    }
    fn share_theme_decorations(&self) -> bool {
        self.shared_theme && self.prepare_theme_buttons()
    }
    fn prepare_theme_buttons(&self) -> bool {
        self.live_theme && !self.overview_active && !self.animating()
    }
    fn appearance_cache_key(&self) -> Option<&str> {
        (self.compare_theme_cache && !self.overview_active && !self.animating())
            .then(|| self.demo().id)
    }
    fn value(&self, k: &str) -> &str {
        match k {
            "@search" => &self.query,
            "@primary" => &self.primary,
            "@secondary" => &self.secondary,
            _ => self.state.get(k),
        }
    }
    fn edit(&mut self, k: &str, v: String) {
        match k {
            "@search" => self.query = v,
            "@primary" => self.primary = v,
            "@secondary" => self.secondary = v,
            _ => self.state.set(k, v),
        }
    }
    fn render(&self) -> Ui {
        self.compose()
    }
    fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced && matches!(self.demo().id, "ui.shimmer" | "ui.spinner") {
            self.state.set("paused", "1");
        }
    }
    fn animating(&self) -> bool {
        self.interactive
            && !self.overview_active
            && matches!(self.demo().id, "ui.spinner" | "ui.shimmer")
            && !self.state.on("paused")
    }
    fn dispatch(&mut self, a: &str) {
        if let Some(case) = a.strip_prefix("@case:") {
            let (id, steps) = case.split_once('|').unwrap();
            *self = Self::open(id);
            for step in steps.split(">>") {
                self.dispatch(step)
            }
            return;
        }
        if let Some(id) = a.strip_prefix("go:") {
            if let Some(i) = catalog().iter().position(|d| d.id == id) {
                self.overview_active = false;
                self.index = i;
                if let Some(pos) = self.filtered().iter().position(|j| *j == i) {
                    self.page = pos / PAGE
                } else {
                    self.filter.clear();
                    self.query.clear();
                    self.page = i / PAGE
                }
                self.reset()
            }
            return;
        }
        match a {
            "@overview" => {
                self.overview_active = true;
                self.page = 0;
                self.overview_page = 0;
            }
            "@overview-next" => {
                self.overview_page = (self.overview_page + 1)
                    .min(self.filtered().len().saturating_sub(1) / overview::PER_PAGE);
            }
            "@overview-prev" => self.overview_page = self.overview_page.saturating_sub(1),
            "@tick" => {
                surfaces::action(&mut self.state, "surfaces.frame", false);
            }
            "@reset" => self.reset(),
            "@describe" => self.state.toggle("view.text"),
            event if event.starts_with("@variant:") => {
                if let Ok(i) = event[9..].parse::<usize>()
                    && i < self.demo().options().len()
                {
                    self.state.set("variant", i.to_string());
                    self.state.set("alternate", if i == 1 { "1" } else { "0" });
                    if matches!(
                        self.demo().id,
                        "ui.menu" | "ui.sheet" | "ui.popover" | "ui.tooltip" | "ui.hover_card"
                    ) {
                        self.state.set("surfaces.open", "1");
                    }
                    if self.demo().id == "ui.command" {
                        self.state.set("surfaces.nav", "0");
                    }
                    self.code_offset = 0;
                    if self.tab == CodeTab::Theme {
                        self.tab = CodeTab::Properties;
                    }
                }
            }
            "@clear" => {
                self.overview_page = 0;
                self.query.clear();
                self.filter.clear();
                self.page = if self.overview_active {
                    0
                } else {
                    self.index / PAGE
                }
            }
            "submit:@search" | "@find" => self.search(),
            "@back" => self.page = self.page.saturating_sub(1),
            "@more" => {
                self.page = (self.page + 1).min(self.filtered().len().saturating_sub(1) / PAGE)
            }
            "@prev" | "@next" => {
                let list = self.filtered();
                if list.is_empty() {
                    return;
                }
                let cur = list.iter().position(|i| *i == self.index).unwrap_or(0);
                let step = if a == "@next" { 1 } else { list.len() - 1 };
                self.index = list[(cur + step) % list.len()];
                self.page = self
                    .filtered()
                    .iter()
                    .position(|i| *i == self.index)
                    .unwrap()
                    / PAGE;
                self.reset();
            }
            "@copy" => self.copy(),
            "@rust" | "@full" | "@theme" => {
                self.tab = match a {
                    "@full" => CodeTab::Full,
                    "@theme" => CodeTab::Theme,
                    _ => CodeTab::Properties,
                };
                self.code_offset = 0;
            }
            event if event.starts_with("@code-scroll:") => {
                if let Ok(delta) = event["@code-scroll:".len()..].parse::<isize>() {
                    let max = self.lines().len().saturating_sub(LINES);
                    self.code_offset = self.code_offset.saturating_add_signed(delta).min(max);
                }
            }
            event if event.starts_with("@code-seek:") => {
                if let Ok(row) = event["@code-seek:".len()..].parse::<usize>() {
                    self.code_offset = row.min(self.lines().len().saturating_sub(LINES));
                }
            }
            "@dark" | "@light" => self.dark = a == "@dark",
            "@defaults" => {
                self.colors = None;
                self.primary.clear();
                self.secondary.clear();
                self.state.status = "Default colors restored".into();
            }
            "@apply" | "submit:@primary" | "submit:@secondary" => {
                let parse = |v: &str, base| {
                    if v.trim().is_empty() {
                        Some(base)
                    } else {
                        naru_ui::forms::parse_rgb(v)
                    }
                };
                match (
                    parse(&self.primary, Fill::Blue.rgb()),
                    parse(&self.secondary, Fill::Secondary.rgb()),
                ) {
                    (Some(p), Some(s)) => {
                        self.colors = Some((p, s));
                        self.state.status = format!("Primary #{p:06X}     Secondary #{s:06X}");
                    }
                    _ => self.state.status = "Enter six hex digits, for example #7357E8".into(),
                }
            }
            _ => {
                let s = &mut self.state;
                if !(forms::action(s, a)
                    || data::action(s, a)
                    || surfaces::action(s, a, self.interactive)
                    || showcase::action(s, a, self.interactive))
                {
                    if let Some(key) = a.strip_prefix("change:") {
                        if key != "forms.slider" {
                            s.status = format!("Value   {}", s.get(key))
                        }
                    } else if a.starts_with("submit:") {
                        s.status = "Input committed".into()
                    } else {
                        s.status = format!("Unhandled {a}")
                    }
                }
            }
        }
    }
}
fn gallery_pages() -> Vec<String> {
    let mut pages = Vec::new();
    for theme in ["@light", "@dark"] {
        for page in 0..catalog().len().div_ceil(overview::PER_PAGE) {
            pages.push(format!(
                "@case:ui.button|{theme}>>@overview{}",
                ">>@overview-next".repeat(page)
            ));
        }
        for demo in catalog() {
            pages.push(format!("@case:{}|{theme}", demo.id));
            if matches!(demo.id, "ui.select" | "ui.combo") {
                let name = &demo.id[3..];
                pages.push(format!("@case:{}|{theme}>>forms.{name}:toggle", demo.id));
                pages.push(format!(
                    "@case:{}|{theme}>>forms.{name}:toggle>>forms.{name}:pick:one",
                    demo.id
                ));
            }
            if demo.id == "ui.icons" {
                for page in 1..Icon::ALL.len().div_ceil(12) {
                    pages.push(format!(
                        "@case:ui.icons|{theme}{}",
                        ">>icons.next".repeat(page)
                    ));
                }
            }
            for i in 1..demo.options().len() {
                pages.push(format!("@case:{}|{theme}>>@variant:{i}", demo.id));
            }
        }
    }
    pages
}
fn actions() -> Vec<String> {
    (0..catalog().len().div_ceil(overview::PER_PAGE))
        .map(|p| format!("@case:ui.button|@overview{}", ">>@overview-next".repeat(p)))
        .chain(catalog().iter().map(|d| format!("go:{}", d.id)))
        .chain(catalog().iter().flat_map(|d| {
            (1..d.options().len()).map(move |i| format!("@case:{}|@variant:{i}", d.id))
        }))
        .chain(
            forms::CASES
                .iter()
                .chain(data::CASES)
                .chain(surfaces::CASES)
                .chain(showcase::CASES)
                .map(|s| format!("@case:{s}")),
        )
        .collect()
}
fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let mut model = Gallery::open(if arg.starts_with("--") {
        "ui.button"
    } else {
        &arg
    });
    match arg.as_str() {
        "--system-check" => probe::start(),
        "--reader" => {
            let start = std::env::args()
                .nth(2)
                .map_or(0, |n| n.parse::<usize>().expect("start index"));
            let count = std::env::args()
                .nth(3)
                .map_or(catalog().len(), |n| n.parse::<usize>().expect("count"));
            let pages: Vec<_> = catalog()
                .iter()
                .skip(start)
                .take(count)
                .map(|d| format!("go:{}", d.id))
                .collect();
            assert!(!pages.is_empty());
            verify(model, &pages)
        }
        "--verify" | "--components" => verify(model, &actions()),
        "--snapshots" | "--verify-gallery" => {
            assert_eq!(
                std::env::var_os("NARU_SNAPSHOTS").is_some(),
                arg == "--snapshots"
            );
            let pages = gallery_pages();
            verify(model, &pages)
        }
        "--component-bench" | "--icons-bench" => {
            let mut list = actions();
            if arg == "--icons-bench" {
                list.retain(|a| a.contains("ui.icons"));
            }
            let repeated = (0..5)
                .flat_map(|_| list.iter().cloned())
                .collect::<Vec<_>>();
            verify(model, &repeated)
        }
        "--benchmark" => {
            // Only the comparison harness can opt into the old two-tree path.
            let probe = std::env::var("NARU_THEME_PROBE");
            model.compare_theme_cache = probe.is_err() || probe.as_deref() == Ok("dual");
            model.shared_theme = probe.is_err() || probe.as_deref() == Ok("shared");
            model.live_theme = !matches!(probe.as_deref(), Ok("single" | "dual"));
            benchmark(
                model,
                "@search",
                &[("mode", "@dark", "@light"), ("source", "@theme", "@rust")],
            )
        }
        _ => {
            model.interactive = true;
            run(model)
        }
    }
}
#[cfg(test)]
mod tests;
