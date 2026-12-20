use super::*;
#[test]
fn catalog_and_previews() {
    let mut seen = std::collections::HashSet::new();
    for d in catalog() {
        assert!(seen.insert(d.id));
        let g = Gallery::open(d.id);
        assert!(g.source().starts_with(&format!("fn {}(", d.name)));
        assert!(!g.paint().items.is_empty(), "{}", d.id);
    }
    println!("{} demos", catalog().len());
}
#[test]
fn bounds() {
    let mut errors = vec![];
    for a in actions() {
        let mut g = Gallery::open("");
        g.dispatch(&a);
        assert!(
            !g.state.status.starts_with("Unhandled"),
            "{a} {}",
            g.state.status
        );
        for item in g.paint().items {
            let [x, y, w, h] = item.rect;
            if x < 0 || y < 0 || x + w > 760 || y + h > 248 || w <= 0 || h <= 0 {
                errors.push((a.clone(), item.rect));
            }
        }
        for event in ["@light", "@dark", "@apply"] {
            g.dispatch(event);
            for item in g.render().items {
                let [x, y, w, h] = item.rect;
                assert!(
                    x >= 0 && y >= 0 && x + w <= 1120 && y + h <= 790,
                    "{a} {item:?}"
                );
            }
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
}
#[test]
fn browse() {
    let mut g = Gallery::open("");
    for i in 0..catalog().len().div_ceil(overview::PER_PAGE) {
        assert_eq!(g.overview_page, i);
        for item in g.render().items {
            let [x, y, w, h] = item.rect;
            assert!(
                x >= 0 && y >= 0 && x + w <= 1120 && y + h <= 790,
                "{i} {item:?}"
            );
        }
        g.dispatch("@overview-next");
    }
    g.dispatch("go:ui.calendar");
    assert!(!g.overview_active);
    g.edit("@search", "Radio".into());
    g.dispatch("submit:@search");
    assert_eq!(g.demo().id, "ui.radio");
    g.dispatch("@clear");
    g.dispatch("@prev");
    assert_eq!(g.demo().id, "ui.button");
    g.edit("@primary", "#7441cc".into());
    g.edit("@secondary", "117766".into());
    g.dispatch("@apply");
    assert_eq!(g.colors, Some((0x7441cc, 0x117766)));
    g.dispatch("@dark");
    g.dispatch("@theme");
    assert!(g.source().contains("Theme::Dark.with_colors"));
    g.edit("@primary", "zz".into());
    g.dispatch("@apply");
    assert_eq!(g.colors, Some((0x7441cc, 0x117766)));
}
#[test]
fn preview_events_are_handled() {
    for a in actions() {
        let mut g = Gallery::open("");
        g.dispatch(&a);
        if g.overview_active {
            continue;
        }
        for item in g.paint().items {
            if item.action.is_empty() {
                continue;
            }
            let mut model = g.clone();
            model.dispatch(&item.event());
            assert!(
                !model.state.status.starts_with("Unhandled"),
                "{a} {}",
                model.state.status
            );
        }
    }
}
