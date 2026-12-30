use super::*;
use crate::Kind;

/// Rows of 22 and 42 units in turn, in a view of 200 units.
fn list(count: usize) -> RowList {
    let mut list = RowList::new("files").draggable(true);
    list.set_rows((0..count).map(|i| (format!("r{i}"), 22 + 20 * (i % 2) as i32)));
    list
}

fn show(list: &RowList) -> Ui {
    let mut ui = Ui::default();
    list.show(&mut ui, [10, 20, 300, 200], |ui, rect, row| {
        ui.text(rect, row.key, crate::Style::Body);
        format!("File {}", row.index)
    });
    ui
}

fn buttons(ui: &Ui) -> Vec<&str> {
    ui.items
        .iter()
        .filter(|item| matches!(item.kind, Kind::Btn(_)))
        .map(|item| item.action.as_str())
        .collect()
}

fn view(list: &mut RowList, offset: f64) -> bool {
    let position = ScrollPosition {
        offset: [0., offset],
        viewport: [300, 200],
        content: [300, list.content()],
    };
    list.scrolled("files", position)
}

fn send(list: &mut RowList, action: RowAction) -> Option<RowEvent> {
    let response = list.dispatch(&Action::message(action).id("files"));
    assert!(response.handled);
    response.event
}

fn press(list: &mut RowList, row: &str, modifiers: Modifiers) -> Option<RowEvent> {
    let row = Some(row.to_owned());
    let event = send(
        list,
        RowAction::Press {
            row,
            modifiers,
            clicks: 1,
        },
    );
    send(list, RowAction::Release([0, 0], [0, 0]));
    event
}

fn key(list: &mut RowList, code: &'static str, modifiers: Modifiers) -> Response {
    list.window_event(&WindowEvent::Key {
        code,
        pressed: true,
        repeat: false,
        modifiers,
    })
}

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    meta: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
/// Command on macOS, Control elsewhere.
const ADD: Modifiers = if cfg!(target_os = "macos") {
    Modifiers { meta: true, ..NONE }
} else {
    Modifiers {
        control: true,
        ..NONE
    }
};

#[test]
fn ten_thousand_rows_create_only_those_in_view() {
    let mut list = list(10_000);
    let ui = show(&list);
    assert_eq!(ui.scrolls[0].content, [300, 320_002]);
    // Seven rows fill 200 units. At the start only the trailing buffer fits.
    assert_eq!(buttons(&ui).len(), 7 + OVERSCAN);
    assert_eq!(ui.items.len(), 2 * (7 + OVERSCAN));
    assert!(!view(&mut list, 0.));
    // Within the rows that exist no render is needed.
    assert!(!view(&mut list, (OVERSCAN * 32) as f64));
    assert!(view(&mut list, 160_000.));
    let ui = show(&list);
    let shown = buttons(&ui);
    let expected = (5000 - OVERSCAN..5007 + OVERSCAN)
        .map(|i| format!("files/r{i}"))
        .collect::<Vec<_>>();
    assert_eq!(shown, expected);
    let row = ui.items.iter().find(|i| i.action == "files/r5000").unwrap();
    assert_eq!(row.rect, [10, 20 + 160_002, 300, 20]);
    // The end of the content.
    assert!(view(&mut list, 319_802.));
    let ui = show(&list);
    assert_eq!(buttons(&ui).last(), Some(&"files/r9999"));
    assert!(buttons(&ui).len() <= 7 + OVERSCAN);
    // Another area is none of the list's business.
    assert!(!list.scrolled("other", ui.scrolls[0].position()));
}

