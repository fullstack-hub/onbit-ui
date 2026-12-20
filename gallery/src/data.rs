use crate::Demo;
use naru_ui::*;
const SOURCE: &str = include_str!("data.rs");
pub const DEMOS: &[Demo] = &[
    demo!(
        "ui.table",
        "Table",
        "Sortable columns and selectable rows",
        table
    ),
    demo!(
        "ui.virtual",
        "Virtual List",
        "Browse a large list",
        virtual_list
    ),
    demo!("ui.tree", "Tree", "Expand nested items", tree),
    demo!("ui.grid", "Grid", "Arrange items in a grid", grid),
    demo!("ui.split", "Split Pane", "Resize adjacent panels", split),
    demo!("ui.pagination", "Pagination", "Navigate pages", pagination),
    demo!("ui.bar", "Bar Chart", "Display values as bars", bar),
    demo!("ui.scatter", "Scatter Plot", "Display points", scatter),
    demo!("ui.dock", "Drag and Drop", "Reorder items", dock),
];
pub const CASES: &[&str] = &[
    "ui.table|data:sort",
    "ui.virtual|data:next",
    "ui.tree|data:select:Notes.txt",
    "ui.pagination|data:page:1",
    "ui.dock|data:drop:Files|Tasks",
    "ui.split|data:resize:30",
];

fn table(ui: &mut Ui, s: &State) {
    use naru_ui::data::TableColumn;
    ui.field([120, 9, 408, 34], "Filter by name", "data.query", false);
    ui.button([540, 9, 100, 34], "Clear", "data:clear", Button::Normal);
    let by_size = s.on("size");
    let order = if s.on("reverse") {
        std::cmp::Ordering::Greater
    } else {
        std::cmp::Ordering::Less
    };
    ui.table_header(
        [120, 55, 520, 34],
        &[
            TableColumn {
                label: "Name",
                sort_action: "data:sort",
                width: 340,
                ordering: (!by_size).then_some(order),
            },
            TableColumn {
                label: "Size",
                sort_action: "data:size",
                width: 180,
                ordering: by_size.then_some(order),
            },
        ],
    );
    let mut rows = [("Colors.json", 8), ("Guide.pdf", 356), ("Sketch.svg", 42)];
    if by_size {
        rows.sort_by_key(|r| r.1);
    }
    if s.on("reverse") {
        rows.reverse();
    }
    let mut count = 0;
    for (name, size) in rows {
        if !naru_ui::data::matches_query(s.get("data.query"), &[name]) {
            continue;
        }
        let r = [120, 95 + count * 43, 520, 39];
        ui.table_row(
            r,
            &[(name, 340), (&format!("{size} KB"), 180)],
            &format!("data:select:{name}"),
            s.get("selected") == name,
        );
        count += 1;
    }
    if count == 0 {
        ui.text([134, 112, 480, 36], "No matching files", Style::Muted);
    }
}
fn virtual_list(ui: &mut Ui, s: &State) {
    use naru_ui::data::Viewport;
    ui.gestures.push(Gesture::Wheel("data:scroll:".into()));
    let first = s.get("first").parse().unwrap_or(0);
    ui.data_list(
        [100, 12, 460, 180],
        36,
        Viewport::new(100_000, first, 5),
        |i| {
            (
                format!("Item {}", i + 1),
                format!("data:select:{i}"),
                s.get("selected") == i.to_string(),
            )
        },
    );
    ui.button(
        [100, 200, 120, 36],
        "Previous",
        "data:previous",
        Button::Normal,
    );
    ui.button([230, 200, 120, 36], "Next", "data:next", Button::Normal);
}
fn tree(ui: &mut Ui, s: &State) {
    use naru_ui::data::{Tree, TreeNode};

    let leaf = |name: &str| TreeNode {
        key: name.into(),
        label: name.into(),
        children: vec![],
    };
    ui.tree(
        [140, 10, 480, 200],
        "Project files",
        Tree {
            roots: vec![
                TreeNode {
                    key: "documents".into(),
                    label: "Documents".into(),
                    children: vec![leaf("Notes.txt"), leaf("Outline.txt")],
                },
                TreeNode {
                    key: "assets".into(),
                    label: "Assets".into(),
                    children: vec![leaf("Logo.png"), leaf("Photo.jpg")],
                },
            ],
            expanded: ["documents".into()].into(),
            selection_event: "data:select:".into(),
        },
    );
    ui.text(
        [140, 215, 480, 30],
        if s.get("selected").is_empty() {
            "Select an item".into()
        } else {
            format!("Selected  {}", s.get("selected"))
        },
        Style::Muted,
    );
}
fn grid(ui: &mut Ui, _: &State) {
    use naru_ui::data::grid_cell;
    for i in 0..6 {
        let rect = grid_cell([100, 20, 500, 180], 3, 2, 8, i).unwrap();
        ui.panel(rect, Fill::Tint, 6);
        ui.text(rect, format!("Item {}", i + 1), Style::Body);
    }
}
fn split(ui: &mut Ui, s: &State) {
    use naru_ui::data::horizontal_split;
    let width = s.get("width").parse().unwrap_or(220);
    let [left, gutter, right] = horizontal_split([80, 20, 560, 160], width, 80, 10).unwrap();
    ui.gestures.push(Gesture::Resize {
        handle: "data:split-handle".into(),
        delta: "data:resize:".into(),
    });
    ui.panel(left, Fill::Tint, 4);
    ui.text(left, "Left pane", Style::Body);
    ui.button(gutter, "", "data:split-handle", Button::Normal);
    ui.panel(right, Fill::Sidebar, 4);
    ui.text(right, "Right pane", Style::Body);
    ui.button([80, 190, 160, 36], "Resize", "data:wider", Button::Normal);
}

