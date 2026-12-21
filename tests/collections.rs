use onbit_ui::{
    Action, Ui,
    collections::{Grid, Pages, SplitPane, VirtualList},
};

#[test]
fn grid_and_split_use_configured_geometry() {
    let grid = Grid::new(2, 1).gap(10);
    let left = grid.cell([0, 0, 110, 40], 0).unwrap();
    let right = grid.cell([0, 0, 110, 40], 1).unwrap();
    assert_eq!(right[0] - (left[0] + left[2]), 10);
    let [left, gutter, _] = SplitPane::new(40)
        .minimum(10)
        .gutter(12)
        .layout([0, 0, 120, 40])
        .unwrap();
    assert_eq!(left[2], 40);
    assert_eq!(gutter[2], 12);
}

#[test]
fn list_and_pagination_respect_visible_range() {
    let mut ui = Ui::default();
    VirtualList::new(100)
        .first(10)
        .visible(2)
        .row_height(20)
        .show(&mut ui, [0, 0, 200, 100], |i| {
            (format!("Row {i}"), Action::none(), false)
        });
    assert_eq!(ui.items.len(), 2);
    assert_eq!(Pages::new(100).per_page(5).index(2).page().range(), 10..15);
}
