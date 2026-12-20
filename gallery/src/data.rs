use naru_ui::data::{
    Pagination, Selection, TableColumn, TreeNode, Viewport, grid_cell, horizontal_split,
    matches_query, move_item, tree_rows,
};
use naru_ui::{Button, Fill, State, Style, Ui};
use std::{cmp::Ordering, collections::BTreeSet};

pub const PAGES: &[(&str, &str)] = &[
    ("ui.datatable", "표와 검색"),
    ("ui.virtual", "가상 목록"),
    ("ui.tree", "트리"),
    ("ui.dock", "그리드와 도킹"),
    ("ui.charts", "차트와 산점도"),
];

const ROWS: usize = 100_000;
const VIEW_ROWS: usize = 14;
const PAGE_ROWS: usize = 6;
const SPLIT_RECT: [i32; 4] = [60, 118, 1000, 352];

struct Record {
    id: usize,
    name: &'static str,
    kind: &'static str,
    points: usize,
}

const RECORDS: [Record; 9] = [
    Record {
        id: 1,
        name: "가상 목록",
        kind: "데이터",
        points: 22,
    },
    Record {
        id: 2,
        name: "달력",
        kind: "입력",
        points: 14,
    },
    Record {
        id: 3,
        name: "라디오",
        kind: "입력",
        points: 9,
    },
    Record {
        id: 4,
        name: "사이드바",
        kind: "탐색",
        points: 27,
    },
    Record {
        id: 5,
        name: "알림",
        kind: "피드백",
        points: 6,
    },
    Record {
        id: 6,
        name: "차트",
        kind: "데이터",
        points: 31,
    },
    Record {
        id: 7,
        name: "트리",
        kind: "데이터",
        points: 31,
    },
    Record {
        id: 8,
        name: "팝오버",
        kind: "오버레이",
        points: 19,
    },
    Record {
        id: 9,
        name: "페이지 이동",
        kind: "탐색",
        points: 5,
    },
];

fn integer(s: &State, key: &str) -> usize {
    s.get(key).parse().unwrap_or_default()
}

fn selected(s: &State) -> Selection<usize> {
    let mut selection = Selection::default();
    for key in s
        .get("data.selection")
        .split(',')
        .filter_map(|key| key.parse().ok())
    {
        selection.toggle(key);
    }
    selection
}

fn records(s: &State) -> Vec<&'static Record> {
    let mut rows: Vec<_> = RECORDS
        .iter()
        .filter(|r| matches_query(s.get("data.table_query"), &[r.name, r.kind]))
        .collect();
    let col = s.get("data.sort");
    rows.sort_by(|a, b| {
        let order = match col {
            "kind" => a.kind.cmp(b.kind),
            "points" => a.points.cmp(&b.points),
            _ => a.name.cmp(b.name),
        };
        let order = if s.on("data.reverse") {
            order.reverse()
        } else {
            order
        };
        order.then(a.id.cmp(&b.id))
    });
    rows
}

fn table(s: &State, u: &mut Ui) {
    u.field(
        [60, 58, 364, 38],
        "이름 또는 분류로 검색",
        "data.query",
        false,
    );
    u.button([438, 58, 96, 38], "검색", "data:search", Button::Primary);
    u.button(
        [548, 58, 125, 38],
        "검색 지우기",
        "data:clear-search",
        Button::Normal,
    );
    let rows = records(s);
    let page = Pagination::new(rows.len(), PAGE_ROWS, integer(s, "data.page"));
    let selection = selected(s);
    u.text(
        [62, 111, 715, 30],
        format!("검색 결과 {}건 · 선택 {}건", rows.len(), selection.len()),
        Style::Muted,
    );
    if !selection.is_empty() {
        u.button(
            [928, 109, 132, 34],
            "선택 해제",
            "data:clear-selection",
            Button::Normal,
        );
    }
    let col = |label, key, action, width| TableColumn {
        label,
        sort_action: action,
        width,
        ordering: (s.get("data.sort") == key || (s.get("data.sort").is_empty() && key == "name"))
            .then_some(if s.on("data.reverse") {
                Ordering::Greater
            } else {
                Ordering::Less
            }),
    };
    u.table_header(
        [60, 156, 1000, 40],
        &[
            col("이름", "name", "data:sort:name", 430),
            col("분류", "kind", "data:sort:kind", 320),
            col("점수", "points", "data:sort:points", 250),
        ],
    );
    for (i, &row) in rows[page.range()].iter().enumerate() {
        let y = 201 + i as i32 * 51;
        u.table_row(
            [60, y, 1000, 37],
            &[
                (row.name, 430),
                (row.kind, 320),
                (&row.points.to_string(), 250),
            ],
            &format!("data:select:{}", row.id),
            selection.contains(&row.id),
        );
        u.panel([60, y + 41, 1000, 1], Fill::Line, 0);
    }
    if rows.is_empty() {
        u.text([72, 215, 650, 42], "검색 결과 없음", Style::Muted);
    }
    u.page_controls([60, 540, 540, 40], page, "data:page:");
}

