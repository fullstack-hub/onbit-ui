//! UI-independent state and layout for lists, tables, trees, and data displays.

use std::collections::BTreeSet;
use std::ops::Range;

use crate::{Action, Button, Fill, State, Style, Ui};

pub type Rect = [i32; 4];

/// A bounded window of logical rows. The source is accessed only for visible indices.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Viewport {
    rows: usize,
    first: usize,
    capacity: usize,
}

impl Viewport {
    pub fn new(rows: usize, first: usize, capacity: usize) -> Self {
        Self {
            rows,
            first: first.min(rows.saturating_sub(capacity)),
            capacity,
        }
    }

    pub fn range(self) -> Range<usize> {
        self.first..self.first.saturating_add(self.capacity).min(self.rows)
    }

    pub fn scroll(self, delta: isize) -> Self {
        Self::new(
            self.rows,
            self.first.saturating_add_signed(delta),
            self.capacity,
        )
    }

    pub fn reveal(self, index: usize) -> Self {
        let index = index.min(self.rows.saturating_sub(1));
        let first = if index < self.first {
            index
        } else if index >= self.range().end {
            index.saturating_add(1).saturating_sub(self.capacity)
        } else {
            self.first
        };
        Self::new(self.rows, first, self.capacity)
    }
}

/// Zero-based pagination. Empty collections expose a zero-length first page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pagination {
    pub index: usize,
    pub pages: usize,
    pub total: usize,
    pub per_page: usize,
}

impl Pagination {
    pub fn new(total: usize, per_page: usize, requested: usize) -> Self {
        let per_page = per_page.max(1);
        let pages = total.div_ceil(per_page).max(1);
        Self {
            index: requested.min(pages - 1),
            pages,
            total,
            per_page,
        }
    }

    pub fn range(self) -> Range<usize> {
        let start = self.index * self.per_page;
        start..start.saturating_add(self.per_page).min(self.total)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode<T> {
    pub key: T,
    pub label: String,
    pub children: Vec<TreeNode<T>>,
}

/// Data and initial expansion for a native tree. Keys identify nodes across platforms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    pub roots: Vec<TreeNode<String>>,
    pub expanded: BTreeSet<String>,
}

impl Ui {
    /// Create a native tree. The action receives the node key and expansion state.
    /// Keep the description stable during unrelated updates to preserve native focus and expansion.
    pub fn tree(&mut self, rect: Rect, label: &str, tree: Tree, action: Action) {
        self.add(rect, label, action, crate::Kind::Tree(tree));
    }
}

/// Depth-first visible rows. Children of collapsed nodes are never visited.
pub fn tree_rows<'a, T: Ord>(
    roots: &'a [TreeNode<T>],
    expanded: &BTreeSet<T>,
) -> impl Iterator<Item = (usize, &'a TreeNode<T>)> {
    let mut stack = vec![(0, roots.iter())];
    std::iter::from_fn(move || {
        loop {
            let (depth, children) = stack.last_mut()?;
            if let Some(node) = children.next() {
                let depth = *depth;
                if !node.children.is_empty() && expanded.contains(&node.key) {
                    stack.push((depth + 1, node.children.iter()));
                }
                return Some((depth, node));
            }
            stack.pop();
        }
    })
}

/// Selection keyed by application identity, so sorting and filtering preserve it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection<T: Ord>(BTreeSet<T>);

impl<T: Ord> Default for Selection<T> {
    fn default() -> Self {
        Self(BTreeSet::new())
    }
}

impl<T: Ord> Selection<T> {
    pub fn toggle(&mut self, key: T) {
        if !self.0.remove(&key) {
            self.0.insert(key);
        }
    }

    pub fn contains(&self, key: &T) -> bool {
        self.0.contains(key)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }
}

/// Unicode case-insensitive matching across the supplied display fields.
pub fn matches_query(query: &str, fields: &[&str]) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || fields
            .iter()
            .any(|field| field.to_lowercase().contains(&query))
}

/// Move the source element into the requested final position.
pub fn move_item<T>(items: &mut [T], source: usize, destination: usize) -> bool {
    if source >= items.len() || destination >= items.len() || source == destination {
        return false;
    }
    if source < destination {
        items[source..=destination].rotate_left(1);
    } else {
        items[destination..=source].rotate_right(1);
    }
    true
}

