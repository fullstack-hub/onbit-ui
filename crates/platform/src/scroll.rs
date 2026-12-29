//! Scroll positions, requests and keys. Backends own the native containers.
//!
//! While mounted, `Ui::scrolls` holds the current offsets, so hit testing and
//! clipping need nothing but the view.
use onbit_core::{Application, Kind, PlacedList, ScrollArea, ScrollPosition, Ui};

/// Distance of an arrow key, and what stays visible on a page key.
pub(crate) const LINE: f64 = 40.;
/// Distance of one line of the wheel setting. Windows turns three lines per
/// notch by default.
#[cfg(any(windows, test))]
const WHEEL_LINE: f64 = 100. / 3.;
/// Renders that may follow a render, while the application answers a position
/// with content that changes the position again.
pub(crate) const SETTLE: usize = 4;
/// Room around a control that receives the focus, for its focus ring.
#[cfg(any(target_os = "macos", windows, test))]
const MARGIN: i32 = 8;

/// Scroll feedback can arrive between renders. Only the AppKit verifier
/// records the order so its independent model sees the same inputs.
#[cfg(all(target_os = "macos", feature = "diagnostics"))]
#[derive(Debug)]
pub(crate) enum VerificationStep {
    Render,
    Scrolled(String, ScrollPosition, bool),
}

/// The positions that the application knows, and the open lists.
#[derive(Default)]
pub(crate) struct Tracker {
    known: Vec<(String, ScrollPosition)>,
    lists: Vec<PlacedList>,
    closed: Option<String>,
    #[cfg(all(target_os = "macos", feature = "diagnostics"))]
    pub(crate) verification: Option<Vec<VerificationStep>>,
}

impl Tracker {
    /// Report new areas and changed positions. Returns whether to render.
    pub(crate) fn report(&mut self, model: &mut dyn Application, ui: &Ui) -> bool {
        self.known
            .retain(|(key, _)| ui.scrolls.iter().any(|area| area.key == *key));
        let mut render = false;
        let mut stale = ui.stale_list(&self.lists, None);
        for area in &ui.scrolls {
            let position = area.position();
            match self.known.iter_mut().find(|(key, _)| *key == area.key) {
                Some((_, known)) if *known == position => continue,
                Some((_, known)) => {
                    if known.offset != position.offset {
                        stale = stale.or(ui.stale_list(&[], Some(&area.key)));
                    }
                    *known = position;
                }
                None => self.known.push((area.key.clone(), position)),
            }
            let redraw = model.scrolled(&area.key, position);
            #[cfg(all(target_os = "macos", feature = "diagnostics"))]
            if let Some(steps) = &mut self.verification {
                steps.push(VerificationStep::Scrolled(
                    area.key.clone(),
                    position,
                    redraw,
                ));
            }
            render |= redraw;
        }
        self.lists.clone_from(&ui.placed);
        // The list would no longer be beside its trigger. Close it.
        if let Some(trigger) = stale
            && let Some(item) = ui.items.iter().find(|item| item.action == trigger)
        {
            self.lists.clear();
            self.closed = Some(trigger.to_owned());
            model.dispatch(&item.event());
            render = true;
        }
        render
    }

    /// The trigger of a list that was closed, once. The keyboard returns to it
    /// when it was in the list, that is, when no control has it now.
    pub(crate) fn take_closed(&mut self, ui: &Ui) -> Option<usize> {
        let trigger = self.closed.take()?;
        ui.items.iter().position(|item| item.action == trigger)
    }
}

/// Apply the application's requests to `ui`. Returns the areas to move.
pub(crate) fn take_requests(model: &mut dyn Application, ui: &mut Ui) -> Vec<usize> {
    let mut moved = Vec::new();
    while let Some(request) = model.take_scroll_request() {
        if let Some((area, offset)) = ui.resolve_scroll(&request) {
            ui.scrolls[area].offset = offset;
            moved.push(area);
        }
    }
    moved
}

/// The offset that shows a control with its focus ring.
#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn reveal(area: &ScrollArea, [x, y, w, h]: [i32; 4]) -> [f64; 2] {
    area.reveal([x - MARGIN, y - MARGIN, w + 2 * MARGIN, h + 2 * MARGIN])
}

/// Distance of a page key or a click beside the thumb.
pub(crate) fn page(area: &ScrollArea, axis: usize) -> f64 {
    (f64::from(area.viewport[axis]) - LINE).max(LINE)
}

/// Distance for `turned` notches of the wheel. Precise devices send fractions
/// of a notch. `lines` is the system setting, `u32::MAX` for whole pages.
#[cfg(any(windows, test))]
pub(crate) fn wheel(area: &ScrollArea, axis: usize, turned: f64, lines: u32) -> f64 {
    turned
        * if lines == u32::MAX {
            page(area, axis)
        } else {
            (f64::from(lines) * WHEEL_LINE).min(page(area, axis))
        }
}