fn viewport(s: &State) -> Viewport {
    Viewport::new(ROWS, integer(s, "data.first"), VIEW_ROWS)
}

fn virtual_list(s: &State, u: &mut Ui) {
    u.gestures
        .push(naru_ui::Gesture::Wheel("data:scroll:".into()));
    let view = viewport(s);
    let range = view.range();
    u.text(
        [60, 58, 580, 38],
        format!("{} ~ {}번째 행 / 100,000행", range.start + 1, range.end),
        Style::Heading,
    );
    for (i, (title, event)) in [
        ("맨 처음", "data:jump:0"),
        ("한 행 위로", "data:scroll:-1"),
        ("한 화면 위로", "data:scroll:-14"),
        ("한 화면 아래로", "data:scroll:14"),
        ("한 행 아래로", "data:scroll:1"),
        ("맨 끝", "data:jump:99999"),
    ]
    .iter()
    .enumerate()
    {
        u.button(
            [60 + i as i32 * 130, 109, 121, 36],
            *title,
            *event,
            Button::Normal,
        );
    }
    u.field(
        [855, 109, 205, 36],
        "이동할 행 번호",
        "data.row_number",
        false,
    );
    u.panel([60, 159, 1000, 434], Fill::Card, 8);
    u.data_list([72, 164, 970, 420], 30, view, |index| {
        (
            format!("항목 {:06}", index + 1),
            format!("data:row:{index}"),
            s.get("data.row_selected").parse().ok() == Some(index),
        )
    });
    let first = range.start as f64 / (ROWS - VIEW_ROWS) as f64;
    u.progress([60, 612, 1000, 14], first);
}

fn branch(
    key: &'static str,
    label: &str,
    children: Vec<TreeNode<&'static str>>,
) -> TreeNode<&'static str> {
    TreeNode {
        key,
        label: label.to_owned(),
        children,
    }
}

fn tree_model() -> Vec<TreeNode<&'static str>> {
    vec![
        branch(
            "projects",
            "프로젝트",
            vec![
                branch(
                    "desktop",
                    "데스크톱",
                    vec![
                        branch("windows", "Windows", vec![]),
                        branch("mac", "macOS", vec![]),
                        branch("linux", "Linux", vec![]),
                    ],
                ),
                branch("docs", "문서", vec![branch("guide", "시작 안내", vec![])]),
            ],
        ),
        branch(
            "artifacts",
            "산출물",
            vec![
                branch("reports", "검증 보고서", vec![]),
                branch("assets", "자산", vec![]),
            ],
        ),
    ]
}

fn tree(s: &State, u: &mut Ui) {
    let expanded: BTreeSet<_> = s
        .get("data.expanded")
        .split(',')
        .filter(|v| !v.is_empty())
        .collect();
    u.button(
        [60, 58, 132, 36],
        "모두 펼치기",
        "data:tree-expand",
        Button::Normal,
    );
    u.button(
        [206, 58, 132, 36],
        "모두 접기",
        "data:tree-collapse",
        Button::Normal,
    );
    let model = tree_model();
    for (i, (depth, node)) in tree_rows(&model, &expanded).enumerate() {
        let y = 115 + i as i32 * 43;
        let indent = 60 + depth as i32 * 28;
        if !node.children.is_empty() {
            u.button(
                [indent, y, 73, 34],
                if expanded.contains(node.key) {
                    "접기"
                } else {
                    "펼치기"
                },
                format!("data:branch:{}", node.key),
                Button::Plain,
            );
        }
        u.button(
            [indent + 84, y, 640, 34],
            &node.label,
            format!("data:tree:{}", node.key),
            if s.get("data.tree_selection") == node.key {
                Button::Selected
            } else {
                Button::Row
            },
        );
    }
}

const CARDS: [(&str, &str); 4] = [
    ("console", "콘솔"),
    ("files", "파일"),
    ("log", "로그"),
    ("stats", "통계"),
];

