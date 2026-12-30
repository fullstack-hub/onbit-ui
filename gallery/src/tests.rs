use super::*;
impl Gallery {
    fn click_item(&mut self, predicate: impl Fn(&Item) -> bool) {
        let ui = self.paint();
        let item = ui
            .items
            .iter()
            .find(|i| predicate(i))
            .unwrap_or_else(|| panic!("{}", self.demo().id));
        self.dispatch(&item.event());
    }
}
fn colors(primary: u32, secondary: Option<u32>) -> Colors {
    Colors {
        primary,
        secondary,
        neutral: None,
    }
}

#[test]
fn catalog_and_previews() {
    let mut seen = std::collections::HashSet::new();
    for d in catalog() {
        assert!(seen.insert(d.id));
        let g = Gallery::open(d.id);
        assert!(g.clipboard_code().contains(&format!("fn {}(", d.name)));
        assert!(!g.paint().items.is_empty(), "{}", d.id);
    }
    println!("{} demos", catalog().len());
}
/// Items and scroll areas of the window itself. The items of an area have to
/// fit its content instead.
fn frames(ui: &Ui) -> Vec<[i32; 4]> {
    for area in &ui.scrolls {
        for item in &ui.items[area.items.clone()] {
            let [x, y, w, h] = area.relative(item.rect);
            let [width, height] = area.content;
            assert!(
                x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= width && y + h <= height,
                "{} {item:?}",
                area.key
            );
        }
    }
    (0..ui.items.len())
        .filter(|&index| ui.scroll_of(index).is_none())
        .map(|index| ui.items[index].rect)
        .chain(ui.scrolls.iter().map(|area| area.rect))
        .collect()
}
#[test]
fn bounds() {
    let mut errors = vec![];
    for a in actions() {
        let mut g = Gallery::open("");
        g.scenario(&a);
        assert!(
            !g.state.status.starts_with("Unhandled"),
            "{a} {}",
            g.state.status
        );
        for rect in frames(&g.paint()) {
            let [x, y, w, h] = rect;
            if x < 0 || y < 0 || x + w > 760 || y + h > 248 || w <= 0 || h <= 0 {
                errors.push((a.clone(), rect));
            }
        }
        for event in [Command::Light, Command::Dark, Command::Designer] {
            g.dispatch(&event.action());
            for rect in frames(&g.render()) {
                let [x, y, w, h] = rect;
                assert!(
                    x >= 0 && y >= 0 && x + w <= 1120 && y + h <= 790,
                    "{a} {rect:?}"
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
        g.dispatch(&Command::OverviewNext.action());
    }
    g.dispatch(&Command::Go("ui.calendar").action());
    assert!(!g.overview_active);
    g.edit("@search", "Radio".into());
    g.dispatch(&Command::Find.action());
    assert_eq!(g.demo().id, "ui.radio");
    g.dispatch(&Command::Clear.action());
    g.dispatch(&Command::Prev.action());
    assert_eq!(g.demo().id, "ui.button");
    g.dispatch(&Command::Designer.action());
    g.edit("designer.primary", "#7441cc".into());
    let toggle = g
        .render()
        .items
        .into_iter()
        .find(|it| it.action == "designer.secondary.override")
        .unwrap()
        .event();
    g.dispatch(&toggle);
    g.edit("designer.secondary", "117766".into());
    let apply = g
        .render()
        .items
        .into_iter()
        .find(|it| it.text.starts_with("Apply"))
        .unwrap()
        .event();
    g.dispatch(&apply);
    assert_eq!(g.colors, Some(colors(0x7441cc, Some(0x117766))));
    g.dispatch(&Command::Dark.action());
    g.dispatch(&Command::Theme.action());
    assert!(g.source().contains("Theme::Dark.with_colors"));
    g.dispatch(&Command::Designer.action());
    let cool = g
        .render()
        .items
        .into_iter()
        .find(|it| it.action == "designer.neutral.1")
        .unwrap()
        .event();
    g.dispatch(&cool);
    g.dispatch(&apply);
    let tinted = Colors {
        neutral: Some(0x5a6b85),
        ..colors(0x7441cc, Some(0x117766))
    };
    assert_eq!(g.colors, Some(tinted));
    assert_eq!(g.render().theme.neutral_seed(), Some(0x5a6b85));
    assert!(g.source().contains(".neutral(0x5A6B85).contrast("));
    g.dispatch(&Command::Designer.action());
    g.edit("designer.primary", "zz".into());
    g.dispatch(&apply);
    assert!(g.designer.is_some());
    assert_eq!(g.colors, Some(tinted));
}
#[test]
fn preview_events_are_handled() {
    for a in actions() {
        let mut g = Gallery::open("");
        g.scenario(&a);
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

#[test]
fn table_orders_whole_rows_and_rating_has_one_action_per_star() {
    let mut g = Gallery::open("ui.table");
    let entries = |g: &Gallery| {
        g.paint()
            .items
            .into_iter()
            .filter(|i| matches!(i.text.as_str(), "Colors.json" | "Guide.pdf" | "Sketch.svg"))
            .map(|i| i.text)
            .collect::<Vec<_>>()
    };
    g.click_item(|it| it.text.starts_with("Size"));
    assert_eq!(entries(&g), ["Colors.json", "Sketch.svg", "Guide.pdf"]);
    g.click_item(|it| it.text.starts_with("Size"));
    assert_eq!(entries(&g), ["Guide.pdf", "Sketch.svg", "Colors.json"]);
    let ui = g.paint();
    let i = ui
        .items
        .iter()
        .position(|it| it.text == "Sketch.svg")
        .unwrap()
        - 1;
    g.dispatch(&ui.items[i].event());
    assert_eq!(g.paint().items[i].kind, Kind::Btn(Button::ActiveRow));
    g.dispatch(&Command::Go("ui.rating").action());
    g.click_item(|it| it.action.starts_with("rating-") && it.action.ends_with(":4"));
    assert_eq!(
        g.paint()
            .items
            .iter()
            .filter(|i| matches!(i.kind, Kind::Icon(_, Style::Accent)))
            .count(),
        8
    );
    g.click_item(|it| it.text == "Clear");
    assert_eq!(g.state.get("forms.rating"), "0");
}

#[test]
fn compact_pages_leave_space_for_navigation() {
    for id in ["ui.carousel", "ui.pagination"] {
        let mut ui = Ui::default();
        if id == "ui.carousel" {
            let slides = ["A", "B"].map(|title| widgets::CarouselSlide {
                title,
                image: &surfaces::landscape_images()[0],
            });
            ui.carousel([0, 0, 203, 36], &slides, 0, Action::none(), Action::none());
        } else {
            ui.page_controls(
                [0, 0, 203, 36],
                onbit_ui::data::Pagination::new(25, 5, 2),
                |_, _| {},
            );
        }
        assert_eq!(ui.items[0].text, "Prev");
        assert!(ui.items[1].rect[2] >= 52);
        assert!(ui.items[1].text.chars().count() <= 5);
    }
}

#[test]
fn previews_follow_their_parent() {
    for a in actions() {
        let mut g = Gallery::open("");
        g.scenario(&a);
        let mut shifted = Ui {
            viewport: Some([31, 53, 760, 248]),
            ..Default::default()
        };
        shifted.variant(g.variant(), |ui| (g.demo().render)(ui, &g.state));
        let original = g.paint();
        assert_eq!(original.items.len(), shifted.items.len(), "{a}");
        for (item, moved) in original.items.iter().zip(&shifted.items) {
            let [x, y, w, h] = item.rect;
            assert_eq!(moved.rect, [x + 31, y + 53, w, h], "{a} {item:?}");
        }
    }
}

#[test]
fn windows_example_source_keeps_variant_and_helper_lines() {
    let g = Gallery::open("ui.alert");
    let demo = Demo {
        file: concat!(
            "fn alert(ui: &mut Ui, s: &State) {\r\n    helper(ui);\r\n}\r\n",
            "pub(super) fn helper(ui: &mut Ui) {\r\n    // 한글\r\n}\r\n",
        ),
        ..*g.demo()
    };
    let code = demo.with_helpers(demo.source());
    assert_eq!(
        code,
        "fn alert(ui: &mut Ui, s: &State) {\n    helper(ui);\n}\n\nfn helper(ui: &mut Ui) {\n    // 한글\n}"
    );
}

#[test]
fn variant_choices_change_the_preview_and_source() {
    for demo in catalog() {
        let mut g = Gallery::open(demo.id);
        if demo.options().is_empty() {
            continue;
        }
        g.dispatch(&Command::Variant(0).action());
        let base = g.paint().items;
        let source = g.source();
        for i in 1..demo.options().len() {
            g.dispatch(&Command::Variant(i).action());
            let items = g.paint().items;
            assert!(items != base, "{} {i} no visible change", demo.id);
            assert_ne!(g.source(), source, "{}", demo.id);
            g.dispatch(&Command::Full.action());
            assert!(!g.source().contains('\r'), "{}", demo.id);
            assert!(g.clipboard_code().ends_with(&format!("{}\n", g.source())));
            g.dispatch(&Command::Rust.action());
            let keys = |rows: &[Item]| {
                rows.iter()
                    .filter(|it| !it.action.is_empty())
                    .map(|it| it.action.clone())
                    .collect::<Vec<_>>()
            };
            if demo.id == "ui.calendar" {
                assert!(keys(&items).iter().any(|k| k.starts_with("day:")));
            } else if demo.id == "ui.button" {
                // The card is one button with its own buttons on it.
                assert!(keys(&items).iter().any(|k| k == "card-open"));
            } else {
                assert_eq!(keys(&items), keys(&base), "{}", demo.id);
            }
        }
        g.dispatch(&Command::Reset.action());
        assert_eq!(g.option(), 0);
    }
}

#[test]
fn calendar_paging_and_system_selection_share_only_the_selected_date() {
    let mut g = Gallery::open("ui.calendar");
    g.dispatch(&Command::Variant(1).action());
    g.state.set("visible.month", "2024-03-01");
    g.click_item(|it| it.action == "month:2024-02-01");
    assert!(
        g.paint()
            .items
            .iter()
            .any(|it| it.action == "day:2024-02-29")
    );
    assert!(g.state.get("forms.calendar").is_empty());
    g.click_item(|it| it.action == "day:2024-02-29");
    g.dispatch(&Command::Variant(0).action());
    assert!(
        g.paint()
            .items
            .iter()
            .any(|it| matches!(it.kind, Kind::Calendar(date) if date.to_string()=="2024-02-29"))
    );
    g.edit("forms.calendar", "2026-11-26".into());
    g.click_item(|it| matches!(it.kind, Kind::Calendar(_)));
    g.dispatch(&Command::Variant(1).action());
    assert!(
        g.paint()
            .items
            .iter()
            .any(|it| it.action == "day:2026-11-26" && it.kind == Kind::Btn(Button::Selected))
    );
}

#[test]
fn appearance_changes_keep_one_gallery_hierarchy() {
    for demo in catalog() {
        let mut gallery = Gallery::open(demo.id);
        gallery.interactive = true;
        let initial = gallery.render();
        assert!(gallery.system_window_appearance());
        assert_eq!(gallery.appearance_cache_key(), None);
        gallery.dispatch(&Command::Dark.action());
        assert!(gallery.render().dark);
        assert!(gallery.system_window_appearance());
        assert_eq!(gallery.appearance_cache_key(), None);
        gallery.dispatch(&Command::Light.action());
        assert_eq!(gallery.render().items, initial.items);
    }
}

#[test]
fn overview_and_animations_skip_button_preparation() {
    let mut g = Gallery::open("ui.button");
    assert!(g.prepare_theme_buttons());
    assert!(g.appearance_cache_key().is_none());
    g.dispatch(&Command::Overview.action());
    assert!(!g.prepare_theme_buttons());
    for id in ["ui.spinner", "ui.shimmer"] {
        let mut g = Gallery::open(id);
        g.interactive = true;
        assert!(!g.prepare_theme_buttons());
    }
}

#[test]
fn alternate_preview_is_pure_and_tracks_custom_colors() {
    let mut g = Gallery::open("ui.button");
    g.colors = Some(colors(0x008866, Some(0x8556aa)));
    let dark = g.alternate_preview().unwrap();
    assert!(!g.dark);
    g.dispatch(&Command::Dark.action());
    assert_eq!(g.render().items, dark.items);
    g.dispatch(&Command::Overview.action());
    assert!(g.alternate_preview().is_none());
}

#[test]
fn gallery_controls_are_named_and_do_not_overlap() {
    let mut known = std::collections::BTreeSet::new();
    for action in gallery_pages().into_iter().chain(actions()) {
        let mut gallery = Gallery::open("");
        gallery.scenario(&action);
        let ui = gallery.paint();
        check_controls(&ui, gallery.demo().id, &mut known);
    }
    assert!(known.is_empty(), "{known:#?}");
}

#[test]
fn every_demo_has_a_reader_target_and_static_examples_expose_content() {
    let mut static_count = 0;
    for demo in catalog() {
        let mut gallery = Gallery::open(demo.id);
        let ui = gallery.render();
        let (index, item) = ui
            .items
            .iter()
            .enumerate()
            .skip_while(|(_, it)| it.action != "@reset")
            .skip(1)
            .take_while(|(_, it)| it.action != "@rust")
            .find(|(_, it)| !it.action.is_empty() || matches!(it.kind, Kind::Tree(_)))
            .unwrap_or_else(|| panic!("{} missing focus target", demo.id));
        println!(
            "{} | {} | {}",
            demo.id,
            item.action,
            ui.accessible_name(index)
        );
        if item.action == "@describe" {
            static_count += 1;
            let caption = gallery.text_alternative(&gallery.paint()).unwrap();
            assert!(
                !caption.trim().is_empty() && ui.accessible_name(index).contains(&caption),
                "{}",
                demo.id
            );
            gallery.dispatch(&Command::Describe.action());
            assert!(
                gallery
                    .render()
                    .items
                    .iter()
                    .any(|it| it.text == "Show preview")
            );
            gallery.dispatch(&Command::Describe.action());
            assert_eq!(gallery.render().items, ui.items);
        }
    }
    assert_eq!(static_count, 17);
}

#[test]
fn examples_keep_labels_and_values_visible() {
    assert_eq!(catalog().len(), 84);
    for (id, labels) in [
        ("ui.bar", &["Mon", "Fri", "9"][..]),
        ("ui.description", &["License", env!("CARGO_PKG_LICENSE")]),
        ("ui.scatter", &["(1, 2)", "(6, 8)"]),
        ("ui.lines", &["Notes"]),
        ("ui.table", &["Filter"]),
        ("ui.rating", &["3 / 5"]),
        ("ui.color", &["#0078D4", "Purple"]),
    ] {
        let ui = Gallery::open(id).paint();
        for label in labels {
            assert!(ui.items.iter().any(|i| i.text == *label), "{id} {label}");
        }
    }
    let mut g = Gallery::open("ui.slider");
    for mode in [Command::Light, Command::Dark] {
        g.dispatch(&mode.action());
        g.edit("forms.slider", "73".into());
        assert!(g.paint().items.iter().any(|i| i.text == "73%"));
    }
}

#[test]
fn reduced_motion_waits_for_explicit_play() {
    let mut g = Gallery::open("ui.spinner");
    g.interactive = true;
    g.set_reduced_motion(true);
    for action in [
        Command::Reset,
        Command::Go("ui.shimmer"),
        Command::Go("ui.spinner"),
    ] {
        g.dispatch(&action.action());
        assert!(!g.animating());
        g.tick();
        assert!(!g.animating());
        g.click_item(|i| i.action == "surfaces.pause");
        assert!(g.animating());
    }
}
#[test]
fn canvas_curve_has_smooth_edges_and_tracks_the_accent() {
    let mut ui = Gallery::open("ui.canvas").paint();
    let image = |ui: &Ui| {
        ui.items
            .iter()
            .find_map(|item| match &item.kind {
                Kind::Image(image) => Some(image.clone()),
                _ => None,
            })
            .unwrap()
    };
    let initial = image(&ui);
    assert!(
        initial
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] > 0 && p[3] < 255)
    );
    ui.apply_theme(Theme::Light.with_colors(0x113388, 0xaa1234));
    assert_ne!(initial.rgba(), image(&ui).rgba());
}

#[test]
fn chart_guides_do_not_cross_text() {
    for id in ["ui.scatter", "ui.bar"] {
        let ui = Gallery::open(id).paint();
        for line in &ui.items {
            if !matches!(line.kind, Kind::Box(Fill::Line, _)) {
                continue;
            }
            let [x, y, w, h] = line.rect;
            for item in &ui.items {
                if matches!(item.kind, Kind::Text(_)) {
                    let [a, b, c, d] = item.rect;
                    assert!(
                        x + w <= a || a + c <= x || y + h <= b || b + d <= y,
                        "{id}: {}",
                        item.text
                    );
                }
            }
        }
    }
}

#[test]
fn long_shortcuts_keep_room_for_the_last_key() {
    let mut ui = Ui::default();
    ui.token(
        [0, 0, 192, 36],
        widgets::Token::Shortcut,
        "Ctrl + Shift + P",
        None,
    );
    let label = ui.items.last().unwrap();
    assert!(label.rect[2] >= label.text.len() as i32 * 8);
    let mut g = Gallery::open("ui.button");
    g.dispatch(&Command::Overview.action());
    for _ in 0..7 {
        g.dispatch(&Command::OverviewNext.action());
    }
    let overview = g.render();
    for key in if cfg!(target_os = "macos") {
        ["⌘", "⇧", "P"]
    } else {
        ["Ctrl", "Shift", "P"]
    } {
        assert!(
            overview
                .items
                .iter()
                .any(|i| i.text == key && i.rect[2] >= (key.len() as i32 * 8))
        );
    }
}

#[test]
fn source_wrap_preserves_words_and_copied_rust() {
    for page in gallery_pages() {
        let mut g = Gallery::open("");
        g.scenario(&page);
        g.dispatch(&Command::Full.action());
        let source = g.source();
        let mut original = Vec::<String>::new();
        for (n, text) in g.lines() {
            assert!(
                text.chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum::<usize>()
                    <= 80
            );
            if n > 0 {
                assert_eq!(n, original.len() + 1);
                original.push(text);
            } else {
                let line = original.last_mut().unwrap();
                assert!(line.ends_with(' '), "{page} {line} / {text}");
                line.push_str(text.trim_start());
            }
        }
        assert_eq!(original.join("\n"), source.trim_end_matches('\n'), "{page}");
    }
}

#[test]
fn properties_match_tab_selection_and_copy() {
    let mut examples = String::new();
    for (index, demo) in catalog().iter().enumerate() {
        let mut gallery = Gallery::open(demo.id);
        let mut seen = std::collections::HashSet::new();
        for option in 0..demo.options().len().max(1) {
            if option != 0 {
                gallery.dispatch(&Command::Variant(option).action());
            }
            assert!(gallery.tab == CodeTab::Properties);
            let snippet = gallery.source();
            assert!(!snippet.contains("pick!("));
            assert!(seen.insert(snippet.clone()), "{}", demo.id);
            let copied = gallery.clipboard_code();
            for line in snippet.lines() {
                assert!(copied.contains(line));
            }
            examples.push_str(&format!("mod demo_{index}_{option} {{\n{copied}\n}}\n"));
            gallery.dispatch(&Command::Full.action());
            assert!(gallery.source().contains(&format!("fn {}(", demo.name)));
            examples.push_str(&format!(
                "mod full_{index}_{option} {{\n{}\n}}\n",
                gallery.clipboard_code()
            ));
            gallery.dispatch(&Command::Theme.action());
            assert!(gallery.source().contains("ui.apply_theme"));
            examples.push_str(&format!(
                "mod theme_{index}_{option} {{\n{}\n}}\n",
                gallery.clipboard_code()
            ));
            gallery.dispatch(&Command::Rust.action());
            assert_eq!(snippet, gallery.source());
            for mask in 1..(1 << demo.settings().len()) {
                let mut configured = gallery.clone();
                for i in 0..demo.settings().len() {
                    if mask & (1 << i) != 0 {
                        configured.dispatch(&Command::Setting(i).action());
                    }
                }
                for (kind, tab) in [("props", Command::Rust), ("full", Command::Full)] {
                    configured.dispatch(&tab.action());
                    let code = configured.clipboard_code();
                    assert!(!code.contains("s.on(\"setting."), "{}", demo.id);
                    examples.push_str(&format!(
                        "mod configured_{kind}_{index}_{option}_{mask} {{\n{code}\n}}\n"
                    ));
                }
            }
        }
    }
    if let Some(path) = std::env::var_os("ONBIT_CHECK_SOURCES") {
        std::fs::write(path, examples).unwrap();
    }
}

#[test]
fn all_six_button_styles_are_visible_together() {
    let gallery = Gallery::open("ui.button");
    let properties = gallery.source();
    for (label, style) in [
        ("Save changes", ".primary()"),
        ("Cancel", ".w(160)"),
        ("Delete", ".danger()"),
        ("Learn more", ".outline()"),
        ("Add to list", ".soft()"),
        ("Skip", ".plain()"),
    ] {
        assert!(
            properties
                .lines()
                .any(|line| line.contains(label) && line.contains(style))
        );
    }
    assert!(!gallery.render().items.iter().any(|it| it.action == "@down"));
}

#[test]
fn property_examples_wrap_only_between_words() {
    for demo in catalog() {
        let mut gallery = Gallery::open(demo.id);
        for option in 0..demo.options().len().max(1) {
            gallery.dispatch(&Command::Variant(option).action());
            for pair in gallery.lines().windows(2) {
                if pair[1].0 == 0 {
                    assert!(pair[0].1.ends_with(' '), "{} {option} {:?}", demo.id, pair);
                }
            }
        }
    }
}

#[test]
fn code_samples_do_not_require_mac_symbol_fonts() {
    for id in ["ui.shortcut", "ui.split"] {
        let mut g = Gallery::open(id);
        for tab in [Command::Rust, Command::Full] {
            g.dispatch(&tab.action());
            let code = g.source();
            assert!(!code.contains(['⌘', '⇧', '⋮']));
            assert!(code.contains(if id == "ui.shortcut" {
                r"\u{2318}"
            } else {
                r"\u{22ee}"
            }));
        }
    }
}

fn code_area(ui: &Ui) -> &ScrollArea {
    let area = [272, 531, 820, 22 * LINES as i32];
    ui.scrolls.iter().find(|it| it.rect == area).unwrap()
}

#[test]
fn the_code_area_holds_the_whole_sample_and_starts_over_with_a_new_one() {
    for d in catalog() {
        let mut g = Gallery::open(d.id);
        let mut moved = false;
        for tab in [Command::Rust, Command::Full, Command::Theme] {
            g.dispatch(&tab.action());
            let ui = g.render();
            assert!(ui.items.iter().any(|i| i.rect == [272, 518, 820, 250]));
            let area = code_area(&ui);
            let lines = g.lines();
            assert_eq!(area.content[1], 22 * lines.len() as i32);
            for first in (0..lines.len()).step_by(LINES) {
                let top = first.min(lines.len().saturating_sub(LINES));
                let pos = ScrollPosition {
                    offset: [0., (top * CODE_LINE) as f64],
                    viewport: [820, (LINES * CODE_LINE) as i32],
                    content: area.content,
                };
                if first == 0 {
                    assert_eq!(g.code_start(), 0);
                }
                g.scrolled(&area.key, pos);
                assert!(!g.scrolled(&area.key, pos));
                let page = g.render();
                let mounted = code_area(&page);
                let mut seen = vec![false; lines.len()];
                assert!(mounted.items.len() <= 6 * LINES);
                for item in &page.items[mounted.items.clone()] {
                    if item.rect[0] == 340 {
                        let row = (item.rect[1] - area.rect[1]) as usize / CODE_LINE;
                        assert_eq!(item.text, lines[row].1);
                        seen[row] = true;
                    }
                }
                assert!(seen[top..(top + LINES).min(lines.len())].iter().all(|v| *v));
            }
            assert_eq!(area.key, "gallery.source");
            let mut reset = false;
            while let Some(request) = g.take_scroll_request() {
                if request.area == area.key {
                    assert_eq!(request, ScrollRequest::to(&area.key, 0., 0.));
                    assert!(!reset);
                    reset = true;
                }
            }
            assert_eq!(reset, moved);
            moved = lines.len() > LINES;
        }
    }
}

#[test]
fn editing_rgb_preserves_native_slider_identity_and_updates_hex() {
    let mut g = Gallery::open("ui.button");
    g.dispatch(&Command::Designer.action());
    let toggle = g
        .render()
        .items
        .into_iter()
        .find(|it| it.action == "designer.secondary.override")
        .unwrap()
        .event();
    g.dispatch(&toggle);
    for key in ["designer.primary.r", "designer.secondary.b"] {
        let before = g.render();
        let index = before
            .items
            .iter()
            .position(|item| item.action == key)
            .unwrap();
        g.edit(key, "245".into());
        let after = g.render();
        assert_eq!(after.reuse_from(&before)[index], Some(index));
        assert_eq!(g.value(key), "245");
    }
    assert!(g.value("designer.primary").starts_with("#F5"));
    assert!(g.value("designer.secondary").ends_with("F5"));
}

#[test]
fn one_seed_reaches_every_gallery_screen_and_export() {
    assert_eq!(catalog().len(), 84);
    for demo in catalog() {
        for dark in [false, true] {
            let mut g = Gallery::open(demo.id);
            g.dark = dark;
            g.colors = Some(colors(0x009688, None));
            let expected = Theme::from_seed(0x009688, dark);
            let ui = g.render();
            assert_eq!(ui.theme, expected, "{}", demo.id);
            assert!(ui.items.iter().any(|it| matches!(it.kind, Kind::Box(Fill::Rgb(rgb),_) if rgb==expected.fill(Fill::Canvas))),"{}",demo.id);
            g.dispatch(&Command::Theme.action());
            assert!(
                g.source()
                    .contains(&format!("Theme::from_seed(0x009688, {dark})"))
            );
        }
    }
}

#[test]
fn image_controls_resize_the_original_pixels() {
    let mut gallery = Gallery::open("ui.image");
    let sample = |gallery: &Gallery| {
        let ui = gallery.paint();
        let [item] = ui.items.as_slice() else {
            panic!("expected one raster")
        };
        let Kind::Image(source) = &item.kind else {
            panic!("expected image")
        };
        (item.rect, source.clone())
    };
    let (frame, original) = sample(&gallery);
    assert_eq!(original.dimensions(), (320, 120));
    assert_eq!(original.pixel(211, 51), Some(0xffefc1));
    assert_eq!(original.pixel(0, 119), Some(0x163651));
    for key in ["setting.0", "setting.1", "alternate"] {
        gallery.state.set(key, "1");
        let (next, image) = sample(&gallery);
        assert_ne!(next, frame);
        assert_eq!(original.rgba().as_ptr(), image.rgba().as_ptr());
    }
}

#[test]
fn sample_images_keep_their_fitted_bounds_and_apply_a_single_seed() {
    for i in 0..3 {
        let mut gallery = Gallery::open("ui.button");
        gallery.dispatch(&Command::Designer.action());
        let ui = gallery.render();
        let id = format!("designer.image.{i}");
        let index = ui.items.iter().position(|it| it.action == id).unwrap();
        let button = &ui.items[index];
        let image = &ui.items[index - 1];
        assert!(matches!(image.kind, Kind::Image(_)));
        let [x, y, w, h] = button.rect;
        let [a, b, c, d] = image.rect;
        assert!(a >= x && b >= y && c > 0 && d > 0 && a + c <= x + w && b + d <= y + h);
        gallery.dispatch(&button.event());
        let value = gallery.value("designer.primary");
        let seed = u32::from_str_radix(value.trim_start_matches('#'), 16).unwrap();
        let apply = gallery
            .render()
            .items
            .into_iter()
            .find(|it| it.action == "designer.Apply")
            .unwrap();
        gallery.dispatch(&apply.event());
        assert_eq!(gallery.colors, Some(colors(seed, None)));
        assert_eq!(gallery.render().theme, Theme::from_seed(seed, false));
        gallery.dispatch(&Command::Dark.action());
        assert_eq!(gallery.render().theme, Theme::from_seed(seed, true));
    }
}

#[test]
fn independent_settings_cover_catalog() {
    let mut failures = vec![];
    for demo in catalog() {
        let limit = match demo.id {
            "ui.native" | "ui.button" | "ui.progress" | "ui.icons" | "ui.alert" | "ui.menu_bar"
            | "ui.scroll" | "ui.title_bar" | "ui.field" | "ui.password" | "ui.states"
            | "ui.form" | "ui.file" | "ui.radio" | "ui.text_input" => 3,
            _ => 2,
        };
        if demo.settings().is_empty() || demo.settings().len() > limit {
            failures.push((demo.id, "settings count"));
            continue;
        }
        for i in 0..demo.settings().len() {
            let mut g = Gallery::open(demo.id);
            let src = g.source();
            // Filter settings affect the results only when the list is opened.
            let inspect = |g: &mut Gallery| {
                // Group titles show only in the open list.
                if demo.id == "ui.states" && i == 1 {
                    g.click_item(|item| item.action == "states.zone:toggle");
                    let open = g.paint();
                    g.click_item(|item| item.action == "states.zone:toggle");
                    return open;
                }
                if demo.id != "ui.combo" {
                    return g.paint();
                }
                if i == 1 {
                    g.edit("forms.combo", "ly".into());
                }
                g.click_item(|item| item.text == "List");
                let open = g.paint();
                g.click_item(|item| item.text == "Close");
                open
            };
            let before = inspect(&mut g);
            g.dispatch(&Command::Setting(i).action());
            let after = inspect(&mut g);
            if before.items == after.items
                && before.tooltips == after.tooltips
                && before.opacities == after.opacities
                && before.looks == after.looks
                && before.shadows == after.shadows
                && before.live_regions == after.live_regions
                && before.disabled == after.disabled
                && before.read_only == after.read_only
                && before.gestures.len() == after.gestures.len()
            {
                failures.push((demo.id, "unchanged preview"));
            }
            if g.source() == src {
                failures.push((demo.id, "unchanged code"));
            }
            g.dispatch(&Command::Reset.action());
            assert_eq!(g.source(), src);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
#[test]
fn carousel_settings_are_independent() {
    let mut g = Gallery::open("ui.carousel");
    g.dispatch(&Command::Setting(0).action());
    g.dispatch(&Command::Setting(1).action());
    g.dispatch(&Command::Playback(3000).action());
    let ui = g.render();
    assert_eq!(ui.playback[0].interval_ms, 3000);
    for tab in [Command::Rust, Command::Full] {
        g.dispatch(&tab.action());
        assert!(g.source().contains(".autoplay_ms(3000)"));
    }
    let preview = g.paint();
    assert!(!preview.items.iter().any(|i| i.text == "1 / 3"));
    let [x, y, w, h] = preview.items[0].rect;
    for arrow in &preview.items[1..3] {
        let [a, b, c, d] = arrow.rect;
        assert!(a >= x && b >= y && a + c <= x + w && b + d <= y + h);
    }
    g.dispatch(&ui.playback[0].next);
    assert_eq!(g.state.get("surfaces.slide"), "1");
    g.set_reduced_motion(true);
    assert!(g.render().playback.is_empty());
}

#[test]
fn wide_padding_keeps_last_action_visible() {
    for (id, label) in [("ui.column", "Save"), ("ui.row", "Cancel")] {
        for variant in 0..2 {
            let mut g = Gallery::open(id);
            g.dispatch(&Command::Variant(variant).action());
            g.dispatch(&Command::Setting(0).action());
            assert!(
                g.paint().items.iter().any(|it| it.text == label),
                "{id} {variant}"
            );
        }
    }
}

#[test]
fn clear_only_appears_for_closed_dropdown_with_value() {
    let mut g = Gallery::open("ui.select");
    g.dispatch(&Command::Setting(0).action());
    for (value, open, visible) in [
        ("", "0", false),
        ("Daily", "0", true),
        ("Daily", "1", false),
    ] {
        g.state.set("forms.select", value);
        g.state.set("forms.select.open", open);
        assert_eq!(g.paint().items.iter().any(|it| it.text == "Clear"), visible);
    }
}

#[test]
fn the_examples_show_segments_long_choices_and_a_mixed_box() {
    let mut g = Gallery::open("ui.radio");
    g.dispatch(&Command::Setting(2).action());
    let ui = g.paint();
    let radios: Vec<_> = (0..ui.items.len())
        .filter(|&i| matches!(ui.items[i].kind, Kind::Radio { .. }))
        .collect();
    assert_eq!(radios.iter().filter(|&&i| ui.is_segment(i)).count(), 3);
    g.click_item(|item| item.text == "Monthly");
    assert_eq!(g.state.get("forms.radio"), "three");

    let mut g = Gallery::open("ui.check");
    let all = |g: &mut Gallery| {
        let ui = g.paint();
        let at = ui
            .items
            .iter()
            .position(|it| it.text == "All notifications");
        let at = at.expect("the box above the two");
        (ui.is_mixed(at), ui.items[at].kind == Kind::Check(true))
    };
    assert_eq!(all(&mut g), (false, false));
    g.click_item(|item| item.text == "Product updates");
    assert_eq!(all(&mut g), (true, false));
    g.click_item(|item| item.text == "All notifications");
    assert_eq!(all(&mut g), (false, true));

    let mut g = Gallery::open("ui.select");
    g.dispatch(&Command::Setting(1).action());
    g.state.set("forms.select.open", "1");
    let mut ui = g.paint();
    ui.place_lists_measured(&Ui::default(), (1120, 790), &|text, _| {
        text.len() as i32 * 7
    });
    let long = "Once on the first working day";
    let row = ui.items.iter().find(|it| it.text == long);
    assert!(row.expect("the long choice").rect[2] > 160);
}

#[test]
fn documented_builders_in_both_tabs() {
    fn entry_points(docs: &str) -> Vec<&str> {
        docs.lines()
            .filter(|line| line.starts_with('|'))
            .skip(2) // Table header and separator.
            .map(|line| line.split('|').nth(2).unwrap().trim())
            // A second type may follow the first one.
            .map(|cell| cell.split('`').nth(1).unwrap_or(cell))
            .collect()
    }
    let builders = entry_points(include_str!("../../COMPONENTS.md"));
    assert_eq!(
        builders,
        entry_points(include_str!("../../COMPONENTS.ko.md"))
    );
    assert_eq!(builders.len(), catalog().len());
    for (demo, builder) in catalog().iter().zip(builders) {
        let call = if builder == "layout::Layout::button" {
            ".button(".into()
        } else if builder == "media::Image" {
            // Encoded images have format-specific constructors.
            "Image::from_png(".into()
        } else if builder == "Application" {
            // Trait methods, not a builder.
            if demo.id == "ui.animation" {
                "animation_frame".into()
            } else {
                "ime_cursor_area".into()
            }
        } else {
            format!("{builder}::new(")
        };
        let mut gallery = Gallery::open(demo.id);
        for tab in [Command::Rust, Command::Full] {
            gallery.dispatch(&tab.action());
            assert!(
                gallery.clipboard_code().contains(&call),
                "{} {call}",
                demo.id
            );
        }
    }
}

#[test]
fn radio_keeps_a_visible_selection_when_choices_change() {
    for option in 0..2 {
        let mut g = Gallery::open("ui.radio");
        g.dispatch(&Command::Variant(option).action());
        g.click_item(|item| item.text == "Monthly");
        assert_eq!(g.state.get("forms.radio"), "three");
        g.dispatch(&Command::Setting(0).action());
        let ui = g.paint();
        let checked = ui
            .items
            .iter()
            .filter(|item| matches!(item.kind, Kind::Radio { on: true, .. }))
            .map(|i| i.text.as_str())
            .collect::<Vec<_>>();
        assert_eq!(checked, ["Daily", "Email"]);
    }
}

#[test]
fn gallery_property_combinations() {
    use std::io::Write;
    let mut manifest = std::env::var_os("ONBIT_CASES")
        .map(|path| std::io::BufWriter::new(std::fs::File::create(path).unwrap()));
    let mut errors = std::collections::BTreeSet::new();
    let mut known = std::collections::BTreeSet::new();
    for demo in catalog() {
        let carousel = demo.id == "ui.carousel";
        for option in 0..demo.options().len().max(1) {
            for mask in 0..(1 << demo.settings().len()) {
                for hide_caption in 0..=usize::from(carousel) {
                    for seconds in 0..=if carousel { 60 } else { 0 } {
                        for dark in [false, true] {
                            let mut g = Gallery::open(demo.id);
                            g.dispatch(&if dark { Command::Dark } else { Command::Light }.action());
                            g.dispatch(&Command::Variant(option).action());
                            for i in 0..demo.settings().len() {
                                if mask & (1 << i) != 0 {
                                    g.dispatch(&Command::Setting(i).action());
                                }
                            }
                            if hide_caption == 1 {
                                g.dispatch(&Command::Caption.action());
                            }
                            if seconds > 0 {
                                g.dispatch(&Command::Playback(seconds * 1000).action());
                            }
                            let preview = g.paint();
                            assert!(!preview.items.is_empty(), "{}", demo.id);
                            check_controls(&preview, demo.id, &mut known);
                            for i in 0..demo.settings().len() {
                                assert_eq!(
                                    g.state.on(&format!("setting.{i}")),
                                    mask & (1 << i) != 0
                                );
                            }
                            assert_eq!(g.state.on("hide_caption"), hide_caption == 1);
                            let screen = g.render();
                            assert_eq!(screen.dark, dark);
                            for rect in frames(&screen) {
                                let [x, y, w, h] = rect;
                                if x < 0 || y < 0 || x + w > 1120 || y + h > 790 || w <= 0 || h <= 0
                                {
                                    errors.insert((demo.id, option, mask, rect));
                                }
                            }
                            assert_eq!(g.option(), option);
                            if carousel {
                                assert_eq!(g.interval(), seconds as u32 * 1000);
                            }
                            for rect in frames(&preview) {
                                let [x, y, w, h] = rect;
                                if x < 0 || y < 0 || x + w > 760 || y + h > 248 || w <= 0 || h <= 0
                                {
                                    errors.insert((demo.id, option, mask, rect));
                                }
                            }
                            if let Some(out) = manifest.as_mut() {
                                let theme = if dark { "dark" } else { "light" };
                                let actions = preview
                                    .items
                                    .iter()
                                    .filter(|it| !it.action.is_empty())
                                    .map(|it| (&it.text, it.rect))
                                    .collect::<Vec<_>>();
                                writeln!(out,
                                    "{}\t{}\t{theme}\t{option}\t{mask}\t{hide_caption}\t{seconds}\t{:?}\t{:?}\t{actions:?}",
                                    demo.id, demo.title, demo.options(),demo.settings()
                                ).unwrap();
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(errors.is_empty(), "{errors:?}");
    assert!(known.is_empty(), "{known:#?}");
}

fn check_controls(ui: &Ui, id: &str, known: &mut std::collections::BTreeSet<String>) {
    for (i, it) in ui.items.iter().enumerate() {
        if it.action.is_empty() {
            continue;
        }
        let label = ui.accessible_name(i);
        if label == it.action
            || label.trim().is_empty()
            || matches!(
                label,
                "star" | "star.fill" | "chevron.left" | "chevron.right"
            )
        {
            known.insert(format!("{} {:?} {} => {}", id, it.kind, it.action, label));
        }
        // A button behind a whole card holds the card's own buttons.
        let card = it.kind == Kind::Btn(Button::Plain) && it.text.is_empty();
        for other in &ui.items[i + 1..] {
            let [x, y, w, h] = it.rect;
            let [a, b, c, d] = other.rect;
            let inside = a >= x && b >= y && a + c <= x + w && b + d <= y + h;
            if other.action.is_empty() || (card && inside) {
                continue;
            }
            let [x, y, w, h] = it.rect;
            let [a, b, c, d] = other.rect;
            if (a + c).min(x + w) - x.max(a) > 2 && (b + d).min(y + h) - y.max(b) > 2 {
                known.insert(format!("overlap {} {} {}", id, it.action, other.action));
            }
        }
    }
}

#[test]
fn combo_settings_do_not_open_the_list_or_consume_the_next_click() {
    for option in 0..2 {
        for order in [[0, 1], [1, 0]] {
            let mut g = Gallery::open("ui.combo");
            g.dispatch(&Command::Variant(option).action());
            for i in order {
                g.dispatch(&Command::Setting(i).action());
                assert!(!g.state.on("forms.combo.open"));
                assert!(g.state.on(&format!("setting.{i}")));
            }
            g.click_item(|it| it.text == "List");
            let ui = g.paint();
            assert!(ui.items.iter().any(|it| it.text == "Weekly"));
            assert!(!ui.items.iter().any(|it| it.text == "Monthly"));
            g.edit("forms.combo", "ly".into());
            assert!(g.paint().items.iter().any(|it| it.text == "No matches"));
            g.edit("forms.combo", "We".into());
            g.click_item(|it| it.text == "Weekly");
            assert_eq!(g.state.get("forms.combo"), "Weekly");
            assert!(!g.state.on("forms.combo.open"));
        }
    }
}

#[test]
fn only_the_open_combo_filters_edits_and_keeps_the_entered_query() {
    for option in 0..2 {
        for mask in 0..4 {
            let mut g = Gallery::open("ui.combo");
            g.dispatch(&Command::Variant(option).action());
            for i in 0..2 {
                if mask & (1 << i) != 0 {
                    g.dispatch(&Command::Setting(i).action());
                }
            }
            assert!(!g.render().filtering_choice("forms.combo"));
            g.edit("forms.combo", "Weekly".into());
            g.click_item(|i| i.text == "List");
            for query in ["한글", "", "D"] {
                g.edit("forms.combo", query.into());
                let ui = g.render();
                assert!(ui.filtering_choice("forms.combo"));
                assert!(!ui.filtering_choice("@search"));
                assert_eq!(g.value("forms.combo"), query);
                let preview = g.paint();
                let visible = |name| preview.items.iter().any(|i| i.text == name);
                assert_eq!(visible("No matches"), query == "한글");
                assert_eq!(visible("Daily"), query != "한글");
                assert_eq!(visible("Weekly"), query.is_empty());
                assert_eq!(visible("Monthly"), query.is_empty() && mask & 1 == 0);
            }
            g.click_item(|i| i.text == "Daily");
            assert_eq!(g.value("forms.combo"), "Daily");
            assert!(!g.render().filtering_choice("forms.combo"));
        }
    }
}

#[test]
fn popover_sort_can_return_to_name_in_preview_and_properties() {
    let mut g = Gallery::open("ui.popover");
    for (choice, expected) in [("Modified", true), ("Name", false)] {
        g.click_item(|i| i.text == "Sort options");
        g.click_item(|i| i.text == choice);
        assert_eq!(g.state.on("surfaces.done"), expected);
        assert!(!g.state.on("surfaces.open"));
    }
    let code = g.properties();
    let choices = code.split("Choice::new(").skip(1).collect::<Vec<_>>();
    assert_eq!(choices.len(), 2);
    for (example, value) in choices.iter().zip(["0", "1"]) {
        assert!(example.contains(&format!(r#"s.set("surfaces.done", "{value}")"#)));
    }
}

#[test]
fn reset_replaces_the_native_tree_but_selection_keeps_it() {
    let mut g = Gallery::open("ui.tree");
    let tree = |ui: &Ui| {
        ui.items
            .iter()
            .position(|i| matches!(i.kind, Kind::Tree(_)))
            .unwrap()
    };
    let initial = g.render();
    let i = tree(&initial);
    let select = initial.items[i]
        .event()
        .with(Input::Tree("Notes.txt".into(), None));
    g.dispatch(&select);
    let selected = g.render();
    assert_eq!(g.state.get("selected"), "Notes.txt");
    assert_eq!(
        selected.items[tree(&selected)].action,
        initial.items[i].action
    );
    g.dispatch(&Command::Reset.action());
    let reset = g.render();
    assert!(g.state.get("selected").is_empty());
    let j = tree(&reset);
    assert_ne!(
        reset.items[j].action,
        selected.items[tree(&selected)].action
    );
    assert!(reset.reuse_from(&selected)[j].is_none());
    g.dispatch(
        &reset.items[j]
            .event()
            .with(Input::Tree("Notes.txt".into(), None)),
    );
    assert_eq!(g.state.get("selected"), "Notes.txt");
}

#[test]
fn native_surface_source_includes_the_drawing_code() {
    let mut g = Gallery::open("ui.native");
    for tab in [Command::Rust, Command::Full] {
        g.dispatch(&tab.action());
        let code = g.clipboard_code();
        for name in [
            "native",
            "draw_surface",
            "landscape",
            "show_pixels",
            "release_pixels",
        ] {
            assert_eq!(code.matches(&format!("fn {name}(")).count(), 1, "{name}");
        }
    }
    let ui = g.paint();
    let surface = ui
        .items
        .iter()
        .position(|item| matches!(item.kind, Kind::NativeSurface(_)))
        .unwrap();
    let button = ui
        .items
        .iter()
        .position(|item| item.text == "Like")
        .unwrap();
    assert!(surface < button);
}

#[test]
fn examples_describe_the_surface_and_speak_the_alert() {
    let g = Gallery::open("ui.native");
    let ui = g.paint();
    let [surface] = ui.surface_accessibility.as_slice() else {
        panic!("one described surface")
    };
    assert_eq!(surface.surface, "landscape");
    assert_eq!(surface.role, SurfaceRole::Image);
    assert_eq!(surface.value, "The sun is still");

    let mut g = Gallery::open("ui.alert");
    assert!(g.paint().live_regions.is_empty());
    g.dispatch(&Command::Setting(2).action());
    let [region] = &g.paint().live_regions[..] else {
        panic!("one live region")
    };
    assert_eq!(region.politeness, Politeness::Assertive);
    assert!(region.text.starts_with("Connection interrupted\n"));
}

#[test]
fn the_sun_moves_only_in_a_shown_view_with_animate_on() {
    let view = |g: &mut Gallery| {
        let ui = g.paint();
        ui.items.iter().find_map(|item| match &item.kind {
            Kind::NativeSurface(name) => Some(name.clone()),
            _ => None,
        })
    };
    let mut g = Gallery::open("ui.native");
    g.interactive = true;
    assert_eq!(view(&mut g).as_deref(), Some("landscape"));
    g.dispatch(&Command::Setting(2).action());
    assert_eq!(view(&mut g).as_deref(), Some("moving"));
    assert!(!g.animating());

    // A handle that nothing draws into. Only its state is checked here.
    let handle = NativeHandle::Gtk(std::ptr::NonNull::dangling());
    let shown = |shown| Some((handle, 4, 4, 1., shown));
    g.moving_view = shown(true);
    assert!(g.animating());
    g.set_reduced_motion(true);
    assert!(!g.animating());
    g.set_reduced_motion(false);
    g.native_surface("moving", handle, SurfaceEvent::Visible(false));
    assert_eq!(g.moving_view, shown(false));
    assert!(!g.animating());
    g.native_surface("moving", handle, SurfaceEvent::Visible(true));
    assert!(g.animating());
}

#[test]
fn file_picker_takes_dropped_files_only_over_its_preview() {
    let mut g = Gallery::open("ui.file");
    assert!(g.accepts_file_drops());
    let paths: std::sync::Arc<[std::path::PathBuf]> = vec!["/a".into(), "/b".into()].into();
    let enter = |x| FileDragEvent::Enter {
        x,
        y: 300.,
        paths: paths.clone(),
    };
    assert!(!g.file_drag(enter(10.)));
    assert!(g.file_drag(enter(400.)));
    assert!(
        g.render()
            .items
            .iter()
            .any(|i| i.text == "Release to add: 2")
    );
    assert!(g.file_drag(FileDragEvent::Drop {
        x: 400.,
        y: 300.,
        paths: paths.clone(),
    }));
    assert_eq!(g.state.status, "Dropped items: 2");
    assert!(g.render().items.iter().any(|i| i.text == "Drop files here"));
    let mut other = Gallery::open("ui.button");
    assert!(!other.file_drag(enter(400.)));
}

#[test]
fn file_picker_hands_its_dialog_request_to_the_application() {
    let mut g = Gallery::open("ui.file");
    g.click_item(|item| item.text == "Save as");
    assert_eq!(g.take_file_dialog_request(), None);
    assert_eq!(g.state.status, "Dialog requested");
    g.interactive = true;
    g.click_item(|item| item.text == "Choose files");
    assert_eq!(g.take_file_dialog_request(), Some(FileDialog::open_files()));
    assert_eq!(g.take_file_dialog_request(), None);
    g.file_dialog_finished(&FileDialog::open_files(), Ok(None));
    assert_eq!(g.state.status, "Cancelled");
    for (label, dialog) in [
        ("Choose folders", FileDialog::folders()),
        ("Files or folders", FileDialog::files_and_folders()),
    ] {
        g.click_item(|item| item.text == label);
        assert_eq!(g.take_file_dialog_request(), Some(dialog));
    }
}

#[test]
fn cursor_shapes_follow_the_preview() {
    let ui = Gallery::open("ui.cursor").render();
    let shapes: Vec<_> = ui
        .cursors
        .iter()
        .map(|region| ui.cursor_at(region.rect[0] + 1, region.rect[1] + 1))
        .collect();
    assert_eq!(shapes.len(), 12);
    assert!(shapes.iter().all(Option::is_some));
    // The native example's panel covers part of its crosshair.
    let ui = Gallery::open("ui.native").render();
    let [x, y, _, h] = ui.cursors[0].rect;
    assert_eq!(ui.cursor_at(x + 1, y + 1), Some(Cursor::Crosshair));
    assert_eq!(ui.cursor_at(x + 20, y + h - 20), None);
}

#[test]
fn font_example_loads_a_chosen_file_and_shows_the_code() {
    let mut g = Gallery::open("ui.font");
    g.interactive = true;
    g.click_item(|item| item.text == "Load font file");
    assert_eq!(g.take_file_dialog_request(), Some(FileDialog::open_file()));
    let missing = vec![std::path::PathBuf::from("/no/such/font.ttf")];
    g.file_dialog_finished(&FileDialog::open_file(), Ok(Some(missing)));
    assert!(g.state.status.contains("font.ttf"), "{}", g.state.status);
    assert!(g.state.get("font.family").is_empty());
    g.file_dialog_finished(&FileDialog::open_file(), Ok(None));
    assert_eq!(g.state.status, "Cancelled");
    for tab in [Command::Rust, Command::Full] {
        g.dispatch(&tab.action());
        let code = g.clipboard_code();
        for name in ["font", "requested_dialog", "loaded_font"] {
            assert_eq!(code.matches(&format!("fn {name}(")).count(), 1, "{name}");
        }
    }
    // A local in the example must not pull in a helper that shares its name.
    g.dispatch(&Command::Rust.action());
    assert_eq!(g.clipboard_code().matches("\nfn ").count(), 3);
}

#[test]
fn gradient_example_keeps_its_colors_in_both_appearances() {
    let gradients = |dark| {
        let mut g = Gallery::open("ui.gradient");
        g.dark = dark;
        g.render()
            .items
            .into_iter()
            .filter_map(|item| match item.kind {
                Kind::Box(Fill::Gradient(gradient), radius) => Some((gradient, radius)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let light = gradients(false);
    assert_eq!(light.len(), 2);
    assert_eq!(light, gradients(true));
    assert!(light[0].0.opaque() && !light[1].0.opaque());
}

#[test]
fn menu_bar_example_sets_the_bar_and_receives_commands() {
    let mut g = Gallery::open("ui.menu_bar");
    assert!(g.menu_bar().is_none());
    g.click_item(|item| item.text == "Show menu bar");
    let bar = g.menu_bar().expect("menu bar");
    assert_eq!(bar.menus[0].title, "File");
    g.dispatch(&Command::Setting(0).action());
    assert_eq!(g.menu_bar().expect("menu bar").menus[0].title, "파일");
    g.menu_command("export");
    assert_eq!(g.state.status, "Menu command: export");
    g.click_item(|item| item.text == "Hide menu bar");
    assert!(g.menu_bar().is_none());
}

#[test]
fn the_title_bar_example_opens_a_blended_window() {
    let mut g = Gallery::open("ui.title_bar");
    g.interactive = true;
    g.window_ready(RedrawHandle::from_scheduler(|| {}));
    g.click_item(|item| item.text == "Open blended");
    let mut window = g.take_new_window().expect("a window");
    assert!(window.title_bar().is_none());
    let blended = window.blended_title_bar().expect("blended");
    assert!(!blended.hide_title);
    window.dispatch(&Action::message(()).id("title"));
    window.dispatch(&Action::message(()).id("tint"));
    let next = window.blended_title_bar().expect("blended");
    assert!(next.hide_title);
    assert_ne!(next.fill, blended.fill);
}

#[test]
fn popup_and_title_bar_examples_open_their_window() {
    for id in ["ui.popup_window", "ui.title_bar"] {
        let mut g = Gallery::open(id);
        g.click_item(|item| item.text.starts_with("Open "));
        assert!(g.take_new_window().is_none(), "{id}");
        assert_eq!(g.state.status, "Window requested");
        g.interactive = true;
        g.window_ready(RedrawHandle::from_scheduler(|| {}));
        g.click_item(|item| item.text.starts_with("Open "));
        let window = g.take_new_window().expect(id);
        assert!(g.take_new_window().is_none());
        assert_eq!(window.popup().is_some(), id == "ui.popup_window");
        assert_eq!(window.title_bar().is_some(), id == "ui.title_bar");
        assert!(!window.render().drag_regions.is_empty());
        g.tab = CodeTab::Full;
        let source = g.source();
        let helpers: Vec<_> = source
            .lines()
            .filter_map(|line| {
                line.strip_prefix("fn ")
                    .or_else(|| line.strip_prefix("pub(super) fn "))
                    .and_then(|line| line.split_once('('))
            })
            .map(|(name, _)| name)
            .collect();
        assert_eq!(helpers, [g.demo().name, "requested_window"]);
    }
}

#[test]
fn the_animation_follows_frame_time_and_reduced_motion() {
    use std::time::Duration;
    let mut g = Gallery::open("ui.animation");
    g.interactive = true;
    let play = |g: &mut Gallery| {
        let ui = g.render();
        let item = ui.items.iter().find(|it| it.text == "Play").unwrap();
        g.dispatch(&item.event());
        assert!(g.wants_animation_frames());
    };
    let frame = |ms, reduced_motion| AnimationFrame {
        elapsed: Duration::from_millis(ms),
        delta: Duration::from_millis(ms),
        reduced_motion,
    };
    play(&mut g);
    assert!(g.animation_frame(frame(100, false)));
    assert_eq!(g.state.get("motion.progress"), "250");
    g.animation_frame(frame(900, false));
    assert_eq!(g.state.get("motion.progress"), "1000");
    assert!(!g.wants_animation_frames());

    play(&mut g);
    g.animation_frame(frame(0, true));
    assert_eq!(g.state.get("motion.progress"), "1000");
    assert!(!g.wants_animation_frames());

    // A wake renders only when a thread finished something new.
    assert!(g.woken());
    assert!(!g.woken());
    g.motion
        .finished
        .fetch_add(1, std::sync::atomic::Ordering::Release);
    assert!(g.woken());
    assert_eq!(g.state.get("motion.done"), "1");
    g.dispatch(&Command::Reset.action());
    assert!(!g.wants_animation_frames());
}

#[test]
fn scroll_example_reports_its_range_and_requests_positions() {
    let mut g = Gallery::open("ui.scroll");
    let start = Some(ScrollRequest::to("tasks", 0., 0.));
    assert_eq!(g.take_scroll_request(), start);
    let mut ui = g.render();
    let base = ui
        .items
        .iter()
        .position(|item| item.text == "Last")
        .unwrap()
        + 1;
    assert_eq!(ui.scrolls[0].items.start, base);
    assert_eq!(ui.scrolls[0].rect, [442, 193 + 44, 480, 184]);
    assert_eq!(ui.items[base].rect, [442, 193 + 44, 462, 40]);

    // Another range renders, a small movement does not.
    let area = &mut ui.scrolls[0];
    assert!(!g.scrolled("source", area.position()));
    assert_eq!(g.state.get("scroll.visible"), "");
    assert!(!g.scrolled("tasks", area.position()));
    assert_eq!(g.state.get("scroll.visible"), "Tasks 1 to 4 of 12");
    area.offset = [0., 1.];
    assert!(!g.scrolled("tasks", area.position()));
    area.offset = [0., 50.];
    assert!(g.scrolled("tasks", area.position()));
    assert_eq!(g.state.get("scroll.visible"), "Tasks 2 to 5 of 12");
    let shown = |g: &Gallery| g.paint().items[0].text.clone();
    assert_eq!(shown(&g), "Tasks 2 to 5 of 12");

    g.click_item(|item| item.text == "Last");
    let last = g.take_scroll_request().unwrap();
    assert_eq!(g.take_scroll_request(), None);
    let ui = g.render();
    let (_, offset) = ui.resolve_scroll(&last).unwrap();
    assert_eq!(offset, [0., 380.]);
    g.dispatch(&Command::Variant(1).action());
    let ui = g.render();
    assert_eq!(ui.scrolls[0].axes, ScrollAxes::Horizontal);
    assert_eq!(shown(&g), "Tasks 1 to 3 of 12");
    assert!(!g.scrolled("tasks", ui.scrolls[0].position()));
    let mut position = ui.scrolls[0].position();
    position.offset = [192., 0.];
    assert!(g.scrolled("tasks", position));
    g.dispatch(&Command::Variant(1).action());
    assert_eq!(shown(&g), "Tasks 2 to 4 of 12");
    g.dispatch(&Command::Reset.action());
    assert_eq!(g.take_scroll_request(), start);
    assert_eq!(shown(&g), "Tasks 1 to 4 of 12");
    g.dispatch(&Command::Go("ui.scroll").action());
    assert_eq!(shown(&g), "Tasks 1 to 4 of 12");
    g.dispatch(&Command::Setting(0).action());
    assert_eq!(shown(&g), "Tasks 1 to 3 of 12");
    let mut small = g.render().scrolls[0].position();
    assert!(!g.scrolled("tasks", small));
    small.viewport[1] = 96;
    assert!(g.scrolled("tasks", small));
    assert_eq!(shown(&g), "Tasks 1 to 2 of 12");

    for tab in [Command::Rust, Command::Full] {
        g.dispatch(&tab.action());
        let code = g.clipboard_code();
        for name in [
            "scroll",
            "task",
            "requested_scroll",
            "visible_tasks",
            "first_tasks",
            "task_viewport",
        ] {
            assert_eq!(code.matches(&format!("fn {name}(")).count(), 1, "{name}");
        }
    }
}

#[test]
fn form_example_offers_keys_and_a_focusable_surface_when_chosen() {
    let mut g = Gallery::open("ui.form");
    let ui = g.render();
    assert!(ui.event_fields.is_empty() && ui.focusable_surfaces.is_empty());
    g.dispatch(&Command::Setting(1).action());
    let ui = g.render();
    assert!(ui.reports_field_events("forms.name"));
    assert!(ui.focus_target("keys").is_some());
    let press = FieldKeyPress {
        key: FieldKey::Escape,
        modifiers: Modifiers::default(),
    };
    assert!(g.field_key("forms.name", press));
    assert_eq!(g.state.status, "Key in forms.name: Escape");
    g.field_focus_changed("forms.name", false);
    assert_eq!(g.state.status, "forms.name lost the focus");
    g.dispatch(&Command::Full.action());
    assert!(g.source().contains("field_events"));
}

#[test]
fn input_examples_report_while_typing_when_chosen() {
    for (id, key, setting) in [
        ("ui.field", "name", 2),
        ("ui.password", "secret", 2),
        ("ui.lines", "forms.lines", 1),
    ] {
        let mut g = Gallery::open(id);
        assert!(!g.render().edits_while_typing(key), "{id}");
        g.dispatch(&Command::Setting(setting).action());
        g.edit(key, "한글".into());
        let ui = g.render();
        assert!(ui.edits_while_typing(key), "{id}");
        let count = format!("Characters: {}", g.value(key).chars().count());
        assert!(ui.items.iter().any(|item| item.text == count), "{id}");
        g.dispatch(&Command::Full.action());
        assert!(g.source().contains("edit_while_typing"), "{id}");
    }
}

#[test]
fn the_preview_shows_fading_tooltips_and_vectors() {
    let mut g = Gallery::open("ui.button");
    assert!(g.render().opacities.is_empty());
    g.dispatch(&Command::Setting(2).action());
    let ui = g.render();
    assert!(!ui.opacities.is_empty() && !ui.tooltips.is_empty());

    let mut g = Gallery::open("ui.icons");
    g.dispatch(&Command::Setting(2).action());
    assert!(!g.render().vectors.is_empty());
}

#[test]
fn tabs_settings_and_buttons_do_not_overlap_on_any_page() {
    for demo in catalog() {
        let g = Gallery::open(demo.id);
        let ui = g.render();
        // Above and below the preview, which the demo lays out itself.
        let controls: Vec<_> = ui
            .items
            .iter()
            .enumerate()
            // A scroll area clips its rows.
            .filter(|(i, _)| ui.scroll_of(*i).is_none())
            .map(|(_, item)| item)
            .filter(|item| matches!(item.kind, Kind::Btn(_) | Kind::Check(_)))
            .filter(|item| item.rect[1] < 183 || item.rect[1] >= 426)
            .collect();
        for (i, a) in controls.iter().enumerate() {
            if matches!(a.kind, Kind::Check(_)) {
                // A native check box grows past a rectangle that is too narrow.
                let need = 30 + 7 * a.text.len() as i32;
                assert!(a.rect[2] >= need, "{}: {}", demo.id, a.text);
            }
            for b in &controls[i + 1..] {
                let ([x, y, w, h], [p, q, r, s]) = (a.rect, b.rect);
                assert!(
                    x + w <= p || p + r <= x || y + h <= q || q + s <= y,
                    "{}: {} overlaps {}",
                    demo.id,
                    a.text,
                    b.text
                );
            }
        }
    }
}

#[test]
fn optional_controls_fit_the_preview_and_their_labels() {
    for id in ["ui.form", "ui.states"] {
        let mut g = Gallery::open(id);
        for index in 0..g.demo().settings().len() {
            g.dispatch(&Command::Setting(index).action());
        }
        for [x, y, w, h] in frames(&g.paint()) {
            assert!(x >= 0 && y >= 0 && x + w <= 760 && y + h <= 248, "{id}");
        }
    }
    // Windows cuts a label off unless the box and its gap have room.
    let ui = Gallery::open("ui.states").compose();
    let groups = ui.items.iter().find(|item| item.text == "Groups").unwrap();
    assert_eq!(groups.rect[2], 40 + 7 * 6);
}

#[test]
fn undo_returns_to_the_text_the_notes_opened_with() {
    let mut g = Gallery::open("ui.lines");
    let opened = g.state.get("forms.lines").to_owned();
    let history = onbit_ui::forms::EditHistory::new("forms.history");
    history.commit(&mut g.state, "Edited".into());
    history.shift(&mut g.state, false);
    assert!(!opened.is_empty());
    assert_eq!(history.current(&g.state), opened);
}

#[test]
fn the_long_list_of_the_look_example_opens_over_its_area() {
    let mut g = Gallery::open("ui.look");
    g.click_item(|item| item.action == "look.city:toggle");
    let mut ui = g.render();
    assert!(ui.popups.is_empty(), "the list waits for the window");
    ui.place_lists(&Ui::default(), g.size());
    let list = &ui.items[ui.popups[0].clone()];
    let options = |item: &&Item| item.action.starts_with("look.city:pick:");
    assert_eq!(list.iter().filter(options).count(), 16);
    // A box over the page, with the rows in an area of its own.
    let box_ = list[0].rect;
    assert!(box_[3] <= 212 && box_[1] + box_[3] <= g.size().1);
    let area = ui.scrolls.iter().find(|a| a.key == "look.city:list");
    assert!(area.unwrap().content[1] > box_[3]);
    let oslo = list.iter().find(|item| item.text == "Oslo").unwrap();
    g.dispatch(&oslo.event());
    assert_eq!(g.state.get("look.city"), "Oslo");
    assert!(g.render().lists.is_empty());
}

#[test]
fn the_text_input_moves_while_typing_and_keeps_its_view() {
    let mut gallery = Gallery::open("ui.field");
    gallery.dispatch(&Command::Setting(2).action());
    let field = |ui: &Ui| {
        let found = ui.items.iter().position(|item| item.action == "name");
        found.expect("the input")
    };
    let before = gallery.paint();
    gallery.edit("name", "ab".into());
    let after = gallery.paint();
    let (old, new) = (field(&before), field(&after));
    assert_ne!(before.items[old].rect, after.items[new].rect);
    assert_eq!(after.reuse_from(&before)[new], Some(old));
}

#[test]
fn pictures_show_both_formats_and_copy_their_sources() {
    let mut gallery = Gallery::open("ui.pictures");
    let pictures = |ui: Ui| {
        ui.items
            .into_iter()
            .filter_map(|item| match item.kind {
                Kind::Image(raster) => Some((item.rect, raster.is_decoration())),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let fitted = pictures(gallery.paint());
    assert_eq!(fitted.len(), 2);
    assert!(
        fitted
            .iter()
            .all(|(r, decoration)| r[2..] == [240, 160] && !decoration)
    );
    gallery.dispatch(&Command::Setting(0).action());
    gallery.dispatch(&Command::Setting(1).action());
    assert!(
        pictures(gallery.paint())
            .iter()
            .all(|(r, d)| r[2..] == [320, 160] && *d)
    );
    gallery.dispatch(&Command::Full.action());
    let source = gallery.clipboard_code();
    for fragment in [
        "Image::from_png",
        "Image::from_svg",
        "ImageFit::Stretch",
        "ui.image(",
        "<linearGradient",
        "feDropShadow",
    ] {
        assert!(source.contains(fragment), "{fragment}");
    }
}

#[test]
fn gallery_sunset_renders_on_the_worker() {
    let mut ui = Ui::default();
    let art = showcase::sunset();
    ui.image([0, 0, 120, 80], art, media::ImageFit::Contain, "Sunset");
    let (tx, rx) = std::sync::mpsc::channel();
    let wake = RedrawHandle::from_scheduler(move || {
        let _ = tx.send(());
    });
    ui.resolve_images(2., &wake);
    if matches!(&ui.items[0].kind,Kind::Image(r) if r.dimensions()==(1,1)) {
        rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        ui.resolve_images(2., &wake);
    }
    let Kind::Image(sky) = &ui.items[0].kind else {
        panic!()
    };
    assert_eq!(sky.dimensions(), (240, 160));
    assert_eq!(sky.pixel(156, 56), Some(0xffefbf));
    assert_ne!(sky.pixel(10, 5), sky.pixel(10, 55));
    assert_eq!(sky.pixel(210, 145), Some(0x133651));
}

#[test]
fn rust_colors_in_all_source_tabs_leave_copy_unchanged() {
    let mut gallery = Gallery::open("ui.pictures");
    for tab in [Command::Rust, Command::Full, Command::Theme] {
        gallery.dispatch(&tab.action());
        let source = gallery.clipboard_code();
        let ui = gallery.render();
        let labels = &ui.items[code_area(&ui).items.clone()];
        assert!(labels.iter().any(|item| item.syntax.is_some()));
        assert_eq!(gallery.clipboard_code(), source);
    }
}

#[test]
fn tooltip_opens_and_closes_on_the_first_hover_event() {
    let mut gallery = Gallery::open("ui.tooltip");
    let ui = gallery.render();
    let leave = ui
        .gestures
        .iter()
        .find_map(|g| match g {
            onbit_ui::Gesture::Hover { enter, leave } if enter == "surfaces.open" => {
                Some(leave.clone())
            }
            _ => None,
        })
        .unwrap();
    let trigger = ui
        .items
        .iter()
        .find(|item| item.action == "surfaces.open")
        .unwrap();
    gallery.dispatch(&trigger.event());
    assert!(
        gallery
            .render()
            .items
            .iter()
            .any(|item| item.text == "Duplicate document")
    );
    gallery.dispatch(&leave);
    assert!(
        !gallery
            .render()
            .items
            .iter()
            .any(|item| item.text == "Duplicate document")
    );
}

#[test]
fn file_list_resets_interaction_on_settings_and_reset() {
    assert!(Gallery::open("ui.button").file_rows.is_none());
    let mut g = Gallery::open("ui.rows");
    assert_eq!(g.rows.len(), 10_000);
    assert_eq!(g.rows.selection(), ["1", "2"]);
    g.rows.set_focused(true);
    g.rows.select(["9999"]);
    g.state.set("setting.0", "1");
    g.new_rows();
    assert!(!g.rows.focused());
    assert_eq!(g.rows.selection(), ["1"]);
    assert_eq!(g.rows.cursor(), Some("1"));
    g.reset();
    assert_eq!(g.rows.selection(), ["1", "2"]);
    assert!(g.file_rows.as_ref().unwrap().selection().is_empty());
}
