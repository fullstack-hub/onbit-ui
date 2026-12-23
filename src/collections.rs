//! 데이터 표시 및 배치를 위한 재사용 가능한 구성 요소입니다.
use crate::{
    Action, Fill, State, Ui,
    data::{self, Pagination, TableColumn, Tree, Viewport},
};
pub use onbit_core::{DropMode, DropTarget, Response, Row, RowEvent, RowList};
use std::ops::Range;
type Rect = [i32; 4];

pub struct Table<'a> {
    columns: &'a [TableColumn<'a>],
    sort_icons: bool,
    row_height: i32,
}
impl<'a> Table<'a> {
    pub fn new(columns: &'a [TableColumn<'a>]) -> Self {
        Self {
            columns,
            sort_icons: true,
            row_height: 39,
        }
    }
    pub fn row_height(mut self, value: i32) -> Self {
        self.row_height = value;
        self
    }
    pub fn columns(mut self, value: &'a [TableColumn<'a>]) -> Self {
        self.columns = value;
        self
    }
    pub fn sort_icons(mut self, visible: bool) -> Self {
        self.sort_icons = visible;
        self
    }
    pub fn header(&self, ui: &mut Ui, rect: Rect) {
        if self.sort_icons {
            ui.table_header(rect, self.columns)
        } else {
            let plain = self
                .columns
                .iter()
                .map(|c| TableColumn {
                    ordering: None,
                    label: c.label,
                    width: c.width,
                    sort_action: c.sort_action.clone(),
                })
                .collect::<Vec<_>>();
            ui.table_header(rect, &plain)
        }
    }
    pub fn row(
        &self,
        ui: &mut Ui,
        mut rect: Rect,
        cells: &[(&str, i32)],
        action: Action,
        selected: bool,
    ) {
        rect[3] = self.row_height;
        ui.table_row(rect, cells, action, selected);
    }
}
pub struct VirtualList {
    total: usize,
    first: usize,
    visible: usize,
    row_height: i32,
}
impl VirtualList {
    pub fn new(total: usize) -> Self {
        Self {
            total,
            first: 0,
            visible: 5,
            row_height: 36,
        }
    }
    pub fn first(mut self, v: usize) -> Self {
        self.first = v;
        self
    }
    pub fn visible(mut self, v: usize) -> Self {
        self.visible = v;
        self
    }
    pub fn row_height(mut self, v: i32) -> Self {
        self.row_height = v;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect, row: impl FnMut(usize) -> (String, Action, bool)) {
        ui.data_list(
            rect,
            self.row_height,
            Viewport::new(self.total, self.first, self.visible),
            row,
        );
    }
}
pub struct TreeView<'a> {
    label: &'a str,
    tree: Tree,
    action: Action,
}
impl<'a> TreeView<'a> {
    pub fn new(label: &'a str, tree: Tree, action: Action) -> Self {
        Self {
            label,
            tree,
            action,
        }
    }
    pub fn label(mut self, v: &'a str) -> Self {
        self.label = v;
        self
    }
    pub fn expanded(mut self, key: &str, open: bool) -> Self {
        if open {
            self.tree.expanded.insert(key.to_owned());
        } else {
            self.tree.expanded.remove(key);
        }
        self
    }
    pub fn sort_by_label(mut self, sort: bool) -> Self {
        if sort {
            let mut groups = vec![&mut self.tree.roots];
            while let Some(group) = groups.pop() {
                group.sort_by(|a, b| a.label.cmp(&b.label));
                groups.extend(group.iter_mut().map(|n| &mut n.children));
            }
        }
        self
    }
    pub fn tree(mut self, v: Tree) -> Self {
        self.tree = v;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        ui.tree(rect, self.label, self.tree, self.action);
    }
}
pub struct Grid {
    columns: usize,
    rows: usize,
    gap: i32,
}
impl Grid {
    pub fn new(columns: usize, rows: usize) -> Self {
        Self {
            columns,
            rows,
            gap: 0,
        }
    }
    pub fn columns(mut self, v: usize) -> Self {
        self.columns = v;
        self
    }
    pub fn rows(mut self, v: usize) -> Self {
        self.rows = v;
        self
    }
    pub fn gap(mut self, v: i32) -> Self {
        self.gap = v;
        self
    }
    pub fn cell(&self, rect: Rect, index: usize) -> Option<Rect> {
        data::grid_cell(rect, self.columns, self.rows, self.gap, index)
    }
}
pub struct SplitPane {
    width: i32,
    minimum: i32,
    gutter: i32,
}
impl SplitPane {
    pub fn new(width: i32) -> Self {
        Self {
            width,
            minimum: 0,
            gutter: 0,
        }
    }
    pub fn minimum(mut self, v: i32) -> Self {
        self.minimum = v;
        self
    }
    pub fn gutter(mut self, v: i32) -> Self {
        self.gutter = v;
        self
    }
    pub fn layout(&self, rect: Rect) -> Option<[Rect; 3]> {
        data::horizontal_split(rect, self.width, self.minimum, self.gutter)
    }
}
pub struct Pages {
    total: usize,
    per_page: usize,
    index: usize,
}
impl Pages {
    pub fn new(total: usize) -> Self {
        Self {
            total,
            per_page: 10,
            index: 0,
        }
    }
    pub fn per_page(mut self, v: usize) -> Self {
        self.per_page = v;
        self
    }
    pub fn index(mut self, v: usize) -> Self {
        self.index = v;
        self
    }
    pub fn page(&self) -> Pagination {
        Pagination::new(self.total, self.per_page, self.index)
    }
    pub fn show(
        self,
        ui: &mut Ui,
        rect: Rect,
        select: impl Fn(&mut State, usize) + Clone + 'static,
    ) {
        ui.page_controls(rect, self.page(), select);
    }
}
pub struct BarChart<'a> {
    values: &'a [f64],
    maximum: f64,
    fill: Fill,
}
impl<'a> BarChart<'a> {
    pub fn new(values: &'a [f64]) -> Self {
        Self {
            values,
            maximum: 1.,
            fill: Fill::Plot,
        }
    }
    pub fn maximum(mut self, v: f64) -> Self {
        self.maximum = v;
        self
    }
    pub fn fill(mut self, v: Fill) -> Self {
        self.fill = v;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        ui.bar_chart(rect, self.values, self.maximum, self.fill);
    }
}
pub struct ScatterPlot<'a> {
    points: &'a [(f64, f64)],
    x: Range<f64>,
    y: Range<f64>,
    fill: Fill,
}
impl<'a> ScatterPlot<'a> {
    pub fn new(points: &'a [(f64, f64)]) -> Self {
        Self {
            points,
            x: 0. ..1.,
            y: 0. ..1.,
            fill: Fill::Plot,
        }
    }
    pub fn x_range(mut self, v: Range<f64>) -> Self {
        self.x = v;
        self
    }
    pub fn y_range(mut self, v: Range<f64>) -> Self {
        self.y = v;
        self
    }
    pub fn fill(mut self, v: Fill) -> Self {
        self.fill = v;
        self
    }
    pub fn show(self, ui: &mut Ui, rect: Rect) {
        ui.scatter_plot(rect, self.points, self.x, self.y, self.fill);
    }
}
pub struct Dock {
    targets: Vec<String>,
    drop: Action,
    enabled: bool,
}
impl Dock {
    pub fn new(targets: Vec<String>, drop: Action) -> Self {
        Self {
            targets,
            drop,
            enabled: true,
        }
    }
    pub fn targets(mut self, targets: Vec<String>) -> Self {
        self.targets = targets;
        self
    }
    pub fn drop_action(mut self, drop: Action) -> Self {
        self.drop = drop;
        self
    }
    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
    pub fn lock(mut self, key: &str) -> Self {
        self.targets.retain(|t| t != key);
        self
    }
    pub fn install(self, ui: &mut Ui) {
        if !self.enabled || self.targets.len() < 2 {
            return;
        }
        ui.gestures.push(crate::Gesture::Reorder {
            targets: self.targets,
            drop: self.drop,
        });
    }
}