fn card_order(s: &State) -> Vec<&'static str> {
    let resolved: Vec<_> = s
        .get("data.order")
        .split(',')
        .filter_map(|id| {
            CARDS
                .iter()
                .find_map(|(key, _)| (*key == id).then_some(*key))
        })
        .collect();
    if resolved.len() == CARDS.len()
        && resolved.iter().copied().collect::<BTreeSet<_>>().len() == CARDS.len()
    {
        resolved
    } else {
        CARDS.iter().map(|(key, _)| *key).collect()
    }
}

fn split_width(s: &State) -> i32 {
    s.get("data.split").parse().unwrap_or(492)
}

fn dock(s: &State, u: &mut Ui) {
    u.gestures.extend([
        naru_ui::Gesture::Reorder {
            source: "data:drag:".into(),
            drop: "data:drop:".into(),
        },
        naru_ui::Gesture::Resize {
            handle: "data:split-handle".into(),
            delta: "data:resize:".into(),
        },
    ]);
    for (i, (label, event)) in [
        ("왼쪽 패널 좁히기", "data:resize:-64"),
        ("왼쪽 패널 넓히기", "data:resize:64"),
        ("기본 배치", "data:dock-reset"),
    ]
    .iter()
    .enumerate()
    {
        u.button(
            [60 + i as i32 * 169, 57, 154, 38],
            *label,
            *event,
            Button::Normal,
        );
    }
    let [left, gutter, right] = horizontal_split(SPLIT_RECT, split_width(s), 198, 20).unwrap();
    u.button(gutter, "분할", "data:split-handle", Button::Normal);
    let order = card_order(s);
    for (i, pane) in [left, right].into_iter().enumerate() {
        u.panel(pane, Fill::Sidebar, 10);
        u.text(
            [pane[0] + 15, pane[1] + 15, pane[2] - 30, 32],
            if i == 0 {
                "왼쪽 패널"
            } else {
                "오른쪽 패널"
            },
            Style::Heading,
        );
        let gallery = [pane[0] + 13, pane[1] + 59, pane[2] - 26, pane[3] - 76];
        for slot in 0..2 {
            let key = order[2 * i + slot];
            let name = CARDS.iter().find(|card| card.0 == key).unwrap().1;
            if let Some(rect) = grid_cell(gallery, 1, 2, 12, slot) {
                u.button(
                    rect,
                    name,
                    format!("data:drag:{key}"),
                    if s.get("data.dragged") == key {
                        Button::Selected
                    } else {
                        Button::Normal
                    },
                );
            }
        }
    }
    if let Some((_, name)) = CARDS.iter().find(|card| card.0 == s.get("data.dragged")) {
        u.text(
            [60, 497, 780, 38],
            format!("{name} 선택 · 옮길 위치를 누릅니다."),
            Style::Body,
        );
        u.button(
            [890, 497, 170, 38],
            "이동 취소",
            "data:drag-cancel",
            Button::Normal,
        );
    } else {
        u.text(
            [60, 497, 780, 38],
            "카드를 끌거나 두 카드를 차례대로 눌러 위치를 옮깁니다.",
            Style::Body,
        );
    }
}

const SAMPLES: [[(f64, f64); 6]; 2] = [
    [
        (1., 5.),
        (2., 8.),
        (3., 7.),
        (4., 12.),
        (5., 10.),
        (6., 15.),
    ],
    [
        (1., 13.),
        (2., 6.),
        (3., 11.),
        (4., 10.),
        (5., 14.),
        (6., 7.),
    ],
];

fn charts(s: &State, u: &mut Ui) {
    let selected = usize::from(s.on("data.series"));
    for series in 0..2 {
        u.button(
            [60 + series as i32 * 144, 58, 130, 38],
            format!("데이터 {}", series + 1),
            format!("data:series:{series}"),
            if series == selected {
                Button::Selected
            } else {
                Button::Normal
            },
        );
    }
    let points = &SAMPLES[selected];
    let values = points.map(|(_, y)| y);
    for (x, label) in [(60, "막대 차트"), (574, "산점도")] {
        u.panel([x, 119, 486, 378], Fill::Card, 8);
        u.text([x + 12, 133, 430, 31], label, Style::Heading);
        u.panel([x + 26, 179, 1, 230], Fill::Line, 0);
        u.panel([x + 26, 409, 438, 1], Fill::Line, 0);
        u.text([x + 30, 181, 50, 20], "16", Style::Muted);
        u.text([x + 26, 412, 85, 23], "0 기준", Style::Muted);
    }
    u.bar_chart([88, 182, 433, 226], &values, 16., Fill::Blue);
    u.scatter_plot(
        [603, 182, 425, 226],
        points,
        1.0..6.0,
        0.0..16.0,
        Fill::Green,
    );
    u.text(
        [60, 523, 1000, 35],
        format!(
            "데이터 {}  /  {}",
            selected + 1,
            values.map(|value| value.to_string()).join(", ")
        ),
        Style::Body,
    );
}

