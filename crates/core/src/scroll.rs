//! Rectangles that clip their content and scroll it.
//!
//! An area owns the items, gestures, cursor and drag regions that are added
//! inside its closure. They stay in the flat lists of [`Ui`], as a contiguous
//! range, so an index still names one native control. Their rectangles are
//! window coordinates as if the area were scrolled to its start. The backend
//! keeps the current offset in the mounted view, and moves native content
//! without another render.
use crate::{Kind, Ui};
use std::ops::Range;

/// End of the ranges while the closure of an area runs.
const OPEN: usize = usize::MAX;

/// Directions in which an area scrolls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollAxes {
    #[default]
    Vertical,
    Horizontal,
    Both,
}

impl ScrollAxes {
    pub fn horizontal(self) -> bool {
        self != Self::Vertical
    }
    pub fn vertical(self) -> bool {
        self != Self::Horizontal
    }
}

/// What an area shows, in logical units relative to its content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollPosition {
    /// Distance from the start of the content. It never leaves the content,
    /// also while macOS stretches it past an edge.
    pub offset: [f64; 2],
    /// Visible size, without scroll bars that take up space.
    pub viewport: [i32; 2],
    pub content: [i32; 2],
}

impl ScrollPosition {
    /// The visible part of the content as [x, y, width, height], rounded
    /// outwards to whole units.
    pub fn visible(self) -> [i32; 4] {
        let span = |axis: usize| {
            let start = self.offset[axis].floor();
            let end = (self.offset[axis] + f64::from(self.viewport[axis])).ceil();
            (start as i32, (end - start) as i32)
        };
        let ((x, w), (y, h)) = (span(0), span(1));
        [x, y, w, h]
    }
}

/// Where to scroll. Rectangles and offsets are relative to the content.
#[derive(Clone, Debug, PartialEq)]
pub enum ScrollTarget {
    Offset([f64; 2]),
    /// Move the shortest distance that shows this rectangle.
    Reveal([i32; 4]),
    /// Move the shortest distance that shows the control with this action key.
    Item(String),
}

/// See [`Application::take_scroll_request`](crate::Application::take_scroll_request).
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollRequest {
    pub area: String,
    pub target: ScrollTarget,
}

impl ScrollRequest {
    pub fn to(area: impl Into<String>, x: f64, y: f64) -> Self {
        Self {
            area: area.into(),
            target: ScrollTarget::Offset([x, y]),
        }
    }
    pub fn reveal(area: impl Into<String>, rect: [i32; 4]) -> Self {
        Self {
            area: area.into(),
            target: ScrollTarget::Reveal(rect),
        }
    }
    pub fn item(area: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            area: area.into(),
            target: ScrollTarget::Item(action.into()),
        }
    }
}

/// An area recorded by [`Ui::scroll_area`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollArea {
    pub key: String,
    pub rect: [i32; 4],
    pub content: [i32; 2],
    pub axes: ScrollAxes,
    pub items: Range<usize>,
    pub gestures: Range<usize>,
    pub cursors: Range<usize>,
    pub drag_regions: Range<usize>,
    /// Written by the backend in the mounted view.
    #[doc(hidden)]
    pub offset: [f64; 2],
    #[doc(hidden)]
    pub viewport: [i32; 2],
}

impl ScrollArea {
    pub fn position(&self) -> ScrollPosition {
        ScrollPosition {
            offset: self.offset,
            viewport: self.viewport,
            content: self.content,
        }
    }

    /// The largest offset.
    pub fn limit(&self) -> [f64; 2] {
        let range = |axis: usize, scrolls: bool| {
            if scrolls {
                f64::from((self.content[axis].saturating_sub(self.viewport[axis])).max(0))
            } else {
                0.
            }
        };
        [
            range(0, self.axes.horizontal()),
            range(1, self.axes.vertical()),
        ]
    }

    pub fn clamp(&self, offset: [f64; 2]) -> [f64; 2] {
        let limit = self.limit();
        [0, 1].map(|axis| {
            if offset[axis].is_finite() {
                offset[axis].clamp(0., limit[axis])
            } else {
                0.
            }
        })
    }