/// Fill a regular grid, distributing integer roundoff across its tracks.
pub fn grid_cell(rect: Rect, columns: usize, rows: usize, gap: i32, index: usize) -> Option<Rect> {
    if columns == 0 || rows == 0 || index / columns >= rows {
        return None;
    }
    fn track(start: i32, length: i32, count: usize, gap: i32, index: usize) -> Option<(i32, i32)> {
        let count = i64::try_from(count).ok()?;
        let index = i64::try_from(index).ok()?;
        let gap = i64::from(gap.max(0));
        let available = i64::from(length).checked_sub(gap.checked_mul(count - 1)?)?;
        if available < count {
            return None;
        }
        let a = available * index / count;
        let b = available * (index + 1) / count;
        Some((
            i32::try_from(i64::from(start) + a + index * gap).ok()?,
            (b - a) as i32,
        ))
    }
    let (x, w) = track(rect[0], rect[2], columns, gap, index % columns)?;
    let (y, h) = track(rect[1], rect[3], rows, gap, index / columns)?;
    Some([x, y, w, h])
}

/// Split a region into two positive-width panes and a draggable gutter.
pub fn horizontal_split(
    rect: Rect,
    left_width: i32,
    minimum: i32,
    gutter: i32,
) -> Option<[Rect; 3]> {
    let [x, y, w, h] = rect;
    let available = w.checked_sub(gutter)?;
    let minimum = minimum.max(1);
    if h <= 0 || gutter <= 0 || available < minimum.checked_mul(2)? {
        return None;
    }
    let left = left_width.clamp(minimum, available - minimum);
    let seam = x.checked_add(left)?;
    Some([
        [x, y, left, h],
        [seam, y, gutter, h],
        [seam.checked_add(gutter)?, y, available - left, h],
    ])
}

pub struct TableColumn<'a> {
    pub label: &'a str,
    pub sort_action: Action,
    pub width: i32,
    pub ordering: Option<std::cmp::Ordering>,
}

impl Ui {
    /// Render exactly one visible list button per fetched row.
    pub fn data_list(
        &mut self,
        rect: Rect,
        row_height: i32,
        viewport: Viewport,
        mut row: impl FnMut(usize) -> (String, Action, bool),
    ) {
        if row_height <= 0 || rect[2] <= 0 || rect[3] < row_height {
            return;
        }
        // Ui::add otherwise recounts all preceding bound controls for each
        // automatically named row. Count once while retaining the same IDs.
        #[cfg(target_os = "linux")]
        let start = self.items.len();
        let mut action_count = None;
        for (slot, index) in viewport
            .range()
            .take((rect[3] / row_height) as usize)
            .enumerate()
        {
            let (label, mut action, selected) = row(index);
            if action.key().is_empty() && action.is_bound() {
                let count = action_count.get_or_insert_with(|| {
                    self.items
                        .iter()
                        .filter(|item| !item.action.is_empty())
                        .count()
                });
                action = action.id(format!("control-{count}"));
            }
            if !action.key().is_empty()
                && let Some(count) = &mut action_count
            {
                *count += 1;
            }
            self.button(
                [
                    rect[0],
                    rect[1] + slot as i32 * row_height,
                    rect[2],
                    row_height,
                ],
                label,
                action,
                if selected {
                    Button::ActiveRow
                } else {
                    Button::Row
                },
            );
        }
        #[cfg(target_os = "linux")]
        if self.items.len() > start {
            self.data_rows
                .push((start..self.items.len(), viewport.first));
        }
    }