pub fn render(s: &State, u: &mut Ui) {
    match s.page.as_str() {
        "ui.datatable" => table(s, u),
        "ui.virtual" => virtual_list(s, u),
        "ui.tree" => tree(s, u),
        "ui.dock" => dock(s, u),
        "ui.charts" => charts(s, u),
        _ => {}
    }
}

fn drop_card(s: &mut State, source: &str, target: &str) -> bool {
    let mut order = card_order(s);
    let Some(from) = order.iter().position(|&id| id == source) else {
        return false;
    };
    let Some(to) = order.iter().position(|&id| id == target) else {
        return false;
    };
    s.set("data.dragged", "");
    if move_item(&mut order, from, to) {
        s.set("data.order", order.join(","));
        s.status = "카드 위치를 옮겼습니다.".into();
    }
    true
}

pub fn action(s: &mut State, a: &str) -> bool {
    if a == "submit:data.query" || a == "data:search" {
        let query = s.get("data.query").trim().to_owned();
        s.set("data.table_query", query);
        s.set("data.page", "0");
        return true;
    }
    if a == "submit:data.row_number" {
        match s.get("data.row_number").trim().parse::<usize>() {
            Ok(n @ 1..=ROWS) => {
                s.set(
                    "data.first",
                    viewport(s).reveal(n - 1).range().start.to_string(),
                );
                s.set("data.row_selected", (n - 1).to_string());
            }
            _ => s.status = "1에서 100,000 사이의 행 번호를 입력합니다.".into(),
        }
        return true;
    }
    let Some(event) = a.strip_prefix("data:") else {
        return false;
    };
    match event.split_once(':').unwrap_or((event, "")) {
        ("clear-search", "") => {
            s.set("data.table_query", "");
            s.set("data.query", "");
            s.set("data.page", "0");
        }
        ("clear-selection", "") => s.set("data.selection", ""),
        ("sort", key @ ("name" | "kind" | "points")) => {
            let same =
                s.get("data.sort") == key || (s.get("data.sort").is_empty() && key == "name");
            s.set(
                "data.reverse",
                if same && !s.on("data.reverse") {
                    "1"
                } else {
                    "0"
                },
            );
            s.set("data.sort", key);
            s.set("data.page", "0");
        }
        ("page", value) => {
            if let Ok(n) = value.parse() {
                let page = Pagination::new(records(s).len(), PAGE_ROWS, n);
                s.set("data.page", page.index.to_string());
            }
        }
        ("select", id) => {
            if let Ok(id @ 1..=9) = id.parse::<usize>() {
                let mut selection = selected(s);
                selection.toggle(id);
                s.set(
                    "data.selection",
                    selection
                        .keys()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(","),
                );
            }
        }
        ("scroll", delta) => {
            if let Ok(delta) = delta.parse() {
                s.set(
                    "data.first",
                    viewport(s).scroll(delta).range().start.to_string(),
                );
            }
        }
        ("jump", row) => {
            if let Ok(row) = row.parse() {
                s.set(
                    "data.first",
                    Viewport::new(ROWS, row, VIEW_ROWS)
                        .range()
                        .start
                        .to_string(),
                );
            }
        }
        ("row", row) => {
            if row.parse::<usize>().is_ok_and(|n| n < ROWS) {
                s.set("data.row_selected", row);
            }
        }
        ("tree-expand", "") => s.set("data.expanded", "projects,desktop,docs,artifacts"),
        ("tree-collapse", "") => s.set("data.expanded", ""),
        ("tree", key) => {
            let model = tree_model();
            let all = BTreeSet::from(["projects", "desktop", "docs", "artifacts"]);
            if let Some((_, node)) = tree_rows(&model, &all).find(|(_, n)| n.key == key) {
                s.set("data.tree_selection", key);
                s.status = format!("{} 선택", node.label);
            }
        }
        ("branch", key @ ("projects" | "desktop" | "docs" | "artifacts")) => {
            let mut open: BTreeSet<_> = s
                .get("data.expanded")
                .split(',')
                .filter(|v| !v.is_empty())
                .collect();
            if !open.remove(key) {
                open.insert(key);
            }
            s.set(
                "data.expanded",
                open.into_iter().collect::<Vec<_>>().join(","),
            );
        }
        ("split-handle", "") => {
            s.status = format!("왼쪽 패널 너비 {}픽셀", split_width(s));
        }
        ("resize", delta) => {
            if let Ok(delta) = delta.parse::<i32>() {
                let width = split_width(s).saturating_add(delta);
                let [left, _, _] = horizontal_split(SPLIT_RECT, width, 198, 20).unwrap();
                s.set("data.split", left[2].to_string());
            }
        }
        ("dock-reset", "") => {
            s.set("data.order", "");
            s.set("data.split", "");
            s.set("data.dragged", "");
        }
        ("drag-cancel", "") => s.set("data.dragged", ""),
        ("drag", key) if CARDS.iter().any(|(card, _)| *card == key) => {
            let later = s.get("data.dragged").to_owned();
            if later.is_empty() {
                s.set("data.dragged", key);
            } else {
                drop_card(s, &later, key);
            }
        }
        ("drop", pair) => {
            if let Some((source, destination)) = pair.split_once('|') {
                drop_card(s, source, destination);
            }
        }
        ("series", value @ ("0" | "1")) => s.set("data.series", value),
        _ => return false,
    }
    true
}

