//! A list of rows with their own content and height, which creates controls
//! only for the rows in view.
//!
//! The application owns a [`RowList`], shows it in `render` and forwards the
//! callbacks of its [`Application`](crate::Application). Scrolling is that of
//! [`Ui::scroll_area`](crate::Ui::scroll_area).
use crate::{
    Action, AnimationFrame, Button, Fill, Gesture, Modifiers, ScrollAxes, ScrollPosition,
    ScrollRequest, Ui, WindowEvent,
};
use std::{
    borrow::Cow,
    cell::Cell,
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
    time::Duration,
};

/// Space above each row, where the line of a drop position shows.
const GAP: i32 = 2;
/// Smallest height of a row, with its gap.
const SMALLEST: i32 = 8;
/// Rows created before and after those in view.
const OVERSCAN: usize = 4;
/// Distance from an edge at which a drag scrolls.
const EDGE: i32 = 32;
/// Fastest scrolling of a drag, in units per second.
const SPEED: f64 = 900.;

/// What the list does with a pointer or an activated row.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum RowAction {
    Activate(String),
    Press {
        row: Option<String>,
        modifiers: Modifiers,
        /// 0 for an event that repeats the press before it.
        clicks: u32,
    },
    /// The pointer in the window, and from the corner of the visible list.
    Drag([i32; 2], [i32; 2]),
    Release([i32; 2], [i32; 2]),
}

/// The row that the closure of [`RowList::show`] draws.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub index: usize,
    pub key: &'a str,
    pub selected: bool,
    /// Keys act on this row. `false` while the list does not have them.
    pub cursor: bool,
    /// A drag would drop onto this row.
    pub drop_target: bool,
}

/// Where a drag would drop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropTarget {
    /// Between two rows, before the row with this key. `None` is the end.
    Before(Option<String>),
    /// Onto the row with this key.
    On(String),
}

/// Whether a drag points between rows or at them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DropMode {
    #[default]
    Between,
    Onto,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowEvent {
    /// The selected rows changed.
    Selection,
    /// A double click or Return.
    Activate(String),
    /// Rows are dragged. The point is in window coordinates.
    Drag {
        keys: Vec<String>,
        x: i32,
        y: i32,
    },
    /// The drag ended. `target` is `None` outside this list, or where dropping
    /// would change nothing.
    Drop {
        keys: Vec<String>,
        x: i32,
        y: i32,
        target: Option<DropTarget>,
    },
    DragCancelled,
}

/// The answer to a callback that the application forwards.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Response {
    /// The list took the action or event. Render when this is true.
    pub handled: bool,
    pub event: Option<RowEvent>,
}

impl Response {
    fn taken(event: Option<RowEvent>) -> Self {
        Self {
            handled: true,
            event,
        }
    }
}

#[derive(Clone, Debug)]
struct Press {
    row: String,
    /// Select only this row when the pointer is released without a drag.
    collapse: bool,
    dragged: Vec<String>,
}

// Cloned lists share immutable layout data. Focus, selection and pending
// scroll requests remain local to each list.
#[derive(Debug)]
struct VariableRows {
    tops: Vec<i32>,
    named: Option<RowKeys>,
}

#[derive(Debug, Default)]
struct RowKeys {
    order: Vec<Arc<str>>,
    index: HashMap<Arc<str>, usize>,
}

impl RowKeys {
    fn push(&mut self, key: String) {
        let key: Arc<str> = key.into();
        assert!(
            self.index.insert(key.clone(), self.order.len()).is_none(),
            "row {key:?} is repeated"
        );
        self.order.push(key);
    }
}

fn decimal_key(key: &str) -> Option<usize> {
    if key.starts_with('+') || (key.starts_with('0') && key.len() > 1) {
        return None;
    }
    key.parse().ok()
}

#[derive(Clone, Debug)]
enum Rows {
    Variable(Arc<VariableRows>),
    Uniform { count: usize, height: i32 },
}
impl Rows {
    fn named(&self) -> Option<&RowKeys> {
        match self {
            Self::Variable(rows) => rows.named.as_ref(),
            Self::Uniform { .. } => None,
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Variable(rows) => rows.tops.len() - 1,
            Self::Uniform { count, .. } => *count,
        }
    }

