#![cfg_attr(windows, windows_subsystem = "windows")]
use onbit_ui::*;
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
mod catalog_perf;
mod chrome;
mod counter;
mod designer;
mod list_perf;
mod scenarios;
mod source;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Command {
    Go(&'static str),
    Variant(usize),
    Setting(usize),
    Playback(i32),
    Caption,
    Overview,
    OverviewNext,
    OverviewPrev,
    Reset,
    Describe,
    Clear,
    Find,
    Back,
    More,
    Prev,
    Next,
    Copy,
    Rust,
    Full,
    Theme,
    Dark,
    Light,
    Designer,
}
impl Command {
    fn action(self) -> Action {
        let id = match self {
            Command::Caption => "@caption".into(),
            Command::Setting(i) => format!("@setting:{i}"),
            Command::Playback(delta) => format!("@playback:{delta}"),
            Command::Go(id) => format!("go:{id}"),
            Command::Variant(i) => format!("@variant:{i}"),
            Command::Overview => "@overview".into(),
            Command::OverviewNext => "@overview-next".into(),
            Command::OverviewPrev => "@overview-prev".into(),
            Command::Reset => "@reset".into(),
            Command::Describe => "@describe".into(),
            Command::Clear => "@clear".into(),
            Command::Find => "@find".into(),
            Command::Back => "@back".into(),
            Command::More => "@more".into(),
            Command::Prev => "@prev".into(),
            Command::Next => "@next".into(),
            Command::Copy => "@copy".into(),
            Command::Rust => "@rust".into(),
            Command::Full => "@full".into(),
            Command::Theme => "@theme".into(),
            Command::Dark => "@dark".into(),
            Command::Light => "@light".into(),
            Command::Designer => "@designer".into(),
        };
        Action::message(self).id(id)
    }
}

mod data;
mod editor;
mod embed;
mod forms;
mod layout;
mod motion;
mod native;
mod overview;
mod probe;
mod properties;
mod rows;
mod showcase;
mod surfaces;
mod variants;

fn catalog() -> &'static [Demo] {
    static ALL: OnceLock<Vec<Demo>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut v = showcase::DEMOS
            .iter()
            .chain(forms::DEMOS)
            .chain(data::DEMOS)
            .chain(layout::DEMOS)
            .chain(surfaces::DEMOS)
            .chain(native::DEMOS)
            .chain(editor::DEMOS)
            .chain(motion::DEMOS)
            .chain(rows::DEMOS)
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
const CODE_LINE: usize = 22;
/// Colors that the theme builder applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Colors {
    primary: u32,
    secondary: Option<u32>,
    neutral: Option<u32>,
}