#[test]
fn initial_file_rows_keep_their_buffered_accessibility_actions() {
    let mut list = RowList::new("files");
    list.set_rows((0..10_000).map(|i| (i.to_string(), if i % 3 == 0 { 52 } else { 34 })));
    let ui = show(&list);
    // Five rows intersect the viewport. Keep the next four addressable
    // before the first scroll, including the two furthest from the edge.
    for i in 5..9 {
        let id = format!("files/{i}");
        let index = ui
            .items
            .iter()
            .position(|item| item.action == id)
            .unwrap_or_else(|| panic!("missing action {id}"));
        assert_eq!(
            ui.accessible_name(index),
            format!("File {i}, {} of 10000", i + 1)
        );
    }
}

#[test]
fn overscan_follows_motion_without_growing_the_window() {
    let mut list = list(1000);
    show(&list);
    assert!(view(&mut list, 192.));
    let down = show(&list);
    assert_eq!(buttons(&down).len(), 7 + 2 * OVERSCAN);
    // Alternating heights total 64 points per pair. Advance almost all
    // the way through the directional buffer without needing new rows.
    let advance = (2 * OVERSCAN - 2) as f64 * 32.;
    assert!(!view(&mut list, 192. + advance));
    assert!(view(&mut list, 576.));
    show(&list);
    assert!(view(&mut list, 384.));
    let up = show(&list);
    assert_eq!(buttons(&up).len(), 7 + 2 * OVERSCAN);
    assert!(!view(&mut list, 384. - advance));
    assert!(view(&mut list, 0.));
}

#[test]
fn reversing_at_either_edge_reuses_the_buffered_rows() {
    let mut list = RowList::new("files");
    list.set_uniform_rows(100, 20);
    assert_eq!(buttons(&show(&list)).len(), 10 + OVERSCAN);
    for (jump, approach, edge, first) in [(240., 120., 0., 0), (1560., 1680., 1800., 82)] {
        assert!(view(&mut list, jump));
        show(&list);
        assert!(view(&mut list, approach));
        let near = show(&list);
        assert!(!view(&mut list, edge));
        // An unrelated redraw at the limit must not throw those rows away.
        let at_edge = show(&list);
        let expected = (first..first + 10 + 2 * OVERSCAN)
            .map(|i| format!("files/{i}"))
            .collect::<Vec<_>>();
        assert_eq!(buttons(&near), expected);
        assert_eq!(buttons(&at_edge), expected);
        assert!(!view(&mut list, approach));
    }
    // A replacement list must never address the previous tail.
    list.set_uniform_rows(3, 20);
    assert_eq!(buttons(&show(&list)), ["files/0", "files/1", "files/2"]);
}

#[test]
fn fast_reversals_keep_every_partially_visible_row_and_its_spoken_name() {
    let mut list = list(200);
    let mut ui = show(&list);
    for y in [
        0., 21.75, 64.25, 191.5, 369., 201., 32., 6202., 6002.5, 6202., 0.,
    ] {
        if view(&mut list, y) {
            ui = show(&list);
        }
        assert!(buttons(&ui).len() <= 8 + 2 * OVERSCAN);
        // Compute intersections independently of the list's binary search.
        let mut top = 0.;
        for i in 0..200 {
            let bottom = top + if i % 2 == 0 { 22. } else { 42. };
            if top + 2. < y + 200. && bottom > y {
                let key = format!("files/r{i}");
                let index = ui
                    .items
                    .iter()
                    .position(|item| item.action == key)
                    .unwrap_or_else(|| panic!("missing row {i} at {y}"));
                assert_eq!(ui.items[index].rect[1], 22 + top as i32);
                assert_eq!(
                    ui.accessible_name(index),
                    format!("File {i}, {} of 200", i + 1)
                );
            }
            top = bottom;
        }
    }
}