pub fn cases() -> Vec<String> {
    [
        "@case:ui.datatable|data:select:1>>data:sort:points>>data:sort:points",
        "@case:ui.datatable|data:page:1",
        "@case:ui.virtual|data:jump:99999",
        "@case:ui.virtual|data:scroll:14>>data:row:14",
        "@case:ui.tree|data:tree-expand>>data:tree:linux",
        "@case:ui.tree|data:branch:projects",
        "@case:ui.dock|data:drag:console",
        "@case:ui.dock|data:drop:console|stats>>data:resize:300",
        "@case:ui.charts|data:series:1",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_sort_and_page_preserve_selection() {
        let mut s = State::default();
        assert!(action(&mut s, "data:select:1"));
        action(&mut s, "data:page:1");
        assert_eq!(s.get("data.page"), "1");
        s.set("data.query", "입력");
        action(&mut s, "submit:data.query");
        assert_eq!(s.get("data.page"), "0");
        assert_eq!(records(&s).len(), 2);
        assert!(selected(&s).contains(&1));
        action(&mut s, "data:clear-search");
        action(&mut s, "data:sort:points");
        assert_eq!(records(&s)[0].id, 9);
        action(&mut s, "data:sort:points");
        assert_eq!(records(&s)[0].id, 6);
        action(&mut s, "data:clear-selection");
        assert!(selected(&s).is_empty());
    }

    #[test]
    fn virtual_scroll_and_jump_validate_boundaries() {
        let mut s = State::default();
        s.go("ui.virtual");
        action(&mut s, "data:jump:99999");
        assert_eq!(viewport(&s).range(), 99_986..100_000);
        action(&mut s, "data:scroll:8");
        assert_eq!(viewport(&s).range(), 99_986..100_000);
        s.set("data.row_number", "1");
        action(&mut s, "submit:data.row_number");
        assert_eq!(viewport(&s).range(), 0..14);
        s.set("data.row_number", "0");
        action(&mut s, "submit:data.row_number");
        assert!(!s.status.is_empty());
        let mut ui = Ui::default();
        render(&s, &mut ui);
        assert_eq!(
            ui.items
                .iter()
                .filter(|item| item.action.starts_with("data:row:"))
                .count(),
            14
        );
    }

    #[test]
    fn drag_between_panes_and_resize_stay_bounded() {
        let mut s = State::default();
        action(&mut s, "data:drop:console|stats");
        assert_eq!(card_order(&s), ["files", "log", "stats", "console"]);
        action(&mut s, "data:drag:console");
        action(&mut s, "data:drag:files");
        assert_eq!(card_order(&s), ["console", "files", "log", "stats"]);
        action(&mut s, "data:resize:2147483647");
        assert_eq!(split_width(&s), 782);
        action(&mut s, "data:resize:-2147483648");
        assert_eq!(split_width(&s), 198);
    }

    #[test]
    fn chart_series_and_tree_expansion_update_visible_items() {
        let mut s = State::default();
        s.go("ui.charts");
        let mut first = Ui::default();
        render(&s, &mut first);
        action(&mut s, "data:series:1");
        let mut second = Ui::default();
        render(&s, &mut second);
        assert_ne!(first.items, second.items);
        s.go("ui.tree");
        let mut closed = Ui::default();
        render(&s, &mut closed);
        action(&mut s, "data:tree-expand");
        let mut open = Ui::default();
        render(&s, &mut open);
        assert!(
            open.items
                .iter()
                .any(|item| item.action == "data:tree:linux")
        );
        assert!(closed.items.len() < open.items.len());
    }
}