    /// The nearest offset that shows `rect`, given relative to the content.
    /// The start wins when the rectangle is larger than the viewport.
    pub fn reveal(&self, rect: [i32; 4]) -> [f64; 2] {
        self.clamp([0, 1].map(|axis| {
            let start = f64::from(rect[axis]);
            let end = start + f64::from(rect[axis + 2].max(0));
            self.offset[axis]
                .max(end - f64::from(self.viewport[axis]))
                .min(start)
        }))
    }

    /// A rectangle inside the area, relative to the content.
    pub fn relative(&self, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        [
            x.saturating_sub(self.rect[0]),
            y.saturating_sub(self.rect[1]),
            w,
            h,
        ]
    }

    fn visible_point(&self, x: i32, y: i32) -> bool {
        let [left, top, ..] = self.rect;
        x >= left
            && y >= top
            && x < left.saturating_add(self.viewport[0])
            && y < top.saturating_add(self.viewport[1])
    }

    fn content_point(&self, x: i32, y: i32) -> (i32, i32) {
        let moved = |n: i32, by: f64| (f64::from(n) + by).floor() as i32;
        (moved(x, self.offset[0]), moved(y, self.offset[1]))
    }
}

impl Ui {
    /// Clip the items added by `children` to `rect` and scroll them over
    /// `content`, a width and a height. A direction in `axes` that does not
    /// scroll takes its size from `rect`.
    ///
    /// The closure receives the rectangle of the whole content. Place items in
    /// it with window coordinates, as elsewhere. The key identifies the area
    /// in later renders: its position, native controls and focus are kept.
    /// Items added after this call appear above the area.
    ///
    /// # Panics
    ///
    /// If an area is added inside another one, or a key is repeated.
    pub fn scroll_area(
        &mut self,
        rect: [i32; 4],
        key: impl Into<String>,
        axes: ScrollAxes,
        content: [i32; 2],
        children: impl FnOnce(&mut Ui, [i32; 4]),
    ) {
        let key = key.into();
        if let Some(open) = self.scrolls.last().filter(|area| area.items.end == OPEN) {
            panic!(
                "scroll area {key:?} is inside another scroll area {:?}",
                open.key
            );
        }
        assert!(
            self.scrolls.iter().all(|area| area.key != key),
            "scroll area {key:?} is repeated"
        );
        let size = [rect[2].max(0), rect[3].max(0)];
        let content = [
            if axes.horizontal() {
                content[0].max(0)
            } else {
                size[0]
            },
            if axes.vertical() {
                content[1].max(0)
            } else {
                size[1]
            },
        ];
        let inner = [rect[0], rect[1], content[0], content[1]];
        let viewport = self.viewport.replace(inner);
        let index = self.scrolls.len();
        self.scrolls.push(ScrollArea {
            key,
            rect: [rect[0], rect[1], size[0], size[1]],
            content,
            axes,
            items: self.items.len()..OPEN,
            gestures: self.gestures.len()..OPEN,
            cursors: self.cursors.len()..OPEN,
            drag_regions: self.drag_regions.len()..OPEN,
            offset: [0.; 2],
            viewport: size,
        });
        children(self, inner);
        self.viewport = viewport;
        let area = &mut self.scrolls[index];
        area.items.end = self.items.len();
        area.gestures.end = self.gestures.len();
        area.cursors.end = self.cursors.len();
        area.drag_regions.end = self.drag_regions.len();
    }

    /// The key of the area whose closure is running.
    pub(crate) fn open_area(&self) -> Option<&str> {
        let area = self.scrolls.last().filter(|area| area.items.end == OPEN)?;
        Some(&area.key)
    }

    /// Index in `scrolls` of the area that owns an item.
    pub fn scroll_of(&self, item: usize) -> Option<usize> {
        self.scrolls
            .iter()
            .position(|area| area.items.contains(&item))
    }