#[test]
fn rows_in_view_keep_their_place() {
    let mut list = list(100);
    show(&list);
    view(&mut list, 330.);
    // Row 10 starts at 320.
    assert_eq!(list.take_scroll_request(), None);
    let rows = |list: &RowList| -> Vec<(String, i32)> {
        (0..list.len())
            .map(|i| {
                (
                    list.rows.key(i).into_owned(),
                    list.rows.top(i + 1) - list.rows.top(i),
                )
            })
            .collect()
    };
    let mut next = rows(&list);
    next.insert(0, ("new".into(), 50));
    next[1].1 = 30;
    list.set_rows(next.clone());
    assert_eq!(list.offset(), 388.);
    assert_eq!(
        list.take_scroll_request(),
        Some(ScrollRequest::to("files", 0., 388.))
    );
    // Changes below the view move nothing.
    next.push(("end".into(), 40));
    list.set_rows(next.clone());
    assert_eq!(list.take_scroll_request(), None);
    // The anchor goes: the next row does not move on the screen.
    next.retain(|(key, _)| key != "r10");
    list.set_rows(next.clone());
    assert_eq!(list.offset(), 388. - 22.);
    assert_eq!(list.index_of("r11"), Some(11));
    // Shorter content cannot keep the place.
    list.set_rows([("r0", 30)]);
    assert_eq!(list.offset(), 0.);
}

#[test]
#[should_panic(expected = "repeated")]
fn keys_are_unique() {
    RowList::new("files").set_rows([("a", 30), ("a", 30)]);
}

#[test]
fn clicks_select_one_a_range_or_more() {
    let mut list = list(20);
    show(&list);
    assert_eq!(press(&mut list, "r2", NONE), Some(RowEvent::Selection));
    assert_eq!(press(&mut list, "r2", NONE), None);
    press(&mut list, "r5", SHIFT);
    assert_eq!(list.selection(), ["r2", "r3", "r4", "r5"]);
    press(&mut list, "r3", ADD);
    assert_eq!(list.selection(), ["r2", "r4", "r5"]);
    press(&mut list, "r9", ADD);
    let both = Modifiers { shift: true, ..ADD };
    press(&mut list, "r7", both);
    assert_eq!(list.selection(), ["r2", "r4", "r5", "r7", "r8", "r9"]);
    // A press on a selected row keeps the others until the release.
    let row = Some("r4".to_owned());
    let down = RowAction::Press {
        row,
        modifiers: NONE,
        clicks: 1,
    };
    assert_eq!(send(&mut list, down), None);
    assert_eq!(list.selection().len(), 6);
    let up = send(&mut list, RowAction::Release([20, 30], [10, 10]));
    assert_eq!(up, Some(RowEvent::Selection));
    assert_eq!(list.selection(), ["r4"]);
    // Beside the rows.
    let beside = RowAction::Press {
        row: None,
        modifiers: NONE,
        clicks: 1,
    };
    assert_eq!(send(&mut list, beside), Some(RowEvent::Selection));
    assert!(list.selection().is_empty());

    let mut double = RowAction::Press {
        row: Some("r1".into()),
        modifiers: NONE,
        clicks: 2,
    };
    let event = send(&mut list, double.clone());
    assert_eq!(event, Some(RowEvent::Activate("r1".into())));
    // A repeated report of a press does not toggle again.
    let RowAction::Press {
        modifiers, clicks, ..
    } = &mut double
    else {
        unreachable!()
    };
    (*modifiers, *clicks) = (ADD, 0);
    assert_eq!(send(&mut list, double), None);
    assert_eq!(list.selection(), ["r1"]);

    let mut single = list.clone().multiple(false);
    press(&mut single, "r4", SHIFT);
    press(&mut single, "r6", ADD);
    assert_eq!(single.selection(), ["r6"]);
}