    /// Draw sortable column headers. Pass the same widths when rendering rows.
    pub fn table_header(&mut self, rect: Rect, columns: &[TableColumn<'_>]) {
        let mut x = rect[0];
        let end = x.saturating_add(rect[2]);
        for col in columns {
            let w = col.width.min(end.saturating_sub(x));
            if w <= 0 || rect[3] <= 0 {
                break;
            }
            let label = match col.ordering {
                Some(std::cmp::Ordering::Less) => format!("{} ↑", col.label),
                Some(std::cmp::Ordering::Greater) => format!("{} ↓", col.label),
                _ => col.label.to_owned(),
            };
            self.button(
                [x, rect[1], w, rect[3]],
                label,
                col.sort_action.clone(),
                Button::Normal,
            );
            x += w;
        }
    }

    /// Draw a bounded-width table row that can be selected independently by key.
    pub fn table_row(&mut self, rect: Rect, cells: &[(&str, i32)], action: Action, selected: bool) {
        let mut x = rect[0];
        let end = x.saturating_add(rect[2]);
        if rect[2] <= 0 || rect[3] <= 0 || cells.is_empty() {
            return;
        }
        self.button(
            rect,
            "",
            action,
            if selected {
                Button::ActiveRow
            } else {
                Button::Row
            },
        );
        for (value, width) in cells {
            let w = (*width).min(end.saturating_sub(x));
            if w <= 0 || rect[3] <= 0 {
                break;
            }
            let inset = 8.min(w - 1);
            let cell = [x + inset, rect[1], w - inset, rect[3]];
            self.text(cell, *value, Style::Body);
            x += w;
        }
    }

    /// Render pagination controls. A boundary is displayed as a label.
    pub fn page_controls(
        &mut self,
        rect: Rect,
        page: Pagination,
        on_select: impl Fn(&mut State, usize) + Clone + 'static,
    ) {
        let Some(first) = grid_cell(rect, 3, 1, 8, 0) else {
            return;
        };
        let Some(center) = grid_cell(rect, 3, 1, 8, 1) else {
            return;
        };
        let Some(last) = grid_cell(rect, 3, 1, 8, 2) else {
            return;
        };
        if page.index > 0 {
            self.button(
                first,
                if first[2] < 96 { "Prev" } else { "Previous" },
                {
                    let f = on_select.clone();
                    Action::new(move |s| f(s, page.index - 1))
                },
                Button::Normal,
            );
        } else {
            self.text(first, "First", Style::Muted);
        }
        self.text(
            center,
            format!("{} / {}", page.index + 1, page.pages),
            Style::Body,
        );
        if page.index + 1 < page.pages {
            self.button(
                last,
                "Next",
                Action::new(move |s| on_select(s, page.index + 1)),
                Button::Normal,
            );
        } else {
            self.text(last, "Last", Style::Muted);
        }
    }

    /// Bars share a zero baseline. Invalid samples and non-positive ranges draw no bar.
    pub fn bar_chart(&mut self, rect: Rect, values: &[f64], maximum: f64, fill: Fill) {
        if values.is_empty() || !maximum.is_finite() || maximum <= 0.0 || rect[3] <= 0 {
            return;
        }
        for (index, value) in values.iter().enumerate() {
            let Some([x, y, w, h]) = grid_cell(rect, values.len(), 1, 6, index) else {
                break;
            };
            if !value.is_finite() {
                continue;
            }
            let height = (value.clamp(0.0, maximum) / maximum * f64::from(h)).round() as i32;
            if height > 0 {
                self.panel([x, y + h - height, w, height], fill, 2);
            }
        }
    }

    /// Render a scatter plot within the supplied ranges. Invalid samples are skipped.
    pub fn scatter_plot(
        &mut self,
        rect: Rect,
        samples: &[(f64, f64)],
        x: Range<f64>,
        y: Range<f64>,
        fill: Fill,
    ) {
        let [left, top, width, height] = rect;
        let x_span = x.end - x.start;
        let y_span = y.end - y.start;
        if width < 8
            || height < 8
            || !x_span.is_finite()
            || !y_span.is_finite()
            || x_span <= 0.0
            || y_span <= 0.0
        {
            return;
        }
        for &(sx, sy) in samples {
            if !(x.start..=x.end).contains(&sx) || !(y.start..=y.end).contains(&sy) {
                continue;
            }
            let dx = ((sx - x.start) / x_span * f64::from(width - 8)).round() as i32;
            let dy = ((y.end - sy) / y_span * f64::from(height - 8)).round() as i32;
            self.panel([left + dx, top + dy, 8, 8], fill, 4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_list_only_fetches_visible_rows() {
        let viewport = Viewport::new(100_000, 999_999, 10);
        assert_eq!(viewport.range(), 99_990..100_000);
        assert_eq!(viewport.scroll(isize::MIN).range(), 0..10);
        assert_eq!(viewport.reveal(712).range(), 712..722);
        let mut ui = Ui::default();
        let mut visited = Vec::new();
        ui.data_list([0, 0, 600, 240], 30, viewport, |i| {
            visited.push(i);
            (
                i.to_string(),
                Action::new(move |s| s.set("selected", i.to_string())),
                false,
            )
        });
        assert_eq!(visited, (99_990..99_998).collect::<Vec<_>>());
        assert_eq!(ui.items.len(), visited.len());
    }

    #[test]
    fn list_rows_keep_generated_action_ids_and_current_handlers() {
        let mut ui = Ui::default();
        ui.text([0, 0, 100, 20], "heading", Style::Body);
        ui.button(
            [0, 20, 100, 20],
            "prefix",
            Action::none().id("prefix"),
            Button::Row,
        );
        ui.data_list([0, 40, 100, 120], 20, Viewport::new(6, 0, 6), |i| {
            let action = match i {
                1 => Action::none().id("named"),
                2 => Action::none(),
                4 => Action::set("selected", i.to_string()).id("named2"),
                _ => Action::set("selected", i.to_string()),
            };
            (i.to_string(), action, false)
        });
        let actions: Vec<_> = ui.items.iter().map(|item| item.action.as_str()).collect();
        assert_eq!(
            actions,
            [
                "",
                "prefix",
                "control-1",
                "named",
                "",
                "control-3",
                "named2",
                "control-5"
            ]
        );
        let mut state = State::default();
        ui.items[5].handler.run(&mut state);
        assert_eq!(state.get("selected"), "3");
        ui.items[7].handler.run(&mut state);
        assert_eq!(state.get("selected"), "5");
    }

    #[test]
    fn grid_split_and_paging_boundaries() {
        assert_eq!(
            grid_cell([0, 0, 101, 80], 3, 1, 2, 2),
            Some([68, 0, 33, 80])
        );
        assert!(grid_cell([0, 0, 4, 4], 3, 3, 5, 2).is_none());
        assert!(grid_cell([0, 0, 100, 100], 3, 3, 5, 9).is_none());
        assert_eq!(
            horizontal_split([0, 0, 100, 50], 0, 20, 4).unwrap()[2],
            [24, 0, 76, 50]
        );
        assert_eq!(Pagination::new(81, 20, usize::MAX).range(), 80..81);
        assert_eq!(Pagination::new(0, 0, usize::MAX).range(), 0..0);
    }

    #[test]
    fn selection_visibility_and_reorder_keep_model_identity() {
        let mut order = [1, 2, 3];
        let mut selection = Selection::default();
        selection.toggle(2);
        assert!(move_item(&mut order, 1, 2));
        assert_eq!(order, [1, 3, 2]);
        assert!(selection.contains(&2));
        assert!(!move_item(&mut order, 4, 0));
        assert!(move_item(&mut order, 2, 0));
        assert_eq!(order, [2, 1, 3]);
        let roots = [TreeNode {
            label: "root".to_owned(),
            key: 1,
            children: vec![TreeNode {
                label: "leaf".to_owned(),
                key: 3,
                children: vec![],
            }],
        }];
        assert_eq!(tree_rows(&roots, &BTreeSet::new()).count(), 1);
        assert_eq!(
            tree_rows(&roots, &BTreeSet::from([1]))
                .map(|(d, n)| (d, n.key))
                .collect::<Vec<_>>(),
            [(0, 1), (1, 3)]
        );
    }

    #[test]
    fn plots_handle_invalid_data_and_clip_at_bounds() {
        let mut ui = Ui::default();
        ui.bar_chart([0, 0, 160, 100], &[2.0, f64::NAN, -1.0], 1.0, Fill::Blue);
        assert_eq!(ui.items.len(), 1);
        assert_eq!(ui.items[0].rect[3], 100);
        ui.scatter_plot(
            [0, 0, 100, 100],
            &[(1.0, 0.0), (2.0, 0.0), (f64::NAN, 0.0)],
            0.0..1.0,
            0.0..1.0,
            Fill::Blue,
        );
        assert_eq!(ui.items.len(), 2);
        assert_eq!(ui.items[1].rect, [92, 92, 8, 8]);
    }
}