fn pagination(ui: &mut Ui, s: &State) {
    use naru_ui::data::Pagination;
    let page = Pagination::new(50, 10, s.get("page").parse().unwrap_or(0));
    ui.text(
        [100, 30, 400, 40],
        format!("Items {}–{}", page.range().start + 1, page.range().end),
        Style::Body,
    );
    ui.page_controls([100, 100, 480, 38], page, "data:page:");
}
fn bar(ui: &mut Ui, _: &State) {
    ui.bar_chart(
        [120, 20, 440, 180],
        &[4.0, 7.0, 3.0, 9.0, 6.0],
        10.0,
        Fill::Blue,
    );
}
fn scatter(ui: &mut Ui, _: &State) {
    ui.panel([140, 24, 480, 200], Fill::Tint, 0);
    ui.scatter_plot(
        [140, 24, 480, 200],
        &[(1., 2.), (2., 5.), (4., 3.), (6., 8.), (8., 6.)],
        0.0..10.0,
        0.0..10.0,
        Fill::Secondary,
    );
}
fn dock(ui: &mut Ui, s: &State) {
    ui.gestures.push(Gesture::Reorder {
        source: "data:drag:".into(),
        drop: "data:drop:".into(),
    });
    let order = if s.get("order").is_empty() {
        "Files,Notes,Tasks"
    } else {
        s.get("order")
    };
    for (i, name) in order.split(',').enumerate() {
        ui.button(
            [100, 20 + i as i32 * 48, 360, 42],
            name,
            format!("data:drag:{name}"),
            if s.get("dragged") == name {
                Button::Selected
            } else {
                Button::Row
            },
        );
    }
    ui.button([480, 20, 160, 42], "Reset", "data:reset", Button::Normal);
}

pub fn action(s: &mut State, a: &str) -> bool {
    match a {
        "data:sort" | "data:size" => {
            if s.on("size") == (a == "data:size") {
                s.toggle("reverse");
            } else {
                s.toggle("size");
                s.set("reverse", "0");
            }
        }
        "data:wider" => {
            let n: i32 = s.get("width").parse().unwrap_or(220);
            s.set("width", if n == 220 { 320 } else { 220 }.to_string());
        }
        "data:split-handle" => {}
        "data:reset" => {
            s.set("order", "");
            s.set("dragged", "");
        }
        "data:clear" => s.set("data.query", ""),
        "submit:data.query" => {}
        "data:swap" => s.toggle("swap"),
        "data:next" | "data:previous" => {
            let first: usize = s.get("first").parse().unwrap_or(0);
            s.set(
                "first",
                if a == "data:next" {
                    first.saturating_add(5).min(99_995)
                } else {
                    first.saturating_sub(5)
                }
                .to_string(),
            );
        }
        _ if a.starts_with("data:scroll:") => {
            let delta: isize = a[12..].parse().unwrap_or(0);
            let first: usize = s.get("first").parse().unwrap_or(0);
            s.set(
                "first",
                first.saturating_add_signed(delta).min(99_995).to_string(),
            );
        }
        _ if a.starts_with("data:resize:") => {
            let delta: i32 = a[12..].parse().unwrap_or(0);
            let n: i32 = s.get("width").parse().unwrap_or(220);
            s.set("width", n.saturating_add(delta).clamp(80, 470).to_string());
        }
        _ if a.starts_with("data:drag:") => {
            let name = &a[10..];
            let prev = s.get("dragged").to_owned();
            if prev.is_empty() {
                s.set("dragged", name)
            } else {
                return action(s, &format!("data:drop:{prev}|{name}"));
            }
        }
        _ if a.starts_with("data:drop:") => {
            let Some((from, to)) = a[10..].split_once('|') else {
                return false;
            };
            let order = if s.get("order").is_empty() {
                "Files,Notes,Tasks"
            } else {
                s.get("order")
            };
            let mut items: Vec<_> = order.split(',').map(str::to_owned).collect();
            if let (Some(a), Some(b)) = (
                items.iter().position(|v| v == from),
                items.iter().position(|v| v == to),
            ) {
                naru_ui::data::move_item(&mut items, a, b);
                s.set("order", items.join(","));
            }
            s.set("dragged", "");
        }
        _ if a.starts_with("data:page:") => s.set("page", a.trim_start_matches("data:page:")),
        _ if a.starts_with("data:select:") => {
            s.set("selected", a.trim_start_matches("data:select:"))
        }
        _ => return false,
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_change_state_and_respect_boundaries() {
        let mut s = State::default();
        assert!(action(&mut s, "data:previous"));
        assert_eq!(s.get("first"), "0");
        assert!(action(&mut s, "data:next"));
        assert_eq!(s.get("first"), "5");
        assert!(action(&mut s, "data:select:Notes.txt"));
        let mut ui = Ui::default();
        tree(&mut ui, &s);
        let Kind::Tree(model) = &ui.items[0].kind else {
            panic!("native tree");
        };
        assert!(model.expanded.contains("documents"));
        assert_eq!(model.roots[0].children[0].key, "Notes.txt");
        assert_eq!(ui.items[1].text, "Selected  Notes.txt");
    }
}