#[test]
fn keys_move_extend_and_reveal() {
    let mut list = list(100);
    show(&list);
    view(&mut list, 0.);
    assert!(!key(&mut list, "ArrowDown", NONE).handled);
    list.set_focused(true);
    key(&mut list, "ArrowDown", NONE);
    assert_eq!(list.selection(), ["r0"]);
    key(&mut list, "ArrowDown", NONE);
    key(&mut list, "ArrowDown", SHIFT);
    key(&mut list, "ArrowDown", SHIFT);
    assert_eq!(list.selection(), ["r1", "r2", "r3"]);
    key(&mut list, "ArrowUp", SHIFT);
    assert_eq!(list.selection(), ["r1", "r2"]);
    assert_eq!(list.cursor(), Some("r2"));

    key(&mut list, "End", NONE);
    assert_eq!(list.cursor(), Some("r99"));
    // Its end and the gap after it.
    assert_eq!(list.offset(), 3002.);
    assert!(list.take_scroll_request().is_some());
    assert!(buttons(&show(&list)).contains(&"files/r99"));
    key(&mut list, "Home", SHIFT);
    assert_eq!(list.selection().len(), 100);
    assert_eq!(list.offset(), 0.);

    key(&mut list, "Home", NONE);
    key(&mut list, "PageDown", NONE);
    // 200 units less the row of 22 reach row 5.
    assert_eq!(list.cursor(), Some("r5"));
    key(&mut list, "PageUp", NONE);
    assert_eq!(list.cursor(), Some("r0"));
    let top = key(&mut list, "ArrowUp", NONE);
    assert!(top.handled && top.event.is_none());
    let enter = key(&mut list, "Enter", NONE);
    assert_eq!(enter.event, Some(RowEvent::Activate("r0".into())));

    let all = key(&mut list, "KeyA", ADD);
    assert_eq!(all.event, Some(RowEvent::Selection));
    assert_eq!(list.selection().len(), 100);
    // The layout decides which key is A.
    press(&mut list, "r0", NONE);
    list.key_value(Some("q"));
    assert!(!key(&mut list, "KeyA", ADD).handled);
    list.key_value(Some("a"));
    assert!(key(&mut list, "KeyQ", ADD).handled);
    // A Hangul layout gives no Latin letter.
    press(&mut list, "r0", NONE);
    list.key_value(Some("ㅁ"));
    assert!(key(&mut list, "KeyA", ADD).handled);

    let other = list.dispatch(&Action::none().id("save"));
    assert!(!other.handled && !list.focused());
    assert!(!key(&mut list, "ArrowDown", NONE).handled);
    // Activating the button of a row, as a screen reader does.
    let id = Action::message(RowAction::Activate("r3".into())).id("files/r3");
    assert!(list.dispatch(&id).handled);
    assert!(list.focused());
    assert_eq!(list.selection(), ["r3"]);
}

#[test]
fn drags_show_and_report_a_target() {
    let mut list = list(100);
    show(&list);
    view(&mut list, 0.);
    // Rows start at 0, 22, 64, 86, 128.
    press(&mut list, "r0", NONE);
    press(&mut list, "r1", SHIFT);
    let down = RowAction::Press {
        row: Some("r1".into()),
        modifiers: NONE,
        clicks: 1,
    };
    send(&mut list, down.clone());
    // In the window, and from the corner of the list.
    let at = |y: i32| ([50, 20 + y], [40, y]);
    let drag_to = |y| RowAction::Drag(at(y).0, at(y).1);
    let release = |y| RowAction::Release(at(y).0, at(y).1);
    let drag = send(&mut list, drag_to(100));
    let keys = vec!["r0".to_owned(), "r1".to_owned()];
    assert_eq!(
        drag,
        Some(RowEvent::Drag {
            keys: keys.clone(),
            x: 50,
            y: 120
        })
    );
    let before = |key: &str| Some(DropTarget::Before(Some(key.into())));
    assert_eq!(list.drop_target(), before("r3"));
    let line = show(&list)
        .items
        .iter()
        .find(|i| i.kind == Kind::Box(Fill::Blue, 0))
        .map(|i| i.rect);
    assert_eq!(line, Some([10, 20 + 86, 300, 2]));
    // Among the dragged rows nothing would move.
    send(&mut list, drag_to(10));
    assert_eq!(list.drop_target(), None);
    send(&mut list, drag_to(68));
    assert_eq!(list.drop_target(), None);
    let drop = send(&mut list, release(110));
    assert_eq!(
        drop,
        Some(RowEvent::Drop {
            keys,
            x: 50,
            y: 130,
            target: before("r4")
        })
    );
    assert_eq!(list.selection(), ["r0", "r1"]);
    assert_eq!(list.drop_target(), None);

    // Cancelled by Escape, the release reports nothing.
    send(&mut list, down);
    send(&mut list, drag_to(100));
    let escape = key(&mut list, "Escape", NONE);
    assert_eq!(escape.event, Some(RowEvent::DragCancelled));
    assert_eq!(send(&mut list, drag_to(90)), None);
    assert_eq!(send(&mut list, release(90)), None);

    let mut onto = list.clone().drop_mode(DropMode::Onto);
    show(&onto);
    assert_eq!(onto.drag_over(50, 90), Some(DropTarget::On("r2".into())));
    assert!(
        show(&onto)
            .items
            .iter()
            .any(|i| i.action == "files/r2" && i.kind == Kind::Btn(Button::ActiveRow))
    );
    assert_eq!(onto.drag_over(500, 90), None);
    onto.drag_leave();
    assert_eq!(onto.drop_target(), None);
}