#[derive(Clone)]
struct Gallery {
    tree_generation: u64,
    overview_page: usize,
    overview_active: bool,
    state: State,
    index: usize,
    interactive: bool,
    preview_only: bool,
    reduced_motion: bool,
    compare_theme_cache: bool,
    live_theme: bool,
    shared_theme: bool,
    page: usize,
    query: String,
    filter: String,
    // Keep the source browser mounted when its contents change.
    code_block: usize,
    code_page: std::cell::RefCell<Option<std::rc::Rc<chrome::CodePage>>>,
    code_scrolled: bool,
    reset_code_scroll: bool,
    tab: CodeTab,
    dark: bool,
    colors: Option<Colors>,
    designer: Option<designer::Designer>,
    file_dialog: Option<FileDialog>,
    window_request: Option<Action>,
    scroll_request: Option<ScrollRequest>,
    focus_request: Option<FocusRequest>,
    redraw: Option<RedrawHandle>,
    // The moving native view and how far its sun has moved.
    moving_view: Option<(NativeHandle, i32, i32, f64, bool)>,
    sun: u32,
    motion: motion::Player,
    file_rows: Option<collections::RowList>,
    rows: collections::RowList,
    contrast: Contrast,
}
impl Gallery {
    fn open(id: &str) -> Self {
        let index = catalog().iter().position(|d| d.id == id).unwrap_or(0);
        let mut g = Self {
            tree_generation: 0,
            overview_active: id.is_empty(),
            overview_page: 0,
            state: State::default(),
            index,
            interactive: false,
            preview_only: false,
            reduced_motion: false,
            compare_theme_cache: false,
            live_theme: true,
            shared_theme: true,
            page: index / PAGE,
            query: String::new(),
            filter: String::new(),
            code_block: 0,
            code_page: Default::default(),
            code_scrolled: false,
            reset_code_scroll: false,
            tab: CodeTab::Properties,
            dark: false,
            colors: None,
            designer: None,
            file_dialog: None,
            window_request: None,
            scroll_request: None,
            focus_request: None,
            redraw: None,
            moving_view: None,
            sun: 0,
            motion: Default::default(),
            file_rows: None,
            rows: collections::RowList::new("files"),
            contrast: Contrast::Standard,
        };
        g.reset();
        g
    }
    fn demo(&self) -> &'static Demo {
        &catalog()[self.index]
    }
    fn restart_code(&mut self) {
        self.reset_code_scroll |= self.code_scrolled;
        self.code_scrolled = false;
        self.code_block = 0;
    }

    fn reset(&mut self) {
        if self.demo().id == "ui.tree" {
            self.tree_generation = self.tree_generation.wrapping_add(1);
        }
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
            let notes = "Meeting notes\nReview the sketches and share feedback.";
            self.state.set("forms.lines", notes);
            // The first entry of the history, so that Undo ends at this text.
            self.state.set("forms.history.value.0", notes);
        }
        self.motion.playing = false;
        if self.demo().id == "ui.scroll" {
            self.scroll_request = Some(ScrollRequest::to("tasks", 0., 0.));
        }
        if self.demo().id == "ui.rows" {
            self.new_rows();
            self.scroll_request = Some(ScrollRequest::to("files", 0., 0.));
        }
        self.restart_code();
        self.tab = CodeTab::Properties;
    }
    fn new_rows(&mut self) {
        let files = self.file_rows.get_or_insert_with(rows::file_rows);
        self.rows = rows::configured(files.clone(), &self.state);
    }
    fn showing_rows(&self) -> bool {
        self.demo().id == "ui.rows" && !self.overview_active && self.designer.is_none()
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
            "ui.pictures" => "A sunset shown as an SVG and a PNG.".into(),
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
    /// Whether a setting of the shown example is on.
    fn demo_setting(&self, demo: &str, setting: usize) -> bool {
        !self.overview_active
            && self.designer.is_none()
            && self.demo().id == demo
            && self.state.on(&format!("setting.{setting}"))
    }
    fn theme(&self) -> Theme {
        let base = if self.dark { Theme::Dark } else { Theme::Light };
        // "App accent" shows controls taking a color of the application.
        if self.demo_setting("ui.radio", 1) || self.demo_setting("ui.switch", 1) {
            return base.with_colors(0x0F7B3F, 0x0F7B3F).contrast(self.contrast);
        }
        self.colors
            .map_or(base, |colors| {
                let theme = match colors.secondary {
                    Some(second) => base.with_colors(colors.primary, second),
                    None => Theme::from_seed(colors.primary, self.dark),
                };
                colors.neutral.map_or(theme, |tint| theme.neutral(tint))
            })
            .contrast(self.contrast)
    }
    fn source(&self) -> String {
        if self.tab == CodeTab::Properties {
            return self.properties();
        }
        if self.tab == CodeTab::Full {
            let demo = self.demo();
            let mut source = demo.source();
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
            return self.configured(demo.with_helpers(source));
        }
        let base = if self.dark { "Dark" } else { "Light" };
        let theme = self.theme();
        let seed = theme.seed();
        let expression = match theme.secondary_seed() {
            Some(second) => format!("{base}.with_colors(0x{seed:06X}, 0x{second:06X})"),
            None => format!("from_seed(0x{seed:06X}, {})", self.dark),
        };
        let tint = theme
            .neutral_seed()
            .map_or(String::new(), |rgb| format!(".neutral(0x{rgb:06X})"));
        let custom = format!("{tint}.contrast(Contrast::{:?})", self.contrast);
        format!(
            "fn apply(ui: &mut Ui) {{\n    let theme = Theme::{expression}{custom};\n    ui.apply_theme(theme);\n}}"
        )
    }
    fn clipboard_code(&self) -> String {
        if self.tab == CodeTab::Properties {
            return self.configured(self.demo().with_helpers(self.property_function()));
        }
        let header = if self.tab == CodeTab::Theme {
            "use onbit_ui::{Theme, Ui, Contrast};"
        } else {
            "use onbit_ui::*;\nuse onbit_ui::widgets::*;\nuse onbit_ui::forms::{Date, EditHistory, SliderRange};"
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
        preview.variant(self.variant(), |ui| {
            if self.demo().id == "ui.rows" {
                rows::draw_rows(ui, &self.rows, &self.state);
            } else {
                (self.demo().render)(ui, &self.state);
            }
        });
        preview
    }
}
impl Gallery {
    fn showing_animation(&self) -> bool {
        self.demo().id == "ui.animation" && !self.overview_active && self.designer.is_none()
    }
    fn animate(&mut self, event: &Action) {
        match event.get::<motion::Request>() {
            Some(&motion::Request::Play { milliseconds }) if self.interactive => {
                motion::play(&mut self.motion, &mut self.state, milliseconds)
            }
            Some(motion::Request::Work) => match &self.redraw {
                Some(redraw) if self.interactive => {
                    motion::start_work(&self.motion, redraw.clone())
                }
                _ => self.state.status = "Work requested".into(),
            },
            _ => self.state.status = "Animation requested".into(),
        }
    }
}
impl Application for Gallery {
    fn size(&self) -> (i32, i32) {
        (1120, 790)
    }
    fn title(&self) -> &str {
        "Onbit UI   /   Component Gallery"
    }

    // The Gallery previews the content theme. Keep the system title bar
    // stable when switching between examples or editing a palette.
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
        self.designer.is_none()
            && self.live_theme
            && !self.overview_active
            && !self.animating()
            && !self.motion.playing
            // A copy of the gallery would copy every row.
            && self.demo().id != "ui.rows"
    }
    fn appearance_cache_key(&self) -> Option<&str> {
        (self.compare_theme_cache && !self.overview_active && !self.animating())
            .then(|| self.demo().id)
    }
    fn value(&self, k: &str) -> &str {
        match k {
            "@search" => &self.query,
            _ if self.designer.is_some() => self.designer.as_ref().unwrap().value(k),
            _ => self.state.get(k),
        }
    }
    fn edit(&mut self, k: &str, v: String) {
        match k {
            "@search" => self.query = v,
            _ if self.designer.is_some() => self.designer.as_mut().unwrap().edit(k, v),
            _ => {
                self.state.set(k, v);
                if k == "forms.calendar" {
                    self.state.set("visible.month", "")
                }
            }
        }
    }
    fn render(&self) -> Ui {
        if self.preview_only {
            let mut ui = Ui::default();
            embed::embed(&mut ui, self.paint(), self.tree_generation);
            ui.apply_theme(self.theme());
            ui
        } else {
            self.compose()
        }
    }
    fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced && self.demo().id == "ui.carousel" {
            self.state.set("interval_ms", "0");
        }
        if reduced && matches!(self.demo().id, "ui.shimmer" | "ui.spinner") {
            self.state.set("paused", "1");
        }
    }
    fn animating(&self) -> bool {
        self.interactive
            && self.designer.is_none()
            && !self.overview_active
            && match self.demo().id {
                "ui.spinner" | "ui.shimmer" => !self.state.on("paused"),
                "ui.native" => native::sun_moves(&self.moving_view, self.reduced_motion),
                _ => false,
            }
    }
    fn wants_animation_frames(&self) -> bool {
        self.motion.playing && self.showing_animation()
            || self.showing_rows() && self.rows.wants_animation_frames()
    }
    fn animation_frame(&mut self, frame: AnimationFrame) -> bool {
        if self.showing_rows() {
            return self.rows.animation_frame(frame);
        }
        motion::play_frame(&mut self.motion, &mut self.state, frame)
    }
    fn woken(&mut self) -> bool {
        motion::work_woken(&self.motion, &mut self.state) && self.showing_animation()
    }
    fn window_ready(&mut self, redraw: RedrawHandle) {
        self.redraw = Some(redraw);
    }
    fn take_new_window(&mut self) -> Option<Box<dyn Application>> {
        let request = self.window_request.take()?;
        showcase::requested_window(&request).or_else(|| editor::editor_window(&request))
    }
    fn accepts_file_drops(&self) -> bool {
        true
    }
    fn file_drag(&mut self, event: FileDragEvent) -> bool {
        // Only the file picker's preview takes files.
        self.demo().id == "ui.file"
            && !self.overview_active
            && self.designer.is_none()
            && showcase::dropped_files(&mut self.state, event, [302, 183, 760, 248])
    }
    fn take_file_dialog_request(&mut self) -> Option<FileDialog> {
        self.file_dialog.take()
    }
    fn file_dialog_finished(
        &mut self,
        _dialog: &FileDialog,
        result: Result<Option<Vec<std::path::PathBuf>>, String>,
    ) {
        if self.demo().id == "ui.font" {
            showcase::loaded_font(&mut self.state, result);
        } else {
            self.state.status = showcase::file_result(result);
        }
    }
    fn native_surface(&mut self, name: &str, surface: NativeHandle, event: SurfaceEvent) {
        native::draw_surface(name, surface, event, &mut self.moving_view, self.sun);
        // The timer is checked at a render, and visibility arrives after one.
        if event == SurfaceEvent::Visible(true)
            && self.animating()
            && let Some(redraw) = &self.redraw
        {
            redraw.request();
        }
    }
    fn observes_window_events(&self) -> bool {
        // Pointer events reach only a window that observes them when it opens.
        true
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        let popup = self.demo().id == "ui.popup" && !self.overview_active;
        let taken = self.showing_rows() && rows::rows_key(&mut self.rows, &mut self.state, &event)
            || popup && showcase::context_click(&self.render(), &mut self.state, &event);
        if taken && let Some(redraw) = &self.redraw {
            redraw.request();
        }
        taken
    }
    fn key_value(&mut self, value: Option<&str>) {
        self.rows.key_value(value);
    }
    fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
        if area == "gallery.source" {
            self.code_scrolled = position.offset[1] > 0.;
            let block = position.visible()[1].max(0) as usize / CODE_LINE / LINES;
            return std::mem::replace(&mut self.code_block, block) != block;
        }
        if area == "files" {
            return self.rows.scrolled(area, position);
        }
        area == "tasks" && layout::visible_tasks(&mut self.state, position)
    }
    fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
        self.scroll_request
            .take()
            .or_else(|| self.rows.take_scroll_request())
            .or_else(|| {
                std::mem::take(&mut self.reset_code_scroll)
                    .then(|| ScrollRequest::to("gallery.source", 0., 0.))
            })
    }
    fn take_focus_request(&mut self) -> Option<FocusRequest> {
        self.focus_request.take()
    }
    fn field_key(&mut self, field: &str, press: FieldKeyPress) -> bool {
        let shift = if press.modifiers.shift { "Shift+" } else { "" };
        self.state.status = format!("Key in {field}: {shift}{:?}", press.key);
        // Return still submits the form.
        press.key != FieldKey::Enter
    }
    fn field_focus_changed(&mut self, field: &str, focused: bool) {
        let change = if focused { "gained" } else { "lost" };
        self.state.status = format!("{field} {change} the focus");
    }
    fn menu_bar(&self) -> Option<MenuBar> {
        let shown = !self.overview_active
            && self.designer.is_none()
            && self.demo().id == "ui.menu_bar"
            && self.state.on("menubar");
        shown.then(|| showcase::sample_menu_bar(&self.state))
    }
    fn menu_bar_visible(&self) -> bool {
        !self.demo_setting("ui.menu_bar", 2)
    }
    fn scroll_bar_color(&self) -> Option<u32> {
        self.demo_setting("ui.tree", 1).then_some(0x0F7B3F)
    }
    fn menu_command(&mut self, id: &str) {
        self.state.status = format!("Menu command: {id}");
    }
    fn scenario(&mut self, case: &str) {
        self.load_case(case)
    }
    fn tick(&mut self) {
        if self.demo().id == "ui.native" {
            native::move_sun(&self.moving_view, &mut self.sun);
        } else {
            surfaces::tick(&mut self.state)
        }
    }
    fn dispatch(&mut self, event: &Action) {
        // An action of anything else takes the keys from the list.
        if self.showing_rows() && rows::rows_action(&mut self.rows, &mut self.state, event) {
            return;
        }
        let Some(&a) = event.get::<Command>() else {
            if let Some(editor) = &mut self.designer {
                if let Some(outcome) = editor.dispatch(event, self.interactive) {
                    match outcome {
                        designer::Outcome::Apply(colors, contrast) => {
                            self.colors = Some(colors);
                            self.contrast = contrast;
                        }
                        designer::Outcome::Defaults => {
                            self.colors = None;
                            self.contrast = Contrast::Standard;
                        }
                        designer::Outcome::Cancel => {}
                    }
                    self.designer = None;
                }
            } else if let Some(request) = layout::requested_focus(event) {
                self.focus_request = Some(request);
                self.state.status = "Focus requested".into();
            } else if let Some(request) = layout::requested_scroll(event) {
                self.scroll_request = Some(request);
                self.state.status = "Scroll requested".into();
            } else {
                self.state.interactive = self.interactive;
                match showcase::requested_dialog(event) {
                    Some(dialog) if self.interactive => self.file_dialog = Some(dialog),
                    Some(_) => self.state.status = "Dialog requested".into(),
                    None if event.get::<Popup>().is_some()
                        || event.get::<(TitleBar, WindowLimits)>().is_some()
                        || event.get::<WindowLimits>().is_some()
                        || event.get::<BlendedTitleBar>().is_some()
                        || event.get::<editor::Editor>().is_some() =>
                    {
                        match &self.redraw {
                            Some(redraw) if self.interactive => {
                                self.window_request = Some(event.clone());
                                redraw.request();
                            }
                            _ => self.state.status = "Window requested".into(),
                        }
                    }
                    None if event.get::<motion::Request>().is_some() => self.animate(event),
                    None => event.run(&mut self.state),
                }
            }
            return;
        };
        self.designer = None;
        if let Command::Go(id) = a {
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
            Command::Overview => {
                self.overview_active = true;
                self.page = 0;
                self.overview_page = 0;
            }
            Command::OverviewNext => {
                self.overview_page = (self.overview_page + 1)
                    .min(self.filtered().len().saturating_sub(1) / overview::PER_PAGE);
            }
            Command::OverviewPrev => self.overview_page = self.overview_page.saturating_sub(1),

            Command::Caption => {
                self.state.toggle("hide_caption");
                self.restart_code();
                if self.tab == CodeTab::Theme {
                    self.tab = CodeTab::Properties;
                }
            }
            Command::Setting(i) => {
                if i < self.demo().settings().len() {
                    self.state.toggle(&format!("setting.{i}"));
                    if self.demo().id == "ui.rows" {
                        self.new_rows();
                    }
                    match self.demo().id {
                        "ui.menu" | "ui.sheet" | "ui.popover" | "ui.notification" => {
                            self.state.set("surfaces.open", "1")
                        }
                        "ui.icons" => self.state.set("icons", "0"),
                        "ui.radio" if self.state.get("forms.radio") == "three" => {
                            self.state.set("forms.radio", "one")
                        }
                        _ => {}
                    }
                    self.restart_code();
                    self.state.set("view.text", "0");
                    if self.tab == CodeTab::Theme {
                        self.tab = CodeTab::Properties;
                    }
                }
            }
            Command::Playback(delta) => {
                if self.demo().id == "ui.carousel" {
                    let ms = (self.interval() as i32 + delta).clamp(0, 60000);
                    self.state.set("interval_ms", ms.to_string());
                    self.state.set("view.text", "0");
                    self.restart_code();
                    if self.tab == CodeTab::Theme {
                        self.tab = CodeTab::Properties;
                    }
                }
            }
            Command::Reset => self.reset(),
            Command::Describe => self.state.toggle("view.text"),
            Command::Variant(i) => {
                if i < self.demo().options().len() {
                    // Changing the scroll axis returns this one-axis demo
                    // to its origin. The old label belongs to the other axis.
                    if self.demo().id == "ui.scroll" && self.state.on("alternate") != (i == 1) {
                        self.state.set("scroll.visible", "");
                    }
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
                    self.restart_code();
                    if self.tab == CodeTab::Theme {
                        self.tab = CodeTab::Properties;
                    }
                }
            }
            Command::Clear => {
                self.overview_page = 0;
                self.query.clear();
                self.filter.clear();
                self.page = if self.overview_active {
                    0
                } else {
                    self.index / PAGE
                }
            }
            Command::Find => self.search(),
            Command::Back => self.page = self.page.saturating_sub(1),
            Command::More => {
                self.page = (self.page + 1).min(self.filtered().len().saturating_sub(1) / PAGE)
            }
            Command::Prev | Command::Next => {
                let list = self.filtered();
                if list.is_empty() {
                    return;
                }
                let cur = list.iter().position(|i| *i == self.index).unwrap_or(0);
                let step = if a == Command::Next {
                    1
                } else {
                    list.len() - 1
                };
                self.index = list[(cur + step) % list.len()];
                self.page = self
                    .filtered()
                    .iter()
                    .position(|i| *i == self.index)
                    .unwrap()
                    / PAGE;
                self.reset();
            }
            Command::Copy => self.copy(),
            Command::Rust | Command::Full | Command::Theme => {
                self.tab = match a {
                    Command::Full => CodeTab::Full,
                    Command::Theme => CodeTab::Theme,
                    _ => CodeTab::Properties,
                };
                self.restart_code();
            }

            Command::Go(_) => unreachable!(),
            Command::Dark | Command::Light => self.dark = a == Command::Dark,
            Command::Designer => {
                self.designer = Some(designer::Designer::new(self.theme(), self.contrast))
            }
        }
    }
}
use scenarios::{actions, gallery_pages};
fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--list-perf" {
        return list_perf::start();
    }
    if arg == "--counter" {
        let animate = std::env::args().skip(2).any(|arg| arg == "--animate");
        if std::env::args().skip(2).any(|arg| arg == "--cpui") {
            #[cfg(feature = "list-cpui")]
            return counter::comparison(animate);
            #[cfg(not(feature = "list-cpui"))]
            {
                eprintln!("--counter --cpui requires the list-cpui feature");
                std::process::exit(2);
            }
        }
        return counter::start(animate);
    }
    let mut model = Gallery::open(if arg.starts_with("--") {
        "ui.button"
    } else {
        &arg
    });
    match arg.as_str() {
        "--catalog-perf" => catalog_perf::start(model),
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
        "--verify-catalog" => {
            let mut pages = actions();
            pages.retain(|key| !key.starts_with("variant."));
            verify(model, &pages)
        }
        "--verify" | "--components" => verify(model, &actions()),
        "--snapshots" | "--verify-gallery" => {
            assert_eq!(
                std::env::var_os("ONBIT_SNAPSHOTS").is_some(),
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
            let probe = std::env::var("ONBIT_THEME_PROBE");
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
