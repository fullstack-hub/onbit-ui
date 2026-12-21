fn table(ui: &mut Ui, s: &State) {
    use std::cmp::Ordering::{Greater, Less};
    let order = if s.on("reverse") { Greater } else { Less };
    ui.table_header([0, 0, 520, 34], &[
        TableColumn { label: "Name", sort_action: Action::toggle("reverse"), width: 340, ordering: if s.on("setting.0") { None } else { Some(order) } },
        TableColumn { label: "Size", sort_action: Action::toggle("size"), width: 180, ordering: None }]);
    ui.table_row([0, 34, 520, pick!(39, 32)], &[("Colors.json", 340), ("8 KB", 180)], Action::set("selected", "Colors.json"), s.get("selected") == "Colors.json");
}

fn virtual_list(ui: &mut Ui, s: &State) {
    ui.gestures.push(Gesture::Wheel(Action::delta(|s, delta| { let first: usize = s.get("first").parse().unwrap_or(0); s.set("first", first.saturating_add_signed(delta as isize).min(99_995).to_string()); })));
    let first = s.get("first").parse().unwrap_or(0);
    let width = pick!(460, 332);
    ui.data_list([0, 0, width, 180], 36, Viewport::new(100_000, first, if s.on("setting.0") { 3 } else { 5 }), |i| (format!("Item {}", i + 1), Action::set("selected", i.to_string()), s.get("selected") == i.to_string()));
}

fn tree(ui: &mut Ui, s: &State) {
    let width = pick!(360, 272);
    let leaf = TreeNode { key: "Notes.txt".into(), label: "Notes.txt".into(), children: vec![] };
    let root = TreeNode { key: "documents".into(), label: "Documents".into(), children: vec![leaf] };
    ui.tree([0, 0, width, 200], "Project files", Tree { roots: vec![root, TreeNode { key: "assets".into(), label: "Assets".into(), children: vec![TreeNode { key: "Logo.png".into(), label: "Logo.png".into(), children: vec![] }] }], expanded: if s.on("setting.0") { ["documents".into(), "assets".into()].into() } else { ["documents".into()].into() } }, Action::tree(|s, node, expanded| { if expanded.is_none() { s.set("selected", node); } }));
}

fn grid(ui: &mut Ui, s: &State) {
    for i in 0..6 {
        let rect = onbit_ui::data::grid_cell([0, 0, 500, 180], pick!(3, 2), pick!(2, 3), if s.on("setting.0") { 20 } else { 8 }, i).unwrap();
        ui.panel(rect, Fill::Tint, 6);
    }
}

fn split(ui: &mut Ui, s: &State) {
    let width = s.get("width").parse().unwrap_or(220);
    ui.gestures.push(Gesture::Resize { handle: "data:split-handle".into(), delta: Action::delta(|s, delta| { let width: i32 = s.get("width").parse().unwrap_or(220); s.set("width", width.saturating_add(delta).clamp(80, 470).to_string()); }) });
    let [left, gutter, right] = onbit_ui::data::horizontal_split([0, 0, 560, 160], width, 98, if s.on("setting.0") { 30 } else { 20 }).unwrap();
    ui.panel(left, Fill::Tint, 4);
    ui.button(gutter, "\u{22ee}", Action::none().id("data:split-handle"), Button::Normal);
    ui.panel(right, Fill::Sidebar, 4);
}

fn pagination(ui: &mut Ui, s: &State) {
    let page = Pagination::new(50, if s.on("setting.0") { 5 } else { 10 }, s.get("page").parse().unwrap_or(0));
    let width = pick!(480, 365);
    ui.page_controls([0, 0, width, 38], page, |s, page| s.set("page", page.to_string()));
}

fn bar(ui: &mut Ui, s: &State) {
    let fill = pick!(Fill::Plot, Fill::Secondary);
    ui.bar_chart([0, 0, 424, 140], &[4., 7., 3., 9., 6.], if s.on("setting.0") { 20. } else { 10. }, fill);
}

fn scatter(ui: &mut Ui, s: &State) {
    let fill = pick!(Fill::Plot, Fill::Secondary);
    let points = [(1., 2.), (2., 5.), (4., 3.), (6., 8.), (8., 6.)];
    ui.scatter_plot([0, 0, 408, 148], &points, 0.0..10.0, 0.0..if s.on("setting.0") { 20.0 } else { 10.0 }, fill);
}

fn dock(ui: &mut Ui, s: &State) {
    ui.gestures.push(Gesture::Reorder { targets: vec!["Files".into(), "Notes".into(), "Tasks".into()], drop: Action::reorder(move |s, from, to| { let order = if s.get("order").is_empty() { if s.on("setting.0") { "Tasks,Notes,Files" } else { "Files,Notes,Tasks" } } else { s.get("order") }; let mut items: Vec<_> = order.split(',').map(str::to_owned).collect(); if let (Some(a), Some(b)) = (items.iter().position(|v| v == from), items.iter().position(|v| v == to)) { onbit_ui::data::move_item(&mut items, a, b); s.set("order", items.join(",")); } }) });
    let order = if s.get("order").is_empty() { if s.on("setting.0") { "Tasks,Notes,Files" } else { "Files,Notes,Tasks" } } else { s.get("order") };
    for (i, name) in order.split(',').enumerate() {
        let style = if s.get("dragged") == name { Button::Selected } else { Button::Row };
        ui.button([0, i as i32 * 48, 360, 42], name, Action::none().id(name), style);
    }
}
