use crate::Demo;
use onbit_ui::*;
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

fn table(ui: &mut Ui, s: &State) {
    use onbit_ui::data::TableColumn;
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
                        ui.field(r, "Filter by name", "data.query", false);
                    });
                    row.slot(100, 34, |ui, r| {
                        ui.button(r, "Clear", Action::set("data.query", ""), Button::Normal)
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
                collections::Table::new(&[
                    TableColumn {
                        label: "Name",
                        sort_action: sort(false),
                        width: 340,
                        ordering: (!by_size).then_some(order),
                    },
                    TableColumn {
                        label: "Size",
                        sort_action: sort(true),
                        width: 180,
                        ordering: by_size.then_some(order),
                    },
                ])
                .row_height(if s.on("alternate") { 32 } else { 39 })
                .sort_icons(!s.on("setting.0"))
                .header(ui, r)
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
                if !onbit_ui::data::matches_query(s.get("data.query"), &[name]) {
                    continue;
                }
                col.slot(520, if s.on("alternate") { 32 } else { 39 }, |ui, r| {
                    collections::Table::new(&[])
                        .row_height(if s.on("alternate") { 32 } else { 39 })
                        .row(
                            ui,
                            r,
                            &[(name, 340), (&format!("{size} KB"), 180)],
                            Action::set("selected", name.to_owned()),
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
    ui.gestures.push(Gesture::Wheel(Action::delta(|s, delta| {
        let first: usize = s.get("first").parse().unwrap_or(0);
        s.set(
            "first",
            first
                .saturating_add_signed(delta as isize)
                .min(99_995)
                .to_string(),
        );
    })));
    let first = s.get("first").parse().unwrap_or(0);
    let width = if s.on("alternate") { 332 } else { 460 };
    ui.flow().w(width).h(224).center().gap(8).children(|col| {
        col.slot(width, 180, |ui, r| {
            collections::VirtualList::new(100_000)
                .first(first)
                .row_height(36)
                .visible(if s.on("setting.0") { 3 } else { 5 })
                .show(ui, r, |i| {
                    (
                        format!("Item {}", i + 1),
                        Action::set("selected", i.to_string()),
                        s.get("selected") == i.to_string(),
                    )
                })
        });
        col.slot(width, 36, |ui, r| {
            ui.row(r).gap(10).children(|row| {
                for (label, key) in [("Previous", "data:previous"), ("Next", "data:next")] {
                    row.slot(120, 36, |ui, r| {
                        ui.button(
                            r,
                            label,
                            Action::new(move |s| {
                                let first: usize = s.get("first").parse().unwrap_or(0);
                                s.set(
                                    "first",
                                    if key == "data:next" {
                                        first.saturating_add(5).min(99_995)
                                    } else {
                                        first.saturating_sub(5)
                                    }
                                    .to_string(),
                                );
                            }),
                            Button::Normal,
                        )
                    });
                }
            })
        });
    });
}
fn tree(ui: &mut Ui, s: &State) {
    use onbit_ui::data::{Tree, TreeNode};

    let leaf = |name: &str| TreeNode {
        key: name.into(),
        label: name.into(),
        children: vec![],
    };
    let width = if s.on("alternate") { 272 } else { 360 };
    ui.flow().w(width).h(235).center().gap(5).children(|col| {
        col.slot(width, 200, |ui, r| {
            collections::TreeView::new(
                "Project files",
                Tree {
                    roots: vec![
                        TreeNode {
                            key: "documents".into(),
                            label: "Documents".into(),
                            children: vec![leaf("Notes.txt")],
                        },
                        TreeNode {
                            key: "assets".into(),
                            label: "Assets".into(),
                            children: vec![leaf("Logo.png"), leaf("Photo.jpg")],
                        },
                        leaf("README.md"),
                    ],
                    expanded: ["documents".into()].into(),
                },
                Action::tree(|s, node, expanded| {
                    if expanded.is_none() {
                        s.set("selected", node);
                    }
                }),
            )
            .expanded("assets", s.on("setting.0"))
            .sort_by_label(false)
            .show(ui, r)
        });
        col.slot(width, 30, |ui, r| {
            ui.text(
                r,
                // With "App bar color", Application::scroll_bar_color returns a color.
                if s.on("setting.1") {
                    "Scroll bars in the application color".into()
                } else if s.get("selected").is_empty() {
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
    ui.flow().w(500).h(180).center().children(|col| {
        col.slot(500, 180, |ui, bounds| {
            for i in 0..6 {
                let rect = collections::Grid::new(
                    if s.on("alternate") { 2 } else { 3 },
                    if s.on("alternate") { 3 } else { 2 },
                )
                .gap(if s.on("setting.0") { 20 } else { 8 })
                .cell(bounds, i)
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
    let width = s.get("width").parse().unwrap_or(220);
    ui.gestures.push(Gesture::Resize {
        handle: "data:split-handle".into(),
        delta: Action::delta(|s, delta| {
            let n: i32 = s.get("width").parse().unwrap_or(220);
            s.set("width", n.saturating_add(delta).clamp(80, 470).to_string());
        }),
    });
    ui.flow().w(560).h(206).center().gap(10).children(|col| {
        col.slot(560, 160, |ui, bounds| {
            let [left, gutter, right] = collections::SplitPane::new(width)
                .minimum(98)
                .gutter(if s.on("setting.0") { 30 } else { 20 })
                .layout(bounds)
                .unwrap();
            ui.panel(left, Fill::Tint, 4);
            ui.text(
                [left[0] + 12, left[1], left[2] - 16, left[3]],
                "Projects",
                Style::Body,
            );
            ui.label_action("data:split-handle", "Resize panes");
            ui.button(
                gutter,
                "\u{22ee}",
                wider().id("data:split-handle"),
                Button::Normal,
            );
            ui.panel(right, Fill::Sidebar, 4);
            ui.text(
                [right[0] + 12, right[1], right[2] - 16, right[3]],
                "Details",
                Style::Body,
            );
        });
        col.button("Adjust pane width").action(wider());
    });
}

fn pagination(ui: &mut Ui, s: &State) {
    let pages = collections::Pages::new(50)
        .per_page(if s.on("setting.0") { 5 } else { 10 })
        .index(s.get("page").parse().unwrap_or(0));
    let page = pages.page();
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
            pages.show(ui, bounds, |s, page| s.set("page", page.to_string()))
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
        for tick in if s.on("setting.0") {
            [0, 10, 20]
        } else {
            [0, 5, 10]
        } {
            let y = 192 - (if s.on("setting.0") { 7 } else { 14 }) * tick;
            ui.text(b.at(4, y - 12, 26, 24), tick.to_string(), Style::Muted);
            ui.panel(
                b.at(31, y, if tick == 0 { 433 } else { 7 }, 1),
                Fill::Line,
                0,
            );
        }
        collections::BarChart::new(&values)
            .maximum(if s.on("setting.0") { 20. } else { 10. })
            .fill(if s.on("alternate") {
                Fill::Secondary
            } else {
                Fill::Plot
            })
            .show(ui, plot);
        for (i, day) in ["Mon", "Tue", "Wed", "Thu", "Fri"].iter().enumerate() {
            let [x, y, _, h] = onbit_ui::data::grid_cell(plot, 5, 1, 6, i).unwrap();
            ui.text(
                [
                    x + 32,
                    y + h - (if s.on("setting.0") { 7 } else { 14 }) * values[i] as i32 - 25,
                    42,
                    24,
                ],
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
        for tick in if s.on("setting.0") {
            [0, 10, 20]
        } else {
            [0, 5, 10]
        } {
            let y = 190 - (if s.on("setting.0") { 7 } else { 14 }) * tick;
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
        collections::ScatterPlot::new(&points)
            .x_range(0.0..10.0)
            .y_range(0.0..if s.on("setting.0") { 20.0 } else { 10.0 })
            .fill(if s.on("alternate") {
                Fill::Secondary
            } else {
                Fill::Plot
            })
            .show(ui, b.at(36, 46, 408, 148));
        for (day, count) in points {
            ui.text(
                b.at(
                    51 + 40 * day as i32,
                    178 - (if s.on("setting.0") { 7 } else { 14 }) * count as i32,
                    60,
                    24,
                ),
                format!("({day}, {count})"),
                Style::Body,
            );
        }
    });
}
fn dock(ui: &mut Ui, s: &State) {
    collections::Dock::new(
        vec!["Files".into(), "Notes".into(), "Tasks".into()],
        Action::reorder(reorder),
    )
    .enabled(true)
    .install(ui);
    let order = if s.get("order").is_empty() {
        if s.on("setting.0") {
            "Tasks,Notes,Files"
        } else {
            "Files,Notes,Tasks"
        }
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
                            ui.label_action(name, format!("Move {name}"));
                            ui.button(
                                r,
                                format!("      {name}"),
                                {
                                    let id = name.to_owned();
                                    let name = id.clone();
                                    Action::new(move |s| {
                                        let previous = s.get("dragged").to_owned();
                                        if previous.is_empty() {
                                            s.set("dragged", &name);
                                        } else {
                                            reorder(s, &previous, &name);
                                        }
                                    })
                                    .id(id)
                                },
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
                ui.button(
                    r,
                    "Reset",
                    Action::new(|s| {
                        s.set("order", "");
                        s.set("dragged", "");
                    }),
                    Button::Normal,
                )
            });
        });
}

fn sort(size: bool) -> Action {
    Action::new(move |s| {
        if s.on("size") == size {
            s.toggle("reverse");
        } else {
            s.toggle("size");
            s.set("reverse", "0");
        }
    })
}
fn wider() -> Action {
    Action::new(|s| {
        let n: i32 = s.get("width").parse().unwrap_or(220);
        s.set("width", if n == 220 { "320" } else { "220" });
    })
}
fn reorder(s: &mut State, from: &str, to: &str) {
    let order = if s.get("order").is_empty() {
        if s.on("setting.0") {
            "Tasks,Notes,Files"
        } else {
            "Files,Notes,Tasks"
        }
    } else {
        s.get("order")
    };
    let mut items: Vec<_> = order.split(',').map(str::to_owned).collect();
    if let (Some(a), Some(b)) = (
        items.iter().position(|v| v == from),
        items.iter().position(|v| v == to),
    ) {
        onbit_ui::data::move_item(&mut items, a, b);
        s.set("order", items.join(","));
    }
    s.set("dragged", "");
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.table" => &["Hide sort icon"],
        "ui.virtual" => &["Three rows"],
        "ui.split" => &["Wide handle"],
        "ui.bar" => &["Double Y range"],
        "ui.scatter" => &["Double Y range"],
        "ui.dock" => &["Reverse default"],
        "ui.tree" => &["Expand assets", "App bar color"],
        "ui.grid" => &["Wide spacing"],
        "ui.pagination" => &["Five per page"],
        _ => &[],
    }
}
