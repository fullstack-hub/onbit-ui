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
    demo!(
        "ui.dock",
        "Drag and Drop",
        "Drag an item onto another row to change the order.",
        dock
    ),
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
    ui.flow()
        .w(520)
        .h(if s.on("alternate") { 185 } else { 226 })
        .center()
        .gap(if s.on("alternate") { 3 } else { 6 })
        .children(|col| {
            col.slot(520, 40, |ui, r| {
                ui.row(r).gap(12).children(|row| {
                    row.slot(56, 34, |ui, r| ui.text(r, "Filter", Style::Body));
                    row.slot(340, 34, |ui, r| {
                        ui.field(r, "Filter by name", "data.query", false)
                    });
                    row.slot(100, 34, |ui, r| {
                        ui.button(r, "Clear", "data:clear", Button::Normal)
                    });
                })
            });
            let by_size = s.on("size");
            let order = if s.on("reverse") {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Less
            };
            col.slot(520, 34, |ui, r| {
                ui.table_header(
                    r,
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
                )
            });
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
                col.slot(520, if s.on("alternate") { 32 } else { 39 }, |ui, r| {
                    ui.table_row(
                        r,
                        &[(name, 340), (&format!("{size} KB"), 180)],
                        &format!("data:select:{name}"),
                        s.get("selected") == name,
                    )
                });
                count += 1;
            }
            if count == 0 {
                col.body("No matching files");
            }
        });
}
fn virtual_list(ui: &mut Ui, s: &State) {
    use naru_ui::data::Viewport;
    ui.gestures.push(Gesture::Wheel("data:scroll:".into()));
    let first = s.get("first").parse().unwrap_or(0);
    let width = if s.on("alternate") { 332 } else { 460 };
    ui.flow().w(width).h(224).center().gap(8).children(|col| {
        col.slot(width, 180, |ui, r| {
            ui.data_list(r, 36, Viewport::new(100_000, first, 5), |i| {
                (
                    format!("Item {}", i + 1),
                    format!("data:select:{i}"),
                    s.get("selected") == i.to_string(),
                )
            })
        });
        col.slot(width, 36, |ui, r| {
            ui.row(r).gap(10).children(|row| {
                for (label, key) in [("Previous", "data:previous"), ("Next", "data:next")] {
                    row.slot(120, 36, |ui, r| ui.button(r, label, key, Button::Normal));
                }
            })
        });
    });
}
fn tree(ui: &mut Ui, s: &State) {
    use naru_ui::data::{Tree, TreeNode};

    let leaf = |name: &str| TreeNode {
        key: name.into(),
        label: name.into(),
        children: vec![],
    };
    let width = if s.on("alternate") { 272 } else { 360 };
    ui.flow().w(width).h(235).center().gap(5).children(|col| {
        col.slot(width, 200, |ui, r| {
            ui.tree(
                r,
                "Project files",
                Tree {
                    roots: vec![
                        TreeNode {
                            key: "documents".into(),
                            label: "Documents".into(),
                            children: vec![
                                leaf("Notes.txt"),
                                leaf("Outline.txt"),
                                leaf("Reference.pdf"),
                            ],
                        },
                        TreeNode {
                            key: "assets".into(),
                            label: "Assets".into(),
                            children: vec![leaf("Logo.png"), leaf("Photo.jpg")],
                        },
                        leaf("README.md"),
                        leaf("License.txt"),
                    ],
                    expanded: ["documents".into()].into(),
                    selection_event: "data:select:".into(),
                },
            )
        });
        col.slot(width, 30, |ui, r| {
            ui.text(
                r,
                if s.get("selected").is_empty() {
                    "Use arrow keys to browse files".into()
                } else {
                    let label = match s.get("selected") {
                        "documents" => "Documents",
                        "assets" => "Assets",
                        name => name,
                    };
                    format!("Selected  {label}")
                },
                Style::Muted,
            )
        });
    });
}
fn grid(ui: &mut Ui, s: &State) {
    use naru_ui::data::grid_cell;
    ui.flow().w(500).h(180).center().children(|col| {
        col.slot(500, 180, |ui, bounds| {
            for i in 0..6 {
                let rect = grid_cell(
                    bounds,
                    if s.on("alternate") { 2 } else { 3 },
                    if s.on("alternate") { 3 } else { 2 },
                    8,
                    i,
                )
                .unwrap();
                ui.panel(rect, Fill::Tint, 6);
                let [x, y, w, h] = rect;
                ui.text(
                    [x + 16, y, w - 32, h],
                    format!("Item {}", i + 1),
                    Style::Body,
                );
            }
        })
    });
}
fn split(ui: &mut Ui, s: &State) {
    use naru_ui::data::horizontal_split;
    let width = s.get("width").parse().unwrap_or(220);
    ui.gestures.push(Gesture::Resize {
        handle: "data:split-handle".into(),
        delta: "data:resize:".into(),
    });
    ui.flow().w(560).h(206).center().gap(10).children(|col| {
        col.slot(560, 160, |ui, bounds| {
            let [left, gutter, right] = horizontal_split(bounds, width, 98, 20).unwrap();
            ui.panel(left, Fill::Tint, 4);
            ui.text(
                [left[0] + 12, left[1], left[2] - 16, left[3]],
                "Projects",
                Style::Body,
            );
            ui.label_action("data:split-handle", "Resize panes");
            ui.button(gutter, "\u{22ee}", "data:split-handle", Button::Normal);
            ui.panel(right, Fill::Sidebar, 4);
            ui.text(
                [right[0] + 12, right[1], right[2] - 16, right[3]],
                "Details",
                Style::Body,
            );
        });
        col.button("Adjust pane width", "data:wider");
    });
}

