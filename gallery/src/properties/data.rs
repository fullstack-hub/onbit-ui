fn table(ui: &mut Ui, s: &State) {
    use std::cmp::Ordering::{Greater, Less};
    let order = if s.on("reverse") { Greater } else { Less };
    collections::Table::new(&[
        TableColumn {
            label: "Name",
            sort_action: Action::toggle("reverse"),
            width: 340,
            ordering: Some(order),
        },
        TableColumn {
            label: "Size",
            sort_action: Action::toggle("size"),
            width: 180,
            ordering: None,
        },
    ])
    .row_height(pick!(39, 32))
    .sort_icons(!s.on("setting.0"))
    .header(ui, [0, 0, 520, 34]);
    collections::Table::new(&[]).row_height(pick!(39, 32)).row(
        ui,
        [0, 34, 520, pick!(39, 32)],
        &[("Colors.json", 340), ("8 KB", 180)],
        Action::set("selected", "Colors.json"),
        s.get("selected") == "Colors.json",
    );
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
    let width = pick!(460, 332);
    collections::VirtualList::new(100_000)
        .first(first)
        .row_height(36)
        .visible(if s.on("setting.0") { 3 } else { 5 })
        .show(ui, [0, 0, width, 180], |i| {
            (
                format!("Item {}", i + 1),
                Action::set("selected", i.to_string()),
                s.get("selected") == i.to_string(),
            )
        });
}

fn tree(ui: &mut Ui, s: &State) {
    let width = pick!(360, 272);
    let leaf = TreeNode {
        key: "Notes.txt".into(),
        label: "Notes.txt".into(),
        children: vec![],
    };
    let root = TreeNode {
        key: "documents".into(),
        label: "Documents".into(),
        children: vec![leaf],
    };
    collections::TreeView::new(
        "Project files",
        Tree {
            roots: vec![
                root,
                TreeNode {
                    key: "assets".into(),
                    label: "Assets".into(),
                    children: vec![TreeNode {
                        key: "Logo.png".into(),
                        label: "Logo.png".into(),
                        children: vec![],
                    }],
                },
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
    .show(ui, [0, 0, width, 200]);
    if s.on("setting.1") {
        // Application::scroll_bar_color returns Some(0x0F7B3F).
        ui.text([0, 204, width, 24], "Scroll bar color", Style::Muted);
    }
}

fn grid(ui: &mut Ui, s: &State) {
    for i in 0..6 {
        let rect = collections::Grid::new(pick!(3, 2), pick!(2, 3))
            .gap(if s.on("setting.0") { 20 } else { 8 })
            .cell([0, 0, 500, 180], i)
            .unwrap();
        ui.panel(rect, Fill::Tint, 6);
    }
}

fn split(ui: &mut Ui, s: &State) {
    let width = s.get("width").parse().unwrap_or(220);
    ui.gestures.push(Gesture::Resize {
        handle: "data:split-handle".into(),
        delta: Action::delta(|s, delta| {
            let width: i32 = s.get("width").parse().unwrap_or(220);
            s.set(
                "width",
                width.saturating_add(delta).clamp(80, 470).to_string(),
            );
        }),
    });
    let [left, gutter, right] = collections::SplitPane::new(width)
        .minimum(98)
        .gutter(if s.on("setting.0") { 30 } else { 20 })
        .layout([0, 0, 560, 160])
        .unwrap();
    ui.panel(left, Fill::Tint, 4);
    ui.button(
        gutter,
        "\u{22ee}",
        Action::none().id("data:split-handle"),
        Button::Normal,
    );
    ui.panel(right, Fill::Sidebar, 4);
}

fn pagination(ui: &mut Ui, s: &State) {
    let pages = collections::Pages::new(50)
        .per_page(if s.on("setting.0") { 5 } else { 10 })
        .index(s.get("page").parse().unwrap_or(0));
    let width = pick!(480, 365);
    pages.show(ui, [0, 0, width, 38], |s, page| {
        s.set("page", page.to_string())
    });
}

fn bar(ui: &mut Ui, s: &State) {
    let fill = pick!(Fill::Plot, Fill::Secondary);
    collections::BarChart::new(&[4., 7., 3., 9., 6.])
        .maximum(if s.on("setting.0") { 20. } else { 10. })
        .fill(fill)
        .show(ui, [0, 0, 424, 140]);
}

fn scatter(ui: &mut Ui, s: &State) {
    let fill = pick!(Fill::Plot, Fill::Secondary);
    let points = [(1., 2.), (2., 5.), (4., 3.), (6., 8.), (8., 6.)];
    collections::ScatterPlot::new(&points)
        .x_range(0.0..10.0)
        .y_range(0.0..if s.on("setting.0") { 20.0 } else { 10.0 })
        .fill(fill)
        .show(ui, [0, 0, 408, 148]);
}

fn dock(ui: &mut Ui, s: &State) {
    collections::Dock::new(
        vec!["Files".into(), "Notes".into(), "Tasks".into()],
        Action::reorder(move |s, from, to| {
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
        }),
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
    for (i, name) in order.split(',').enumerate() {
        let style = if s.get("dragged") == name {
            Button::Selected
        } else {
            Button::Row
        };
        ui.button(
            [0, i as i32 * 48, 360, 42],
            name,
            Action::none().id(name),
            style,
        );
    }
}

fn row_list(ui: &mut Ui, s: &State) {
    // The application keeps the list between renders and forwards to it
    // dispatch, window_event, scrolled, take_scroll_request,
    // wants_animation_frames and animation_frame.
    let mode = if s.on("setting.1") {
        DropMode::Onto
    } else {
        DropMode::Between
    };
    let mut list = collections::RowList::new("files")
        .label("Files")
        .multiple(!s.on("setting.0"))
        .draggable(true)
        .drop_mode(mode);
    list.set_rows((0..10_000).map(|i| (i.to_string(), if i % 3 == 0 { 52 } else { 34 })));
    list.show(ui, [0, 0, pick!(460, 332), 200], |ui, [x, y, w, _], row| {
        let name = format!("File {}", row.index + 1);
        ui.text([x + 12, y + 6, w - 24, 20], &name, Style::Body);
        name
    });
}