    fn key(&self, at: usize) -> Cow<'_, str> {
        match self.named() {
            Some(keys) => Cow::Borrowed(&keys.order[at]),
            None => Cow::Owned(at.to_string()),
        }
    }

    fn index_of(&self, key: &str) -> Option<usize> {
        match self.named() {
            Some(keys) => keys.index.get(key).copied(),
            None => decimal_key(key).filter(|&i| i < self.len()),
        }
    }

    fn top(&self, at: usize) -> i32 {
        match self {
            Self::Variable(rows) => rows.tops[at],
            Self::Uniform { height, .. } => (at as i32) * height,
        }
    }

    fn before(&self, y: f64, inclusive: bool) -> usize {
        match self {
            Self::Variable(rows) => rows.tops[..self.len()].partition_point(|&t| {
                if inclusive {
                    f64::from(t) <= y
                } else {
                    f64::from(t) < y
                }
            }),
            Self::Uniform { count, height } => {
                let n = y / f64::from(*height);
                let end = if inclusive { n.floor() + 1. } else { n.ceil() };
                (end as usize).min(*count)
            }
        }
    }
}

/// Rows, selection, keys and drags of a list. See [`RowList::show`].
#[derive(Clone, Debug)]
pub struct RowList {
    key: String,
    label: String,
    rows: Rows,
    selected: HashSet<String>,
    cursor: Option<String>,
    anchor: Option<String>,
    focused: bool,
    multiple: bool,
    draggable: bool,
    drop_mode: DropMode,
    spoken: fn(&str, usize, usize, bool) -> String,
    offset: f64,
    request: Option<f64>,
    press: Option<Press>,
    /// Where a drag is, from the corner of the visible list.
    hover: Option<[i32; 2]>,
    key_value: Option<String>,
    // What `show` learned, for the callbacks that follow.
    rect: Cell<[i32; 4]>,
    viewport: Cell<i32>,
    rendered: Cell<(usize, usize)>,
    // Keep the same total number of extra rows, favoring the direction
    // of continuous wheel or touch scrolling. Jumps stay symmetric.
    before: usize,
}

fn spoken(name: &str, position: usize, total: usize, selected: bool) -> String {
    let selected = if selected { ", selected" } else { "" };
    format!("{name}, {position} of {total}{selected}")
}