/// Whether the area shows one color behind its items, so that moving pixels
/// moves only the content.
#[cfg(any(windows, test))]
pub(crate) fn flat_backdrop(ui: &Ui, area: usize) -> bool {
    use onbit_core::{Fill, Item};
    let ScrollArea { rect, items, .. } = &ui.scrolls[area];
    let [x, y, w, h] = *rect;
    let behind = (0..items.start)
        .rev()
        .filter(|&i| ui.scroll_of(i).is_none());
    let touches = |item: &&Item| {
        let [a, b, c, d] = item.rect;
        a < x + w && b < y + h && a + c > x && b + d > y
    };
    let drawn = |item: &&Item| {
        matches!(
            item.kind,
            Kind::Box(..) | Kind::Text(_) | Kind::Icon(..) | Kind::Image(_)
        )
    };
    let top = behind.map(|i| &ui.items[i]).filter(touches).find(drawn);
    top.is_none_or(|item| {
        let [a, b, c, d] = item.rect;
        matches!(item.kind, Kind::Box(fill, radius)
            if !matches!(fill, Fill::Gradient(_))
                && a + radius <= x
                && b + radius <= y
                && a + c - radius >= x + w
                && b + d - radius >= y + h)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
}

/// The area and offset for a key that the focused control does not use.
/// `focus` is `None` while no control has the focus. Then the key scrolls the
/// only area of the window.
pub(crate) fn key(ui: &Ui, focus: Option<usize>, key: Key) -> Option<(usize, [f64; 2])> {
    let index = match focus {
        Some(item) => {
            let page = matches!(key, Key::PageUp | Key::PageDown);
            let free = match ui.items[item].kind {
                Kind::Btn(_) | Kind::Check(_) | Kind::Switch(_) => true,
                Kind::Radio { .. } => page || matches!(key, Key::Home | Key::End),
                Kind::Field(_) => page,
                _ => false,
            };
            ui.scroll_of(item).filter(|_| free)?
        }
        None if ui.scrolls.len() == 1 => 0,
        None => return None,
    };
    let area = &ui.scrolls[index];
    let [mut x, mut y] = area.offset;
    // Page keys move sideways in an area that only scrolls sideways.
    let (along, size) = if area.axes.vertical() {
        (&mut y, page(area, 1))
    } else {
        (&mut x, page(area, 0))
    };
    match key {
        Key::PageUp => *along -= size,
        Key::PageDown => *along += size,
        Key::Home => *along = 0.,
        Key::End => *along = f64::from(i32::MAX),
        Key::Up => y -= LINE,
        Key::Down => y += LINE,
        Key::Left => x -= LINE,
        Key::Right => x += LINE,
    }
    let offset = area.clamp([x, y]);
    (offset != area.offset).then_some((index, offset))
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, Button, ScrollAxes, ScrollRequest};

    #[derive(Default)]
    struct Model {
        requests: Vec<ScrollRequest>,
        log: Vec<(String, ScrollPosition)>,
        rows: Option<i32>,
    }
    impl Application for Model {
        fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
            self.log.push((area.to_owned(), position));
            // As a list that creates only visible rows.
            let first = position.visible()[1] / 30;
            self.rows.replace(first) != Some(first)
        }
        fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
            self.requests.pop()
        }
        fn title(&self) -> &str {
            ""
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn render(&self) -> Ui {
            Ui::default()
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
    }

    fn view(axes: ScrollAxes) -> Ui {
        let mut ui = Ui::default();
        ui.scroll_area([0, 0, 200, 100], "a", axes, [600, 900], |ui, [x, y, ..]| {
            let go = Action::none().id("go");
            ui.button([x, y + 300, 80, 30], "Go", go, Button::Normal);
            ui.field([x, y + 340, 80, 30], "Name", "name", false);
            ui.text_area([x, y + 380, 80, 90], "Notes", "notes");
        });
        ui.button([300, 0, 60, 30], "Add", Action::none(), Button::Normal);
        ui
    }

    #[test]
    fn positions_are_reported_once_and_render_only_on_demand() {
        let mut model = Model::default();
        let mut tracker = Tracker::default();
        let mut ui = view(ScrollAxes::Vertical);
        assert!(tracker.report(&mut model, &ui));
        assert!(!tracker.report(&mut model, &ui));
        assert_eq!(model.log.len(), 1);
        assert_eq!(model.log[0].1.viewport, [200, 100]);
        // Scrolling within a row changes the position but needs no new row.
        ui.scrolls[0].offset[1] = 20.;
        assert!(!tracker.report(&mut model, &ui));
        ui.scrolls[0].offset[1] = 31.;
        assert!(tracker.report(&mut model, &ui));
        assert_eq!(model.log.len(), 3);
        // An area that comes back is new.
        tracker.report(&mut model, &Ui::default());
        assert!(!tracker.report(&mut model, &ui));
        assert_eq!(model.log.len(), 4);
    }

    #[test]
    fn requests_apply_in_order_and_unknown_areas_are_dropped() {
        let mut model = Model::default();
        let mut ui = view(ScrollAxes::Vertical);
        // Taken from the back.
        model.requests = vec![
            ScrollRequest::item("a", "go"),
            ScrollRequest::to("other", 0., 10.),
            ScrollRequest::to("a", 50., 700.),
        ];
        assert_eq!(take_requests(&mut model, &mut ui), [0, 0]);
        assert_eq!(ui.scrolls[0].offset, [0., 300.]);
        assert!(take_requests(&mut model, &mut ui).is_empty());
        assert_eq!(reveal(&ui.scrolls[0], [0, 300, 80, 30]), [0., 292.]);
    }

    #[test]
    fn the_wheel_follows_the_system_setting() {
        let ui = view(ScrollAxes::Vertical);
        let area = &ui.scrolls[0];
        // Three lines are more than a page of this small area.
        assert_eq!(wheel(area, 1, 1., 3), 60.);
        assert_eq!(wheel(area, 1, -0.5, 1), -WHEEL_LINE / 2.);
        assert_eq!(wheel(area, 1, 1., u32::MAX), 60.);
        assert_eq!(wheel(area, 0, 1., 3), 100.);
        assert_eq!(wheel(area, 1, 1., 0), 0.);
    }

    #[test]
    fn only_one_color_behind_an_area_moves_with_it() {
        use onbit_core::{Fill, Gradient, Style};
        let flat = |draw: &dyn Fn(&mut Ui)| {
            let mut ui = Ui::default();
            ui.panel([0, 0, 400, 300], Fill::Canvas, 0);
            draw(&mut ui);
            let vertical = ScrollAxes::Vertical;
            ui.scroll_area([20, 20, 200, 100], "a", vertical, [0, 900], |ui, r| {
                ui.panel(r, Fill::Gradient(Gradient::new(90)), 0);
            });
            flat_backdrop(&ui, 0)
        };
        assert!(flat(&|_| {}));
        assert!(flat(&|ui| ui.panel([300, 0, 50, 50], Fill::Card, 0)));
        assert!(flat(&|ui| ui.panel([12, 12, 216, 116], Fill::Card, 8)));
        // Corners, edges, gradients and labels stay in place.
        assert!(!flat(&|ui| ui.panel([20, 20, 200, 100], Fill::Card, 8)));
        assert!(!flat(&|ui| ui.panel([0, 0, 100, 300], Fill::Card, 0)));
        assert!(!flat(&|ui| ui.text([30, 30, 90, 20], "Empty", Style::Body)));
        let shade = Fill::Gradient(Gradient::new(90));
        assert!(!flat(&|ui| ui.panel([0, 0, 400, 300], shade, 0)));
    }

    #[test]
    fn keys_scroll_unless_the_control_uses_them() {
        let mut ui = view(ScrollAxes::Vertical);
        let go = Some(0);
        assert_eq!(key(&ui, go, Key::Down), Some((0, [0., 40.])));
        assert_eq!(key(&ui, go, Key::PageDown), Some((0, [0., 60.])));
        assert_eq!(key(&ui, go, Key::End), Some((0, [0., 800.])));
        assert_eq!(key(&ui, go, Key::Home), None);
        assert_eq!(key(&ui, go, Key::Right), None);
        // A field keeps its caret keys, a text area scrolls itself.
        assert_eq!(key(&ui, Some(1), Key::End), None);
        assert_eq!(key(&ui, Some(1), Key::PageDown), Some((0, [0., 60.])));
        assert_eq!(key(&ui, Some(2), Key::PageDown), None);
        // The button outside the area, then no focus at all.
        assert_eq!(key(&ui, Some(3), Key::Down), None);
        assert_eq!(key(&ui, None, Key::Down), Some((0, [0., 40.])));
        ui.scrolls[0].offset[1] = 800.;
        assert_eq!(key(&ui, go, Key::PageUp), Some((0, [0., 740.])));
        assert_eq!(key(&ui, go, Key::Down), None);

        let ui = view(ScrollAxes::Horizontal);
        assert_eq!(key(&ui, go, Key::PageDown), Some((0, [160., 0.])));
        assert_eq!(key(&ui, go, Key::Down), None);
        assert_eq!(key(&ui, go, Key::Right), Some((0, [40., 0.])));
    }
}