#[test]
fn a_drag_at_an_edge_scrolls_by_time() {
    let mut list = list(100);
    show(&list);
    view(&mut list, 0.);
    let frame = AnimationFrame {
        elapsed: Duration::ZERO,
        delta: Duration::from_millis(20),
        reduced_motion: false,
    };
    list.drag_over(50, 120);
    assert!(!list.wants_animation_frames());
    // At the top there is nothing above.
    list.drag_over(50, 21);
    assert!(!list.wants_animation_frames());
    list.drag_over(50, 219);
    assert!(list.wants_animation_frames());
    assert!(list.animation_frame(frame));
    assert_eq!(list.offset(), 18.);
    assert!(list.take_scroll_request().is_some());
    list.drag_over(50, 21);
    assert!(list.animation_frame(frame));
    assert!(list.offset() < 18.);
    list.drag_leave();
    assert!(!list.animation_frame(frame));
}

#[test]
fn rows_say_their_place_and_selection() {
    let mut list = list(3);
    list.select(["r1"]);
    let ui = show(&list);
    let names: Vec<_> = (0..ui.items.len())
        .filter(|&i| matches!(ui.items[i].kind, Kind::Btn(_)))
        .map(|i| ui.accessible_name(i))
        .collect();
    assert_eq!(
        names,
        [
            "File 0, 1 of 3",
            "File 1, 2 of 3, selected",
            "File 2, 3 of 3"
        ]
    );
    let empty = RowList::new("none");
    let ui = show(&empty);
    assert!(ui.items.is_empty());
    assert_eq!(ui.scrolls.len(), 1);
}

#[test]
fn uniform_rows_match_custom_rows_and_keep_selection_when_replaced() {
    let mut rows = RowList::new("files");
    rows.set_uniform_rows(100_000, 48);
    assert!(matches!(rows.rows, Rows::Uniform { .. }));
    assert_eq!(rows.content(), 4_800_002);
    for invalid in ["", "01", "+1", "-0", "100000"] {
        assert_eq!(rows.index_of(invalid), None);
    }
    rows.select(["91", "8", "1"]);
    assert_eq!(rows.selection(), ["1", "8", "91"]);
    rows.set_focused(true);
    show(&rows);
    assert!(key(&mut rows, "End", NONE).handled);
    assert_eq!(rows.cursor(), Some("99999"));
    assert!(buttons(&show(&rows)).contains(&"files/99999"));
    rows.set_uniform_rows(100, 48);
    assert_eq!(rows.cursor(), None);
    assert!(rows.selection().is_empty());
    let mut custom = RowList::new("files");
    custom.set_rows((0..100).map(|i| (i.to_string(), 48)));
    for y in [0., 47.5, 48., 48.125, 1376., 4600.] {
        view(&mut custom, y);
        view(&mut rows, y);
        assert_eq!(rows.in_view(200), custom.in_view(200));
        assert_eq!(buttons(&show(&rows)), buttons(&show(&custom)));
    }
    rows.select(["99"]);
    rows.set_rows([("99", 48), ("91", 22)]);
    assert_eq!(rows.selection(), ["99"]);
    rows.set_uniform_rows(0, 0);
    assert!(rows.is_empty());
    assert!(buttons(&show(&rows)).is_empty());
}