impl RowList {
    /// `key` names the scroll area of the list. Use one key per list.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: "List".into(),
            rows: Rows::Uniform {
                count: 0,
                height: SMALLEST,
            },
            selected: HashSet::new(),
            cursor: None,
            anchor: None,
            focused: false,
            multiple: true,
            draggable: false,
            drop_mode: DropMode::Between,
            spoken,
            offset: 0.,
            request: None,
            press: None,
            hover: None,
            key_value: None,
            rect: Cell::default(),
            viewport: Cell::default(),
            rendered: Cell::default(),
            before: OVERSCAN,
        }
    }
    /// The spoken name of the list.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    /// Whether more than one row can be selected. The default is true.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }
    /// Whether rows can be dragged.
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }
    pub fn drop_mode(mut self, mode: DropMode) -> Self {
        self.drop_mode = mode;
        self
    }
    /// The spoken name of a row, from its name, its position counted from 1,
    /// the number of rows and whether it is selected.
    pub fn spoken(mut self, spoken: fn(&str, usize, usize, bool) -> String) -> Self {
        self.spoken = spoken;
        self
    }

    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.len() == 0
    }
    pub fn index_of(&self, row: &str) -> Option<usize> {
        self.rows.index_of(row)
    }
    pub fn is_selected(&self, row: &str) -> bool {
        self.selected.contains(row)
    }
    /// The selected keys in the order of the rows.
    pub fn selection(&self) -> Vec<&str> {
        // A click or a short drag should look up only the selected rows.
        // For a dense selection the existing key order avoids a large sort.
        if let Some(keys) = self.rows.named()
            && self.selected.len() > keys.order.len() / 8
        {
            return keys
                .order
                .iter()
                .map(AsRef::as_ref)
                .filter(|k| self.selected.contains(*k))
                .collect();
        }
        let mut keys: Vec<_> = self.selected.iter().map(String::as_str).collect();
        keys.sort_by_cached_key(|k| self.index_of(k));
        keys
    }
    /// Replace the selection. Unknown keys are ignored.
    pub fn select<'a>(&mut self, rows: impl IntoIterator<Item = &'a str>) {
        self.selected.clear();
        for row in rows {
            if self.index_of(row).is_some() {
                self.selected.insert(row.to_owned());
                self.cursor = Some(row.to_owned());
                if !self.multiple {
                    break;
                }
            }
        }
        self.anchor = self.cursor.clone();
    }
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }
    pub fn focused(&self) -> bool {
        self.focused
    }
    /// Give or take the keys. A click in the list gives them, and an action of
    /// something else passed to [`RowList::dispatch`] takes them.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
    /// Distance from the start of the content.
    pub fn offset(&self) -> f64 {
        self.offset
    }

    /// Replace the rows, each a unique key and a height in logical units. The
    /// first row in view keeps its place on the screen.
    ///
    /// # Panics
    ///
    /// If a key is repeated.
    pub fn set_rows<K: Into<String>>(&mut self, rows: impl IntoIterator<Item = (K, i32)>) {
        let rows = rows.into_iter();
        let mut tops = Vec::with_capacity(rows.size_hint().0.saturating_add(1));
        tops.push(0_i32);
        let mut named: Option<RowKeys> = None;
        let mut end = 0_i32;
        for (at, (key, height)) in rows.enumerate() {
            let key = key.into();
            // Keep numbered lists compact even when row heights vary.
            // Materialize a numbered prefix once if a custom key follows.
            if named.is_some() || decimal_key(&key) != Some(at) {
                let keys = named.get_or_insert_with(|| {
                    let mut keys = RowKeys::default();
                    for index in 0..at {
                        keys.push(index.to_string());
                    }
                    keys
                });
                keys.push(key);
            }
            end = end.saturating_add(height.max(SMALLEST));
            tops.push(end);
        }
        self.replace_rows(Rows::Variable(Arc::new(VariableRows { tops, named })));
    }

    /// Set equally tall rows with decimal keys from "0" to "count - 1".
    /// This stores only the count and height. Use stable custom keys via
    /// [Self::set_rows] for lists that reorder their data.
    ///
    /// # Panics
    /// If the total height including the final gap exceeds the scroll range.
    pub fn set_uniform_rows(&mut self, count: usize, height: i32) {
        let height = height.max(SMALLEST);
        assert!(
            count <= ((i32::MAX - GAP) / height) as usize,
            "row height exceeds scroll range"
        );
        self.replace_rows(Rows::Uniform { count, height });
    }

    fn replace_rows(&mut self, rows: Rows) {
        // The first surviving row in view, else the nearest one before it.
        let anchor = self.row_at(self.offset).and_then(|first| {
            if self.rows.named().is_none() && rows.named().is_none() {
                return rows.len().checked_sub(1).map(|last| first.min(last));
            }
            (first..self.len())
                .chain((0..first).rev())
                .find(|&i| rows.index_of(&self.rows.key(i)).is_some())
        });
        let offset = anchor.map(|old| {
            let new = rows.index_of(&self.rows.key(old)).unwrap();
            let height = f64::from(rows.top(new + 1) - rows.top(new));
            let within = self.offset - f64::from(self.rows.top(old));
            f64::from(rows.top(new)) + within.min(height - 1.)
        });
        self.rows = rows;
        let kept = |key: &String| self.rows.index_of(key).is_some();
        self.selected.retain(kept);
        for key in [&mut self.cursor, &mut self.anchor] {
            key.take_if(|key| !kept(key));
        }
        if let Some(press) = &mut self.press {
            press.dragged.retain(kept);
            if !kept(&press.row) {
                self.press = None;
                self.hover = None;
            }
        }
        self.move_to(offset.unwrap_or(0.));
    }

    fn content(&self) -> i32 {
        self.rows.top(self.rows.len()).saturating_add(GAP)
    }

    fn move_to(&mut self, offset: f64) {
        let limit = f64::from((self.content() - self.viewport.get()).max(0));
        // Without a view the limit is not known yet.
        let offset = if self.viewport.get() > 0 {
            offset.clamp(0., limit)
        } else {
            offset.max(0.)
        };
        if offset != self.offset {
            self.offset = offset;
            self.request = Some(offset);
        }
    }

    /// The row that covers a distance from the start of the content.
    fn row_at(&self, y: f64) -> Option<usize> {
        let above = self.rows.before(y, true);
        self.rows.len().checked_sub(1)?;
        Some(above.saturating_sub(1))
    }

    fn in_view(&self, height: i32) -> Range<usize> {
        let Some(first) = self.row_at(self.offset) else {
            return 0..0;
        };
        let end = self.offset + f64::from(height);
        let last = self.rows.before(end, false);
        first..last.max(first + 1)
    }

    /// Scroll the shortest distance that shows a row.
    pub fn reveal(&mut self, row: &str) {
        let Some(at) = self.index_of(row) else {
            return;
        };
        let (top, end) = (
            f64::from(self.rows.top(at)),
            f64::from(self.rows.top(at + 1) + GAP),
        );
        let view = f64::from(self.viewport.get().max(1));
        self.move_to(self.offset.max(end - view).min(top));
    }

    fn action_key(&self, row: &str) -> String {
        let mut id = String::with_capacity(self.key.len() + 1 + row.len());
        id.push_str(&self.key);
        id.push('/');
        id.push_str(row);
        id
    }

    /// Show the list in `rect`. `row` adds the content of one row to its
    /// rectangle and returns its spoken name.
    ///
    /// Each row is one button under that content. Put labels, icons and boxes
    /// inside the rectangle, and before any control of the row.
    pub fn show(
        &self,
        ui: &mut Ui,
        rect: [i32; 4],
        mut row: impl FnMut(&mut Ui, [i32; 4], Row<'_>) -> String,
    ) {
        self.rect.set(rect);
        if self.viewport.get() <= 0 {
            self.viewport.set(rect[3]);
        }
        let view = self.in_view(self.viewport.get().max(rect[3]));
        let after = 2 * OVERSCAN - self.before;
        let mut range =
            view.start.saturating_sub(self.before)..(view.end + after).min(self.rows.len());
        // At an edge, keep the part of the previous window that still
        // fits in the overscan budget. A small reversal can then scroll
        // back through the same native rows. Initial draws and jumps
        // keep the smaller symmetric buffer.
        if self.before != OVERSCAN {
            let (start, end) = self.rendered.get();
            let limit = view.len() + 2 * OVERSCAN;
            if range.start == 0 && start < range.end {
                range.end = range.end.max(end.min(limit).min(self.rows.len()));
            } else if range.end == self.rows.len() && end > range.start {
                range.start = range.start.min(start.max(range.end.saturating_sub(limit)));
            }
        }
        self.rendered.set((range.start, range.end));
        let target = self.drop_target();
        let content = [rect[2], self.content()];
        let axes = ScrollAxes::Vertical;
        ui.scroll_area(rect, self.key.clone(), axes, content, |ui, [x, y, w, h]| {
            let mut buttons = Vec::with_capacity(range.len());
            ui.action_labels.reserve(range.len());
            ui.items.reserve(range.len());
            for index in range {
                let key = &*self.rows.key(index);
                let top = y + self.rows.top(index) + GAP;
                let area = [
                    x,
                    top,
                    w,
                    self.rows.top(index + 1) - self.rows.top(index) - GAP,
                ];
                let selected = self.selected.contains(key);
                let cursor = self.focused && self.cursor.as_deref() == Some(key);
                let drop_target = matches!(&target, Some(DropTarget::On(on)) if on == key);
                let id = self.action_key(key);
                let action = Action::message(RowAction::Activate(key.to_owned())).id(id.clone());
                let style = if selected || drop_target {
                    Button::ActiveRow
                } else {
                    Button::Row
                };
                ui.button(area, "", action, style);
                let name = row(
                    ui,
                    area,
                    Row {
                        index,
                        key,
                        selected,
                        cursor,
                        drop_target,
                    },
                );
                if cursor {
                    ui.panel([area[0], area[1], 3, area[3]], Fill::Blue, 1);
                }
                let total = self.rows.len();
                ui.label_action(id.clone(), (self.spoken)(&name, index + 1, total, selected));
                buttons.push(id);
            }
            if let Some(DropTarget::Before(before)) = &target {
                let at = before
                    .as_deref()
                    .and_then(|key| self.index_of(key))
                    .unwrap_or(self.rows.len());
                ui.panel([x, y + self.rows.top(at), w, GAP], Fill::Blue, 0);
            }
            ui.gestures.push(Gesture::Rows {
                key: self.key.clone(),
                label: self.label.clone(),
                rect: [x, y, w, h],
                rows: buttons,
                draggable: self.draggable,
            });
        });
    }

    /// Forward `Application::scrolled`. Returns whether other rows are needed.
    pub fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
        if area != self.key {
            return false;
        }
        let delta = position.offset[1] - self.offset;
        if delta.abs() > f64::from(position.viewport[1]) {
            self.before = OVERSCAN;
        } else if delta > 0. {
            self.before = 1;
        } else if delta < 0. {
            self.before = 2 * OVERSCAN - 1;
        }
        self.offset = position.offset[1];
        self.viewport.set(position.viewport[1]);
        let needed = self.in_view(position.viewport[1]);
        let (start, end) = self.rendered.get();
        needed.start < start || needed.end > end
    }

    /// Forward `Application::take_scroll_request`.
    pub fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
        let offset = self.request.take()?;
        Some(ScrollRequest::to(self.key.clone(), 0., offset))
    }

    /// Forward every `Application::dispatch`. An action of something else
    /// takes the keys from the list.
    pub fn dispatch(&mut self, action: &Action) -> Response {
        let ours = |key: &str| {
            key == self.key
                || key
                    .strip_prefix(&self.key)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        let Some(request) = action
            .get::<RowAction>()
            .filter(|_| ours(action.key()))
            .cloned()
        else {
            self.focused = false;
            return Response::default();
        };
        self.focused = true;
        match request {
            RowAction::Activate(row) => {
                let changed = self.click(&row, Modifiers::default());
                Response::taken(changed.then_some(RowEvent::Selection))
            }
            RowAction::Press {
                row,
                modifiers,
                clicks,
            } => Response::taken(self.pressed(row, modifiers, clicks)),
            RowAction::Drag(point, local) => Response::taken(self.dragged(point, local)),
            RowAction::Release(point, local) => Response::taken(self.released(point, local)),
        }
    }

    fn pressed(
        &mut self,
        row: Option<String>,
        modifiers: Modifiers,
        clicks: u32,
    ) -> Option<RowEvent> {
        self.press = None;
        self.hover = None;
        let plain = !modifiers.shift && !primary(modifiers);
        let Some(row) = row.filter(|row| self.index_of(row).is_some()) else {
            let had = plain && !self.selected.is_empty();
            if had {
                self.selected.clear();
                self.anchor = None;
            }
            return had.then_some(RowEvent::Selection);
        };
        if clicks == 0 {
            return None;
        }
        if clicks >= 2 && plain {
            self.click(&row, modifiers);
            return Some(RowEvent::Activate(row));
        }
        // A press on one of several selected rows may drag all of them.
        let collapse = plain && self.draggable && self.selected.contains(&row);
        let changed = !collapse && self.click(&row, modifiers);
        if collapse {
            self.cursor = Some(row.clone());
        }
        if self.draggable && self.selected.contains(&row) {
            let dragged = self.selection().into_iter().map(str::to_owned).collect();
            self.press = Some(Press {
                row,
                collapse,
                dragged,
            });
        }
        changed.then_some(RowEvent::Selection)
    }

    /// Apply a click and report whether the selection changed.
    fn click(&mut self, row: &str, modifiers: Modifiers) -> bool {
        let Some(at) = self.index_of(row) else {
            return false;
        };
        let before = self.selected.clone();
        if self.multiple && modifiers.shift {
            self.extend(at, primary(modifiers));
        } else {
            if self.multiple && primary(modifiers) {
                if !self.selected.remove(row) {
                    self.selected.insert(row.to_owned());
                }
            } else {
                self.selected.clear();
                self.selected.insert(row.to_owned());
            }
            self.anchor = Some(row.to_owned());
        }
        self.cursor = Some(row.to_owned());
        before != self.selected
    }

    /// Select from the anchor to a row.
    fn extend(&mut self, to: usize, keep: bool) {
        let from = self.anchor.as_deref().and_then(|key| self.index_of(key));
        let from = from.unwrap_or(to);
        if !keep {
            self.selected.clear();
        }
        let range = from.min(to)..=from.max(to);
        self.selected
            .extend(range.map(|i| self.rows.key(i).into_owned()));
        self.anchor = Some(self.rows.key(from).into_owned());
        self.cursor = Some(self.rows.key(to).into_owned());
    }

    fn dragged(&mut self, point: [i32; 2], local: [i32; 2]) -> Option<RowEvent> {
        let keys = self.press.as_ref()?.dragged.clone();
        self.hover = Some(local);
        Some(RowEvent::Drag {
            keys,
            x: point[0],
            y: point[1],
        })
    }

    fn released(&mut self, [x, y]: [i32; 2], local: [i32; 2]) -> Option<RowEvent> {
        let press = self.press.clone()?;
        let drag = self.hover.is_some();
        if drag {
            self.hover = Some(local);
        }
        let target = self.drop_target();
        self.press = None;
        self.hover = None;
        if drag {
            Some(RowEvent::Drop {
                keys: press.dragged,
                x,
                y,
                target,
            })
        } else {
            (press.collapse && self.click(&press.row, Modifiers::default()))
                .then_some(RowEvent::Selection)
        }
    }

    /// Show where a drag from elsewhere would drop, for example files in
    /// `Application::file_drag` or the rows of another list. The point is in
    /// window coordinates. Returns the target, or `None` outside the list.
    pub fn drag_over(&mut self, x: i32, y: i32) -> Option<DropTarget> {
        let [left, top, ..] = self.rect.get();
        self.hover = Some([x - left, y - top]);
        self.drop_target()
    }

    /// The drag from elsewhere left or ended.
    pub fn drag_leave(&mut self) {
        self.hover = None;
    }

    /// Where the current drag would drop.
    pub fn drop_target(&self) -> Option<DropTarget> {
        let [x, y] = self.hover?;
        let [_, _, width, height] = self.rect.get();
        if x < 0 || y < 0 || x >= width || y >= height {
            return None;
        }
        let y = self.offset + f64::from(y);
        let dragged: HashSet<&str> = self
            .press
            .iter()
            .flat_map(|press| press.dragged.iter().map(String::as_str))
            .collect();
        let moves = |at: usize| !dragged.contains(&*self.rows.key(at));
        let end = f64::from(self.content());
        if self.drop_mode == DropMode::Onto {
            let at = self.row_at(y).filter(|_| y < end)?;
            return moves(at).then(|| DropTarget::On(self.rows.key(at).into_owned()));
        }
        let mut at = self.row_at(y).map_or(0, |at| {
            let middle = (f64::from(self.rows.top(at)) + f64::from(self.rows.top(at + 1))) / 2.;
            at + usize::from(y >= middle)
        });
        // Dropping next to or between the dragged rows may leave them.
        if !dragged.is_empty() {
            let order = |skip: usize| {
                let rest = |range: Range<usize>| range.filter(|&i| moves(i));
                rest(0..skip)
                    .chain((0..self.rows.len()).filter(|&i| !moves(i)))
                    .chain(rest(skip..self.rows.len()))
                    .eq(0..self.rows.len())
            };
            if order(at) {
                return None;
            }
        }
        while at < self.rows.len() && !moves(at) {
            at += 1;
        }
        Some(DropTarget::Before(
            (at < self.len()).then(|| self.rows.key(at).into_owned()),
        ))
    }

    /// Drop a drag of the list. Returns whether one was in progress.
    fn cancel(&mut self) -> bool {
        let dragging = self.press.is_some() && self.hover.is_some();
        self.press = None;
        self.hover = None;
        dragging
    }

    /// Forward `Application::key_value`, so that select all follows the
    /// keyboard layout.
    pub fn key_value(&mut self, value: Option<&str>) {
        self.key_value = value.map(str::to_owned);
    }

    /// Forward `Application::window_event` and return `handled` from it. Then
    /// request a redraw, because keys do not render.
    pub fn window_event(&mut self, event: &WindowEvent) -> Response {
        match *event {
            WindowEvent::Key {
                code,
                pressed: true,
                modifiers,
                ..
            } if self.focused && !modifiers.alt => self.pressed_key(code, modifiers),
            WindowEvent::CancelInput | WindowEvent::Focused(false) => {
                let cancelled = self.cancel();
                Response {
                    handled: false,
                    event: cancelled.then_some(RowEvent::DragCancelled),
                }
            }
            _ => Response::default(),
        }
    }

    fn pressed_key(&mut self, code: &str, modifiers: Modifiers) -> Response {
        if code == "Escape" && self.hover.is_some() {
            self.cancel();
            return Response::taken(Some(RowEvent::DragCancelled));
        }
        if primary(modifiers) {
            let letter = self.key_value.as_deref();
            let letter = letter.filter(|v| v.chars().all(|c| c.is_ascii_alphabetic()));
            let all = letter.map_or(code == "KeyA", |v| v.eq_ignore_ascii_case("a"));
            if !all || !self.multiple || modifiers.shift {
                return Response::default();
            }
            let changed = self.selected.len() != self.rows.len();
            self.selected
                .extend((0..self.len()).map(|i| self.rows.key(i).into_owned()));
            return Response::taken(changed.then_some(RowEvent::Selection));
        }
        if modifiers.control || modifiers.meta {
            return Response::default();
        }
        if matches!(code, "Enter" | "NumpadEnter") {
            let row = self.cursor.clone();
            return row.map_or_else(Response::default, |row| {
                Response::taken(Some(RowEvent::Activate(row)))
            });
        }
        if self.rows.len() == 0 {
            return Response::default();
        }
        let last = self.rows.len() - 1;
        let at = self.cursor.as_deref().and_then(|key| self.index_of(key));
        // A page keeps one row of the view.
        let page = |at: usize, down: bool| {
            let height = self.rows.top(at + 1) - self.rows.top(at);
            let by = (self.viewport.get() - height).max(1);
            let y = if down {
                self.rows.top(at).saturating_add(by)
            } else {
                self.rows.top(at).saturating_sub(by)
            };
            let found = self.row_at(f64::from(y)).unwrap_or(0);
            if down {
                found.max(at + 1).min(last)
            } else {
                found.min(at.saturating_sub(1))
            }
        };
        let to = match (code, at) {
            ("ArrowUp" | "ArrowDown" | "PageUp" | "PageDown", None) => {
                self.row_at(self.offset).unwrap_or(0)
            }
            ("ArrowUp", Some(at)) => at.saturating_sub(1),
            ("ArrowDown", Some(at)) => (at + 1).min(last),
            ("PageUp", Some(at)) => page(at, false),
            ("PageDown", Some(at)) => page(at, true),
            ("Home", _) => 0,
            ("End", _) => last,
            _ => return Response::default(),
        };
        let before = self.selected.clone();
        let row = self.rows.key(to).into_owned();
        if self.multiple && modifiers.shift {
            self.extend(to, false);
        } else {
            self.click(&row, Modifiers::default());
        }
        self.reveal(&row);
        let changed = before != self.selected;
        Response::taken(changed.then_some(RowEvent::Selection))
    }

    /// How fast a drag at its current place scrolls, negative upwards.
    fn scrolling(&self) -> f64 {
        let Some([x, y]) = self.hover else {
            return 0.;
        };
        let [_, _, width, height] = self.rect.get();
        if x < 0 || x >= width {
            return 0.;
        }
        let edge = EDGE.min(height / 4).max(1);
        let limit = f64::from((self.content() - self.viewport.get()).max(0));
        let depth = if y < edge && self.offset > 0. {
            y - edge
        } else if y >= height - edge && self.offset < limit {
            y - (height - edge) + 1
        } else {
            0
        };
        SPEED * f64::from(depth.clamp(-edge, edge)) / f64::from(edge)
    }

    /// Forward `Application::wants_animation_frames`.
    pub fn wants_animation_frames(&self) -> bool {
        self.scrolling() != 0.
    }

    /// Forward `Application::animation_frame`. A drag near an edge scrolls.
    pub fn animation_frame(&mut self, frame: AnimationFrame) -> bool {
        let speed = self.scrolling();
        if speed == 0. {
            return false;
        }
        // The first frame has no delta, and a hidden window leaves a gap.
        let passed = frame
            .delta
            .clamp(Duration::from_millis(16), Duration::from_millis(50));
        self.move_to(self.offset + speed * passed.as_secs_f64());
        true
    }
}

/// The modifier that adds to a selection.
fn primary(modifiers: Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.meta
    } else {
        modifiers.control
    }
}

#[cfg(test)]
mod tests;