    /// Where an item sits in its native parent: the key of its area, and its
    /// rectangle relative to that area or to the window.
    pub fn place(&self, item: usize) -> (Option<&str>, [i32; 4]) {
        let rect = self.items[item].rect;
        self.scroll_of(item).map_or((None, rect), |area| {
            let area = &self.scrolls[area];
            (Some(&area.key), area.relative(rect))
        })
    }

    /// The point to compare with the rectangles of an element. `None` when the
    /// element's area does not show anything there.
    fn point_in(&self, owner: Option<&ScrollArea>, x: i32, y: i32) -> Option<(i32, i32)> {
        match owner {
            None => Some((x, y)),
            Some(area) => area.visible_point(x, y).then(|| area.content_point(x, y)),
        }
    }

    /// Whether a window point is over the visible part of an item.
    pub fn item_contains(&self, item: usize, x: i32, y: i32) -> bool {
        let owner = self.scrolls.iter().find(|a| a.items.contains(&item));
        self.point_in(owner, x, y)
            .is_some_and(|(x, y)| contains(self.items[item].rect, x, y))
    }

    /// A window point in the coordinates of a gesture's rectangles. `None`
    /// outside the visible part of its area.
    pub fn gesture_point(&self, gesture: usize, x: i32, y: i32) -> Option<(i32, i32)> {
        let owner = self.scrolls.iter().find(|a| a.gestures.contains(&gesture));
        self.point_in(owner, x, y)
    }

    /// As [`Ui::gesture_point`], also outside the visible part. For a drag
    /// that began inside.
    pub fn gesture_drag_point(&self, gesture: usize, x: i32, y: i32) -> (i32, i32) {
        self.scrolls
            .iter()
            .find(|a| a.gestures.contains(&gesture))
            .map_or((x, y), |area| area.content_point(x, y))
    }

    pub(crate) fn cursor_contains(&self, region: usize, x: i32, y: i32) -> bool {
        let owner = self.scrolls.iter().find(|a| a.cursors.contains(&region));
        self.point_in(owner, x, y)
            .is_some_and(|(x, y)| contains(self.cursors[region].rect, x, y))
    }

    pub(crate) fn drag_region_contains(&self, region: usize, x: i32, y: i32) -> bool {
        let mut areas = self.scrolls.iter();
        let owner = areas.find(|a| a.drag_regions.contains(&region));
        self.point_in(owner, x, y)
            .is_some_and(|(x, y)| contains(self.drag_regions[region].rect, x, y))
    }

    /// The visible part of an item in window coordinates.
    pub fn visible_rect(&self, item: usize) -> Option<[i32; 4]> {
        let [x, y, w, h] = self.items[item].rect;
        let shown = match self.scroll_of(item) {
            None => [x, y, w, h],
            Some(area) => {
                let area = &self.scrolls[area];
                let moved = |n: i32, by: f64| (f64::from(n) - by).round() as i32;
                let (x, y) = (moved(x, area.offset[0]), moved(y, area.offset[1]));
                let [left, top, ..] = area.rect;
                let (a, b) = (x.max(left), y.max(top));
                let right = x.saturating_add(w).min(left + area.viewport[0]);
                let bottom = y.saturating_add(h).min(top + area.viewport[1]);
                [a, b, right.saturating_sub(a), bottom.saturating_sub(b)]
            }
        };
        (shown[2] > 0 && shown[3] > 0).then_some(shown)
    }

    /// Index of the topmost area with content at a window point.
    pub fn scroll_at(&self, x: i32, y: i32) -> Option<usize> {
        let area = self
            .scrolls
            .iter()
            .rposition(|area| contains(area.rect, x, y))?;
        // A control or panel above the area keeps its own wheel behavior.
        let covered = (self.scrolls[area].items.end..self.items.len()).any(|item| {
            !matches!(self.items[item].kind, Kind::Text(_) | Kind::Icon(..))
                && self.item_contains(item, x, y)
        });
        (!covered).then_some(area)
    }