#[test]
fn numbered_variable_heights_store_only_tops_and_keep_key_order() {
    let mut rows = RowList::new("files").multiple(true);
    rows.set_rows((0..10_000).map(|i| (i.to_string(), if i % 3 == 0 { 52 } else { 34 })));
    assert!(rows.rows.named().is_none());
    assert_eq!(rows.len(), 10_000);
    assert_eq!(rows.rows.top(3), 120);
    assert_eq!(rows.rows.top(9_999), 399_960);
    for bad in ["00", "+0", " 1", "-0", "10000", ""] {
        assert_eq!(rows.index_of(bad), None);
    }
    rows.select(["42", "8", "104"]);
    assert_eq!(rows.selection(), ["8", "42", "104"]);
    show(&rows);
    // Row 100 follows 33 groups of three and the tall row 99.
    view(&mut rows, 33. * 120. + 52. + 19.);
    let before = rows.offset();
    rows.set_rows((0..10_000).map(|i| (i.to_string(), if i % 3 == 0 { 52 } else { 34 })));
    assert_eq!(rows.offset(), before);
    assert_eq!(rows.take_scroll_request(), None);
    rows.set_uniform_rows(10_000, 48);
    assert_eq!(rows.offset(), 100. * 48. + 19.);
    assert_eq!(rows.selection(), ["8", "42", "104"]);
}

#[test]
fn named_rows_can_follow_numbered_keys_and_share_only_immutable_data() {
    let mut list = RowList::new("files").multiple(true);
    list.set_rows([
        ("0", 48),
        ("1", 34),
        ("02", 48),
        ("2", 34),
        ("+0", 48),
        ("문서", 32),
    ]);
    for (i, name) in ["0", "1", "02", "2", "+0", "문서"].into_iter().enumerate() {
        assert_eq!(list.index_of(name), Some(i));
        assert_eq!(list.rows.key(i), name);
    }
    assert_eq!(list.index_of("3"), None);
    list.select(["2", "02", "0"]);
    let mut copy = list.clone();
    let (Rows::Variable(a), Rows::Variable(b)) = (&copy.rows, &list.rows) else {
        panic!()
    };
    assert!(Arc::ptr_eq(a, b));
    copy.select(["1"]);
    copy.set_focused(true);
    assert_eq!(list.selection(), ["0", "02", "2"]);
    assert!(!list.focused());
    copy.set_rows([("문서", 34), ("1", 36)]);
    assert_eq!(copy.selection(), ["1"]);
    assert_eq!(list.index_of("문서"), Some(5));
    assert_eq!(copy.index_of("문서"), Some(0));
}

#[test]
#[should_panic(expected = "repeated")]
fn a_late_duplicate_still_matches_the_numbered_prefix() {
    RowList::new("files").set_rows([("0", 34), ("1", 34), ("2", 38), ("1", 24)]);
}

#[test]
fn sparse_named_selection_follows_moves_and_removals() {
    let mut list = RowList::new("files").multiple(true);
    list.set_rows((0..1000).map(|i| (format!("row-{i}"), 24)));
    assert!(list.selection().is_empty());
    list.select(["row-98", "row-2", "row-100", "row-777"]);
    assert_eq!(list.selection(), ["row-2", "row-98", "row-100", "row-777"]);
    list.set_rows((0..500).rev().map(|i| (format!("row-{i}"), 28)));
    assert_eq!(list.selection(), ["row-100", "row-98", "row-2"]);
}
