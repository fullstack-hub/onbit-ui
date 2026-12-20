//! Old Win32 state, control index, event and independent reason for each
//! retained visually unchanged event from the 16fa9a7 --verify run.
use super::*;

#[test]
fn replay_windows_unchanged_events() {
    let cases = include_str!("windows-16fa9a7.tsv");
    assert_eq!(cases.lines().count(), 183);
    let actions = verification_actions();
    for line in cases.lines() {
        let mut parts = line.split('\t');
        let page = parts.next().unwrap();
        let index: usize = parts.next().unwrap().parse().unwrap();
        let event = parts.next().unwrap();
        let mut g = Gallery::open("bingo.explorer");
        assert!(actions.iter().any(|x| x == page), "{line}");
        g.dispatch(page);
        let before = g.render();
        let replacement = if event == "submit:forms.history.input" {
            "submit:forms.lines"
        } else if event.starts_with("forms.volume:") {
            "forms.volume"
        } else {
            event
        };
        let control = before
            .items
            .get(index)
            .filter(|it| it.action == replacement)
            .or_else(|| before.items.iter().find(|it| it.action == replacement))
            .unwrap_or_else(|| panic!("missing {line}"));
        let id = g.state.page.clone();
        if let Some(value) = event.strip_prefix("forms.volume:") {
            let Kind::Range(range) = control.kind else {
                panic!("{line}")
            };
            assert_eq!(range.value(g.value(replacement)).to_string(), value);
            g.edit(replacement, value.into());
            g.dispatch("change:forms.volume");
        } else {
            g.dispatch(&control.event())
        }
        assert!(!g.state.status.starts_with("처리되지 않은"), "{line}");
        assert_eq!(g.state.page, id, "{line}");
        let after = g.render();
        if let Some((key, value)) = event.strip_prefix("set:").and_then(|s| s.split_once('=')) {
            assert_eq!(g.value(key), value, "{line}");
        }
        match event {
            "b-tab:new" => assert!(
                after.items.iter().any(|it| it.action == "b-tab:select:2"),
                "{line}"
            ),
            "back" => assert_eq!(g.state.status, "이전 화면이 없습니다."),
            "submit:forms.history.input" => assert_eq!(
                g.value("forms.lines"),
                if page.contains("append") { "\n\n" } else { "" }
            ),
            _ => assert!(before.items == after.items, "{line}"),
        }
    }
}
#[test]
fn tabs_retain_locations_after_closing_the_middle() {
    let mut g = Gallery::open("bingo.explorer");
    for a in [
        "b-tab:new",
        "b-nav:홈",
        "b-tab:new",
        "b-nav:디자인",
        "b-tab:close",
    ] {
        g.dispatch(a);
    }
    assert_eq!(g.value("b.location"), "디자인");
    g.dispatch("b-tab:first");
    assert_eq!(g.value("b.location"), "프로젝트");
    g.dispatch("b-tab:second");
    assert_eq!(g.value("b.location"), "디자인");
}
#[test]
fn theme_follows_page_and_cached_views() {
    let mut g = Gallery::open("ui.details");
    for a in [
        "show:dark",
        "go:bingo.explorer",
        "go:flit.home",
        "@index",
        "back",
        "go:ui.details",
    ] {
        g.dispatch(a);
        assert!(g.render().dark);
        assert!(
            !g.render()
                .items
                .iter()
                .any(|item| matches!(item.kind, Kind::Box(Fill::Card | Fill::Canvas, _)))
        );
    }
    g.dispatch("show:light");
    assert!(!g.render().dark);
}

#[test]
fn repeated_location_preserves_back_target() {
    let mut g = Gallery::open("bingo.explorer");
    for a in ["b-tab:new", "b-tab:new", "b-nav:다운로드", "b-nav-back"] {
        g.dispatch(a)
    }
    assert_eq!(g.value("b.location"), "프로젝트");
    g.dispatch("go:bingo.search");
    g.dispatch("b-tab:select:2");
    assert_eq!(g.state.page, "bingo.explorer");
}