fn pagination(ui: &mut Ui, s: &State) {
    use naru_ui::data::Pagination;
    let page = Pagination::new(50, 10, s.get("page").parse().unwrap_or(0));
    let width = if s.on("alternate") { 365 } else { 480 };
    ui.flow().w(width).h(108).center().gap(30).children(|col| {
        col.slot(width, 40, |ui, bounds| {
            ui.text(
                bounds,
                format!(
                    "Items {}–{} of 50",
                    page.range().start + 1,
                    page.range().end
                ),
                Style::Body,
            )
        });
        col.slot(width, 38, |ui, bounds| {
            ui.page_controls(bounds, page, "data:page:")
        });
    });
}
fn bar(ui: &mut Ui, s: &State) {
    ui.flow().w(480).h(222).center().layers(|ui, b| {
        ui.text(
            b.at(0, 0, 460, 28),
            "Tasks completed this week",
            Style::Heading,
        );
        let values = [4., 7., 3., 9., 6.];
        let plot = b.at(40, 52, 424, 140);
        for tick in [0, 5, 10] {
            let y = 192 - 14 * tick;
            ui.text(b.at(4, y - 12, 26, 24), tick.to_string(), Style::Muted);
            ui.panel(
                b.at(31, y, if tick == 0 { 433 } else { 7 }, 1),
                Fill::Line,
                0,
            );
        }
        ui.bar_chart(
            plot,
            &values,
            10.,
            if s.on("alternate") {
                Fill::Secondary
            } else {
                Fill::Plot
            },
        );
        for (i, day) in ["Mon", "Tue", "Wed", "Thu", "Fri"].iter().enumerate() {
            let [x, y, _, h] = naru_ui::data::grid_cell(plot, 5, 1, 6, i).unwrap();
            ui.text(
                [x + 32, y + h - 14 * values[i] as i32 - 25, 42, 24],
                values[i].to_string(),
                Style::Body,
            );
            ui.text([x + 22, y + h + 3, 58, 24], *day, Style::Muted);
        }
    });
}
fn scatter(ui: &mut Ui, s: &State) {
    ui.flow().w(480).h(222).center().layers(|ui, b| {
        ui.text(
            b.at(0, 0, 460, 28),
            "Completed tasks by day",
            Style::Heading,
        );
        for tick in [0, 5, 10] {
            let y = 190 - 14 * tick;
            ui.text(b.at(4, y - 12, 26, 24), tick.to_string(), Style::Muted);
            ui.panel(
                b.at(31, y, if tick == 0 { 409 } else { 7 }, 1),
                Fill::Line,
                0,
            );
        }
        for day in (0..=10).step_by(2) {
            ui.text(
                b.at(35 + 40 * day, 196, 34, 24),
                day.to_string(),
                Style::Muted,
            );
        }
        let points = [(1., 2.), (2., 5.), (4., 3.), (6., 8.), (8., 6.)];
        ui.scatter_plot(
            b.at(36, 46, 408, 148),
            &points,
            0.0..10.0,
            0.0..10.0,
            if s.on("alternate") {
                Fill::Secondary
            } else {
                Fill::Plot
            },
        );
        for (day, count) in points {
            ui.text(
                b.at(51 + 40 * day as i32, 178 - 14 * count as i32, 60, 24),
                format!("({day}, {count})"),
                Style::Body,
            );
        }
    });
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
    ui.flow()
        .w(540)
        .h(138)
        .row()
        .gap(20)
        .center()
        .children(|row| {
            row.slot(360, 138, |ui, r| {
                ui.column(r).gap(6).children(|col| {
                    for name in order.split(',') {
                        col.slot(360, 42, |ui, r| {
                            let [x, y, _, _] = r;
                            ui.panel(r, Fill::Sidebar, 8);
                            for dx in [12, 18] {
                                for dy in [13, 19, 25] {
                                    ui.panel([x + dx, y + dy, 3, 3], Fill::Plot, 1);
                                }
                            }
                            ui.button(
                                r,
                                format!("      {name}"),
                                format!("data:drag:{name}"),
                                if s.get("dragged") == name {
                                    Button::Selected
                                } else {
                                    Button::Row
                                },
                            )
                        });
                    }
                })
            });
            row.slot(160, 42, |ui, r| {
                ui.button(r, "Reset", "data:reset", Button::Normal)
            });
        });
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
        "data:wider" | "data:split-handle" => {
            let n: i32 = s.get("width").parse().unwrap_or(220);
            s.set("width", if n == 220 { 320 } else { 220 }.to_string());
        }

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
