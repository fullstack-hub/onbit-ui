#![cfg_attr(windows, windows_subsystem = "windows")]
use naru_ui::*;
mod bingo;
mod data;
mod flit;
mod forms;
mod media;
mod probe;
mod showcase;
mod states;
fn components() -> Pages {
    static ALL: std::sync::OnceLock<Vec<(&str, &str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        showcase::PAGES
            .iter()
            .chain(forms::PAGES)
            .chain(data::PAGES)
            .chain(media::PAGES)
            .copied()
            .collect()
    })
}
type Pages = &'static [(&'static str, &'static str)];
fn pages(id: &str) -> Pages {
    if id.starts_with("ui.") {
        components()
    } else if id.starts_with("flit.") {
        flit::PAGES
    } else {
        bingo::PAGES
    }
}
#[derive(Default, Clone)]
struct Gallery {
    state: State,
    history: Vec<String>,
    index: bool,
    interactive: bool,
    pending: Option<Attachment>,
    sent: std::collections::VecDeque<Attachment>,
}
impl Gallery {
    fn open(page: &str) -> Self {
        let mut this = Self::default();
        this.state.go(page);
        if page == "ui.code" {
            showcase::init_code(&mut this.state);
        }
        this
    }
    fn current(&self) -> (Pages, usize) {
        let list = pages(&self.state.page);
        (
            list,
            list.iter()
                .position(|(id, _)| *id == self.state.page)
                .unwrap_or(0),
        )
    }
    fn directory(&self, u: &mut Ui) {
        let (list, _) = self.current();
        u.panel([0, 0, 1120, 700], Fill::Canvas, 0);
        u.text([30, 19, 500, 38], "화면 목록", Style::Title);
        u.text(
            [32, 62, 980, 22],
            "화면을 선택하면 예제 데이터로 열립니다. 실제 계정이나 비밀번호는 입력하지 마십시오.",
            Style::Muted,
        );
        let columns = list.len().div_ceil(16).max(4);
        let rows = list.len().div_ceil(columns).max(12);
        let dx = 1068 / columns as i32;
        let dy = 568 / rows as i32;
        for (i, (id, title)) in list.iter().enumerate() {
            let x = 27 + (i / rows) as i32 * dx;
            let y = 105 + (i % rows) as i32 * dy;
            u.button(
                [x, y, dx - 8, dy - 4],
                format!("{:02}    {title}", i + 1),
                format!("go:{id}"),
                if *id == self.state.page {
                    Button::ActiveRow
                } else {
                    Button::Row
                },
            );
        }
    }
}
impl Application for Gallery {
    fn size(&self) -> (i32, i32) {
        (1120, 790)
    }
    fn title(&self) -> &str {
        "Naru UI   /   Native Gallery"
    }
    fn value(&self, key: &str) -> &str {
        self.state.get(key)
    }
    fn edit(&mut self, key: &str, val: String) {
        self.state.set(key, val)
    }
    fn scene_key(&self) -> Option<&str> {
        if self.index {
            return Some(if self.state.page.starts_with("ui.") {
                "ui.directory"
            } else if self.state.page.starts_with("bingo.") {
                "bingo.directory"
            } else {
                "flit.directory"
            });
        }
        match self.state.page.as_str() {
            page @ ("bingo.explorer" | "bingo.launcher" | "bingo.search" | "flit.home"
            | "flit.terminal" | "flit.viewer") => Some(page),
            _ => None,
        }
    }
    fn render(&self) -> Ui {
        let mut u = Ui::default();
        let (list, i) = self.current();
        let is_bingo = self.state.page.starts_with("bingo.");
        if self.index {
            self.directory(&mut u)
        } else if self.state.page.starts_with("ui.") {
            let id = &self.state.page;
            if forms::PAGES.iter().any(|p| p.0 == id) {
                forms::render(&self.state, &mut u)
            } else if data::PAGES.iter().any(|p| p.0 == id) {
                data::render(&self.state, &mut u)
            } else if media::PAGES.iter().any(|p| p.0 == id) {
                media::render(&self.state, &mut u)
            } else {
                showcase::render(&self.state, &mut u)
            }
        } else if is_bingo {
            bingo::render(&self.state, &mut u)
        } else {
            flit::render(&self.state, &mut u)
        }
        for it in &mut u.items {
            it.rect[1] += 56
        }
        u.panel([0, 0, 1120, 56], Fill::Card, 0);
        u.panel([0, 55, 1120, 1], Fill::Line, 0);
        u.icon([18, 16, 24, 24], "square.stack.3d.up.fill", Style::Accent);
        u.text([50, 12, 98, 32], "Naru UI", Style::Heading);
        for (j, (title, page)) in [
            ("Bingo", "bingo.explorer"),
            ("Flit", "flit.home"),
            ("구성 요소", "ui.navigation"),
        ]
        .iter()
        .enumerate()
        {
            u.button(
                [150 + 82 * j as i32, 11, 80, 34],
                *title,
                format!("go:{page}"),
                if pages(page)[0].0 == list[0].0 {
                    Button::Selected
                } else {
                    Button::Plain
                },
            );
        }
        u.panel([410, 15, 1, 26], Fill::Line, 0);
        u.text([427, 12, 260, 32], list[i].1, Style::Body);
        u.button([692, 11, 81, 34], "뒤로", "back", Button::Plain);
        u.button(
            [780, 11, 97, 34],
            if self.index {
                "목록 닫기"
            } else {
                "화면 목록"
            },
            "@index",
            Button::Normal,
        );
        u.button([896, 11, 62, 34], "이전", "@prev", Button::Plain);
        u.text(
            [970, 11, 69, 34],
            format!("{:02} / {:02}", i + 1, list.len()),
            Style::Mono,
        );
        u.button([1044, 11, 60, 34], "다음", "@next", Button::Plain);
        u.panel([0, 756, 1120, 34], Fill::Card, 0);
        u.panel([0, 756, 1120, 1], Fill::Line, 0);
        u.text(
            [15, 762, 750, 22],
            if self.state.status.is_empty() {
                if self.state.page == "ui.system" && self.interactive {
                    "복사와 붙여넣기는 시스템 클립보드를 사용합니다."
                } else {
                    "예제 데이터 사용 중. 파일, 기기, 계정은 변경되지 않습니다."
                }
            } else {
                &self.state.status
            },
            Style::Muted,
        );
        u.text([815, 762, 181, 22], self.state.page.clone(), Style::Small);
        u.button([1000, 758, 108, 30], "상태 초기화", "@reset", Button::Plain);
        if self.state.on("dark") {
            u.apply_theme(Theme::Dark)
        }
        u
    }
    fn animating(&self) -> bool {
        self.interactive
            && !self.index
            && match self.state.page.as_str() {
                "ui.activity" => self.state.on("running"),
                "ui.media" => self.state.on("playing"),
                _ => media::animating(&self.state),
            }
    }
    fn dispatch(&mut self, action: &str) {
        if self.interactive
            && self.state.page == "ui.video"
            && (matches!(action, "@index" | "@reset" | "@next" | "@prev" | "back")
                || action
                    .strip_prefix("go:")
                    .is_some_and(|page| page != "ui.video"))
        {
            media::leaving_video(&mut self.state);
        }
        if self.interactive && self.state.page == "ui.messages" {
            if action == "show:attach" {
                if self.pending.take().is_some() {
                    self.state.set("attach", "0");
                    self.state.status = "첨부를 해제했습니다.".into();
                } else {
                    match services::pick_file() {
                        Ok(Some(path)) => match Attachment::from_file(path) {
                            Ok(file) => {
                                self.state.set("file.name", &file.name);
                                self.state.set("attach", "1");
                                self.state.status = format!("{}바이트 첨부", file.size);
                                self.pending = Some(file);
                            }
                            Err(e) => self.state.status = e.to_string(),
                        },
                        Ok(None) => self.state.status = "선택 취소".into(),
                        Err(e) => self.state.status = e,
                    }
                }
                return;
            }
            if matches!(action, "show:send" | "submit:draft")
                && let Some(file) = self.pending.take()
            {
                if !file.path.is_file() {
                    self.state.status = "첨부 파일을 찾을 수 없습니다.".into();
                    self.pending = Some(file);
                    return;
                }
                self.sent.push_back(file);
                if self.sent.len() > 100 {
                    self.sent.pop_front();
                }
            }
        }
        if self.interactive
            && self.state.page == "ui.system"
            && system_action(&mut self.state, action)
        {
            return;
        }
        if let Some((id, event)) = action
            .strip_prefix("@case:")
            .and_then(|v| v.split_once('|'))
        {
            *self = Self::open(id);
            for step in event.split(">>") {
                // Preserve the previous two blank-line scenario in the native editor.
                if id == "ui.lines" && step == "forms.lines:append" {
                    self.edit("forms.lines", format!("{}\n", self.value("forms.lines")));
                } else {
                    self.dispatch(step);
                }
            }
            return;
        }
        if !action.starts_with("b-menu:") && !self.state.get("b.menu").is_empty() {
            self.state.set("b.menu", "");
        }
        let (list, i) = self.current();
        let old = self.state.page.clone();
        let s = &mut self.state;
        s.status.clear();
        if !action.starts_with("dropdown:") && !s.get("flit.dropdown").is_empty() {
            s.set("flit.dropdown", "");
        }
        if let Some(phase) = action.strip_prefix("copy:") {
            s.set("copy", phase);
            return;
        }
        if action == "@index" {
            self.index = !self.index;
            return;
        }
        if action == "back" {
            if self.index {
                self.index = false;
                return;
            }
            if let Some(previous) = self.history.pop() {
                s.go(&previous);
            } else if old == list[0].0 {
                s.status = "이전 화면이 없습니다.".into();
            } else {
                s.go(list[0].0);
            }
            return;
        }
        self.index = false;
        if let Some(id) = action.strip_prefix("go:") {
            s.go(id)
        } else if let Some(key) = action.strip_prefix("toggle:") {
            s.toggle(key);
            if key == "b.split" && old == "bingo.search" {
                s.go("bingo.explorer");
            }
        } else if action == "@next" {
            s.go(list[(i + 1) % list.len()].0)
        } else if action == "@prev" {
            s.go(list[(i + list.len() - 1) % list.len()].0)
        } else if action == "@reset" {
            *s = State::default();
            self.pending = None;
            self.sent.clear();
            if old == "ui.code" {
                showcase::init_code(s);
            }
            self.history.clear();
            s.go(&old);
            s.status = "예제 상태를 초기화했습니다.".into()
        } else if old.starts_with("ui.") {
            if !(showcase::action(s, action)
                || forms::action(s, action)
                || data::action(s, action)
                || media::action(s, action, self.interactive))
            {
                s.status = format!("처리되지 않은 동작 {action}");
            }
        } else if old.starts_with("bingo.") {
            bingo::action(s, action)
        } else {
            flit::action(s, action)
        }
        if s.page == "ui.code" && !s.values.contains_key("source") {
            showcase::init_code(s);
        }
        if old != s.page {
            self.history.push(old);
            if self.history.len() > 80 {
                self.history.remove(0);
            }
        }
    }
}
const SCENARIOS: &[(&str, &str, &str)] = &[
    ("product", "go:flit.home", "go:bingo.explorer"),
    ("row", "b-file:Build notes.md", "b-file:Bingo 소개.pdf"),
    ("directory", "@index", "@index"),
    ("launcher", "@next", "@prev"),
];
fn verification_actions() -> Vec<String> {
    let mut actions = Vec::new();
    for &(id, _) in bingo::PAGES.iter().chain(flit::PAGES) {
        actions.push(format!("go:{id}"));
        for item in Gallery::open(id).render().items {
            let a = item.action.as_str();
            if a.starts_with("dropdown:")
                || a.starts_with("b-menu:")
                || matches!(a, "b-tab:new" | "toggle:b.split" | "toggle:b.info")
                || a.starts_with("set:b.onboarding=")
                || a.starts_with("set:b.codec=")
                || a.starts_with("set:b.extract=")
                || matches!(
                    a,
                    "b-forget"
                        | "flit.cleanup_preview"
                        | "flit.attach_start"
                        | "toggle:flit.block_folded"
                        | "toggle:flit.share_confirm"
                )
            {
                actions.push(format!("@case:{id}|{a}"));
            }
        }
    }
    for view in [
        "간단한 목록",
        "아이콘",
        "썸네일",
        "열",
        "월별 그룹",
        "hidden",
    ] {
        actions.push(format!("@case:bingo.explorer|b-view:{view}"));
    }
    for id in ["bingo.explorer", "flit.home"] {
        actions.push(format!("@case:{id}|@index"));
    }
    for path in [
        "bingo.explorer|b-tab:new>>b-tab:new",
        "bingo.onboarding|set:b.onboarding=shortcut",
        "bingo.permissions|set:b.mode.8=0",
        "bingo.ffmpeg|set:b.codec=실패",
        "bingo.archive-progress|set:b.extract=취소됨",
        "bingo.explorer|toggle:b.split>>toggle:b.info>>b-view:아이콘",
        "bingo.explorer|b-trash>>b-nav:휴지통",
        "flit.files|flit.file_open:0|Documents",
        "flit.files|flit.file_open:0|Documents>>toggle:flit.file_0_2>>flit.file_send",
        "flit.term_cleanup|flit.cleanup_preview>>flit.cleanup_move",
        "flit.term_attach|option:flit.attach_file|회의록.txt>>flit.attach_start",
    ] {
        actions.push(format!("@case:{path}"));
    }
    actions.extend(component_actions());
    let mut seen = std::collections::HashSet::new();
    actions.retain(|a| seen.insert(a.clone()));
    actions
}