    /// Continue at the positions of the previously mounted view.
    pub fn keep_scroll(&mut self, old: &Ui) {
        for area in &mut self.scrolls {
            if let Some(old) = old.scrolls.iter().find(|old| old.key == area.key) {
                // The bars that took up space are likely to do so again.
                area.viewport = [0, 1].map(|axis| {
                    let bars = old.rect[axis + 2] - old.viewport[axis];
                    (area.rect[axis + 2] - bars).max(0)
                });
                area.offset = area.clamp(old.offset);
            }
        }
    }

    /// The area and offset for a request, or `None` for an unknown key.
    pub fn resolve_scroll(&self, request: &ScrollRequest) -> Option<(usize, [f64; 2])> {
        let index = self
            .scrolls
            .iter()
            .position(|area| area.key == request.area)?;
        let area = &self.scrolls[index];
        let offset = match &request.target {
            ScrollTarget::Offset(offset) => area.clamp(*offset),
            ScrollTarget::Reveal(rect) => area.reveal(*rect),
            ScrollTarget::Item(key) => {
                let item = self.items[area.items.clone()]
                    .iter()
                    .find(|item| !key.is_empty() && item.action == *key)?;
                area.reveal(area.relative(item.rect))
            }
        };
        Some((index, offset))
    }
}