fn component_actions() -> Vec<String> {
    components()
        .iter()
        .map(|p| format!("go:{}", p.0))
        .chain(showcase::cases())
        .chain(forms::cases())
        .chain(data::cases())
        .chain(media::cases())
        .chain(
            [
                "@case:ui.navigation|@index",
                "@case:ui.details|show:dark",
                "@case:ui.lines|show:dark",
                "@case:ui.lines|forms.lines:append>>forms.lines:append",
                "@case:ui.code|show:dark",
                "@case:ui.messages|show:dark",
            ]
            .map(str::to_owned),
        )
        .collect()
}
fn system_action(s: &mut State, action: &str) -> bool {
    let operation = if action == "show:menu" {
        match services::popup_menu(&["복사", "붙여넣기", "읽기"]) {
            Some(0) => "show:copy",
            Some(1) => "show:paste",
            Some(2) => "show:speak",
            _ => {
                s.status = "선택 취소".into();
                return true;
            }
        }
    } else {
        action
    };
    let result = match operation {
        "show:copy" if s.get("clip").is_empty() => Err("복사할 내용을 입력하십시오.".into()),
        "show:copy" => services::copy_text(s.get("clip")).map(|_| "클립보드에 복사했습니다."),
        "show:paste" => services::paste_text().map(|value| {
            s.set("clip", value.replace(['\n', '\r'], " "));
            "붙여넣었습니다."
        }),
        "show:announce" => services::announce(s.get("clip")).map(|_| "접근성 알림을 요청했습니다."),
        "show:speak" => services::speak(s.get("clip")).map(|_| "음성 읽기를 요청했습니다."),
        _ => return false,
    };
    s.status = result.map(str::to_owned).unwrap_or_else(|e| e);
    true
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--system-check") {
        return probe::start();
    }
    if std::env::args().nth(1).as_deref() == Some("--components") {
        return verify(Gallery::open("ui.navigation"), &component_actions());
    }
    if std::env::args().nth(1).as_deref() == Some("--benchmark") {
        return benchmark(Gallery::open("bingo.explorer"), "b.query", SCENARIOS);
    }
    if std::env::args().nth(1).as_deref() == Some("--verify") {
        let actions = verification_actions();
        return verify(Gallery::open("bingo.explorer"), &actions);
    }
    if std::env::args().nth(1).as_deref() == Some("--icons-bench") {
        let actions = component_actions()
            .into_iter()
            .filter(|c| c.contains("ui.icons"))
            .collect::<Vec<_>>();
        let samples = (0..5)
            .flat_map(|_| actions.iter().cloned())
            .collect::<Vec<_>>();
        return verify(Gallery::open("ui.navigation"), &samples);
    }
    if std::env::args().nth(1).as_deref() == Some("--component-bench") {
        let actions = component_actions();
        let samples = (0..5)
            .flat_map(|_| actions.iter().cloned())
            .collect::<Vec<_>>();
        return verify(Gallery::open("ui.navigation"), &samples);
    }
    let page = std::env::args()
        .nth(1)
        .filter(|v| pages(v).iter().any(|p| p.0 == v))
        .unwrap_or_else(|| "bingo.explorer".into());
    let mut model = Gallery::open(&page);
    model.interactive = true;
    run(model)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn row_selection_keeps_the_editor_and_unchanged_siblings() {
        let mut g = Gallery::open("bingo.explorer");
        let first = g.render();
        g.dispatch("b-file:Build notes.md");
        let next = g.render();
        let plan = next.reuse_from(&first);
        let mut changed = 0;
        for (i, old) in plan.iter().enumerate() {
            if old.is_none() {
                changed += 1;
                assert!(
                    next.items[i].action.starts_with("b-file:")
                        || next.items[i].text.contains("선택됨")
                );
            } else {
                assert_eq!(*old, Some(i))
            }
        }
        assert_eq!(changed, 3);
    }
    #[test]
    fn benchmark_cycles() {
        let mut g = Gallery::open("bingo.explorer");
        g.edit("b.query", "한글".into());
        g.dispatch("submit:b.query");
        for &(_, a, b) in SCENARIOS {
            for action in [a, b].into_iter().cycle().take(210) {
                assert!(
                    g.render().items.iter().any(|it| it.action == action),
                    "{action}"
                );
                g.dispatch(action);
            }
            assert_eq!(g.state.page, "bingo.explorer");
            assert_eq!(g.value("b.query"), "한글");
            assert!(!g.index);
        }
    }
    #[test]
    fn navigation_input_and_reset() {
        let mut g = Gallery::open("bingo.explorer");
        g.edit("b.query", "문서".into());
        g.dispatch("submit:b.query");
        assert_eq!(g.state.page, "bingo.search");
        assert_eq!(g.value("b.query"), "문서");
        g.dispatch("back");
        assert_eq!(g.state.page, "bingo.explorer");
        g.dispatch("go:flit.home");
        g.dispatch("dropdown:language");
        assert_eq!(g.value("flit.dropdown"), "language");
        g.dispatch("option:language|한국어");
        assert_eq!(g.value("language"), "한국어");
        assert_eq!(g.value("flit.dropdown"), "");
        g.dispatch("@reset");
        assert!(g.state.values.is_empty());
        assert!(g.history.is_empty());
        g.dispatch("back");
        assert_eq!(g.state.page, "flit.home");
    }
    #[test]
    fn directory_and_cycle() {
        for list in [bingo::PAGES, flit::PAGES, components()] {
            let mut g = Gallery::open(list[0].0);
            g.dispatch("@index");
            let index = g.render();
            assert!(
                index
                    .items
                    .iter()
                    .all(|it| it.rect[0] + it.rect[2] <= 1120 && it.rect[1] + it.rect[3] <= 790)
            );
            g.dispatch("@index");
            for &(id, _) in list {
                assert!(index.items.iter().any(|v| v.action == format!("go:{id}")));
                assert_eq!(g.state.page, id);
                g.dispatch("@next");
            }
            assert_eq!(g.state.page, list[0].0);
        }
    }
    #[test]
    fn screens_and_actions() {
        let mut buttons = 0;
        let mut issues = vec![];
        for id in verification_actions() {
            let mut model = Gallery::open("bingo.explorer");
            model.dispatch(&id);
            let items = model.render().items;
            assert!(items.len() > 18, "{id}");
            for it in items {
                let [x, y, w, h] = it.rect;
                if x < 0
                    || y < 0
                    || w < 1
                    || h < 1
                    || x + w > 1120
                    || y + h > 790
                    || ((56..756).contains(&y) && y + h > 756)
                {
                    issues.push(format!("{id} {:?} {}", it.rect, it.text));
                }
                if it.action.is_empty() {
                    continue;
                }
                let mut next = model.clone();
                if matches!(it.kind, Kind::Field(_)) {
                    next.edit(&it.action, "한글 입력".into());
                }
                let initial = next.render().items;
                let values = next.state.values.clone();
                next.dispatch(&it.event());
                assert!(
                    !next.state.status.starts_with("처리되지 않은 동작"),
                    "{id} {}",
                    it.event()
                );
                if !it.action.starts_with('@')
                    && next.state.values == values
                    && next.render().items == initial
                {
                    println!("unchanged {id} {} {}", it.event(), it.text);
                }
                if let Some(expected) = it.action.strip_prefix("go:") {
                    assert_eq!(next.state.page, expected)
                }
                if let Kind::Check(on) = it.kind
                    && let Some(item) = next.render().items.into_iter().find(|n| {
                        n.rect == it.rect && n.text == it.text && matches!(n.kind, Kind::Check(_))
                    })
                {
                    assert_eq!(item.kind, Kind::Check(!on), "{id} {}", it.action);
                }
                buttons += 1;
                assert!(
                    pages(&next.state.page)
                        .iter()
                        .any(|p| p.0 == next.state.page),
                    "{id}: {} -> {}",
                    it.action,
                    next.state.page
                );
                assert!(!next.render().items.is_empty());
            }
        }
        println!(
            "Bingo {} Flit {} actions {buttons}",
            bingo::PAGES.len(),
            flit::PAGES.len()
        );
        assert!(issues.is_empty(), "{issues:?}");
    }
}

#[cfg(test)]
mod component_contracts {
    use super::*;
    use std::collections::BTreeSet;
    #[test]
    fn registry_coverage() {
        let mut icons = BTreeSet::new();
        let mut states = BTreeSet::new();
        let mut total = 0;
        for case in component_actions() {
            assert!(states.insert(case.clone()), "duplicate {case}");
            let mut model = Gallery::open("ui.navigation");
            model.dispatch(&case);
            assert!(components().iter().any(|x| x.0 == model.state.page));
            assert!(
                !model.state.status.starts_with("처리되지 않은 동작"),
                "{case}"
            );
            let ui = model.render();
            for item in &ui.items {
                if let Kind::Icon(name, _) = &item.kind {
                    icons.insert(name.clone());
                }
                if !item.action.is_empty() {
                    total += 1;
                }
            }
        }
        println!(
            "components={} states={} controls={total}",
            components().len(),
            states.len()
        );
        assert_eq!(icons, ICON_NAMES.iter().map(|v| v.to_string()).collect());
    }
}

#[cfg(test)]
mod regression;