fn contains([left, top, w, h]: [i32; 4], x: i32, y: i32) -> bool {
    x >= left && y >= top && x < left.saturating_add(w) && y < top.saturating_add(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Button, Cursor, Fill, Style};

    fn list(rows: i32) -> Ui {
        let mut ui = Ui::default();
        ui.panel([0, 0, 400, 300], Fill::Canvas, 0);
        ui.scroll_area(
            [20, 40, 200, 100],
            "list",
            ScrollAxes::Vertical,
            [999, rows * 30],
            |ui, [x, y, w, _]| {
                for row in 0..rows {
                    let rect = [x, y + row * 30, w, 30];
                    let id = Action::none().id(format!("row-{row}"));
                    ui.button(rect, format!("Row {row}"), id, Button::Row);
                }
                ui.cursor([x, y + 300, w, 30], Cursor::Pointer);
                ui.drag_region([x, y + 330, w, 30]);
            },
        );
        ui.button([300, 40, 60, 30], "Add", Action::none(), Button::Normal);
        ui
    }

    #[test]
    fn an_area_owns_what_its_closure_adds() {
        let ui = list(20);
        let area = &ui.scrolls[0];
        assert_eq!(area.items, 1..21);
        assert_eq!(
            (area.cursors.clone(), area.drag_regions.clone()),
            (0..1, 0..1)
        );
        // The fixed direction follows the area.
        assert_eq!(area.content, [200, 600]);
        assert_eq!(area.limit(), [0., 500.]);
        assert_eq!(ui.scroll_of(0), None);
        assert_eq!(ui.scroll_of(20), Some(0));
        assert_eq!(ui.scroll_of(21), None);
        assert_eq!(ui.viewport, None);
    }

    #[test]
    fn points_and_rectangles_follow_the_offset_and_the_clip() {
        let mut ui = list(20);
        assert!(ui.item_contains(1, 30, 45));
        assert_eq!(ui.visible_rect(4), Some([20, 130, 200, 10]));
        assert_eq!(ui.visible_rect(5), None);
        // Row 5 lies at window y 190 before scrolling, below the area.
        assert!(!ui.item_contains(6, 30, 195));
        ui.scrolls[0].offset = [0., 300.];
        assert!(ui.item_contains(11, 30, 45));
        assert!(!ui.item_contains(1, 30, 45));
        assert_eq!(ui.visible_rect(10), None);
        assert_eq!(ui.visible_rect(11), Some([20, 40, 200, 30]));
        assert_eq!(ui.cursor_at(30, 45), Some(Cursor::Pointer));
        assert_eq!(ui.cursor_at(30, 345), None);
        // Controls stay excluded, and an empty strip drags the window.
        assert!(!ui.drags_window(30, 75));
        assert_eq!(ui.visible_rect(21), Some([300, 40, 60, 30]));
        assert!(ui.item_contains(21, 310, 45));
    }

    #[test]
    fn revealing_moves_the_shortest_distance() {
        let mut ui = list(20);
        let area = &mut ui.scrolls[0];
        assert_eq!(area.reveal([0, 30, 200, 30]), [0., 0.]);
        assert_eq!(area.reveal([0, 90, 200, 30]), [0., 20.]);
        area.offset = [0., 200.];
        assert_eq!(area.reveal([0, 90, 200, 30]), [0., 90.]);
        // Larger than the viewport: show the start.
        assert_eq!(area.reveal([0, 250, 200, 200]), [0., 250.]);
        assert_eq!(area.reveal([0, 5000, 200, 30]), [0., 500.]);
        assert_eq!(area.clamp([40., f64::NAN]), [0., 0.]);

        let item = ScrollRequest::item("list", "row-19");
        assert_eq!(ui.resolve_scroll(&item), Some((0, [0., 500.])));
        assert_eq!(ui.resolve_scroll(&ScrollRequest::item("list", "x")), None);
        assert_eq!(ui.resolve_scroll(&ScrollRequest::to("other", 0., 0.)), None);
        let to = ScrollRequest::to("list", 0., 90.5);
        assert_eq!(ui.resolve_scroll(&to), Some((0, [0., 90.5])));
    }

    #[test]
    fn the_position_survives_a_render_and_shrinks_with_the_content() {
        let mut old = list(20);
        old.scrolls[0].viewport = [185, 100];
        old.scrolls[0].offset = [0., 420.5];
        let mut next = list(20);
        next.keep_scroll(&old);
        assert_eq!(next.scrolls[0].offset, [0., 420.5]);
        assert_eq!(next.scrolls[0].viewport, [185, 100]);
        let position = next.scrolls[0].position();
        assert_eq!(position.visible(), [0, 420, 185, 101]);
        let mut next = list(8);
        next.keep_scroll(&old);
        assert_eq!(next.scrolls[0].offset, [0., 140.]);
        next.scrolls[0].key = "other".into();
        let mut fresh = list(8);
        fresh.keep_scroll(&next);
        assert_eq!(fresh.scrolls[0].offset, [0., 0.]);
    }

    #[test]
    fn controls_are_reused_inside_their_area_when_it_moves() {
        let old = list(4);
        let mut next = Ui::default();
        next.scroll_area(
            [60, 0, 200, 80],
            "list",
            ScrollAxes::Vertical,
            [0, 120],
            |ui, [x, y, w, _]| {
                let id = Action::none().id("row-2");
                ui.button([x, y + 60, w, 30], "Row 2", id, Button::Row);
            },
        );
        // The same control outside an area lives in another native parent.
        let id = Action::none().id("row-1");
        ui_button(&mut next, [20, 70, 200, 30], "Row 1", id);
        assert_eq!(next.reuse_from(&old), [Some(3), None]);
    }

    fn ui_button(ui: &mut Ui, rect: [i32; 4], text: &str, action: Action) {
        ui.button(rect, text, action, Button::Row);
    }

    #[test]
    fn names_come_from_the_same_area() {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 100, 50],
            "a",
            ScrollAxes::Vertical,
            [0, 400],
            |ui, _| {
                let id = Action::none().id("open");
                ui.button([0, 200, 100, 30], "", id, Button::Row);
            },
        );
        ui.text([0, 200, 100, 30], "Footer", Style::Body);
        assert_eq!(ui.accessible_name(0), "open");
    }

    #[test]
    fn later_panels_cover_an_area() {
        let mut ui = list(20);
        assert_eq!(ui.scroll_at(30, 45), Some(0));
        assert_eq!(ui.scroll_at(30, 20), None);
        ui.panel([20, 40, 50, 50], Fill::Card, 0);
        assert_eq!(ui.scroll_at(30, 45), None);
        assert_eq!(ui.scroll_at(100, 45), Some(0));
    }

    #[test]
    #[should_panic(expected = "inside another scroll area")]
    fn nesting_is_refused() {
        let vertical = ScrollAxes::Vertical;
        Ui::default().scroll_area([0; 4], "a", vertical, [0; 2], |ui, r| {
            ui.scroll_area(r, "b", vertical, [0; 2], |_, _| {});
        });
    }
}
