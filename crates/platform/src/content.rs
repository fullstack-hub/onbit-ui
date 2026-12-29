//! Coordinates for matching external tablet samples to the window's content.
//! Visibility is independent from focus and from knowledge of global position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Area {
    bounds: Option<[i32; 4]>,
    visible: bool,
}

impl Area {
    pub(crate) fn new(visible: bool, bounds: Option<[i32; 4]>) -> Self {
        Self {
            visible,
            bounds: bounds.filter(|[_, _, w, h]| visible && *w > 0 && *h > 0),
        }
    }

    /// Suppress repeated notifications, including hidden moves and GTK allocations.
    pub(crate) fn change(self, last: &mut Option<Self>) -> Option<(Option<[i32; 4]>, bool)> {
        (last.replace(self) != Some(self)).then_some((self.bounds, self.visible))
    }

    #[cfg(any(test, target_os = "macos"))]
    pub(crate) fn appkit(primary_top: f64, frame: [f64; 4]) -> [i32; 4] {
        let [x, bottom, width, height] = frame;
        [x, primary_top - (bottom + height), width, height].map(|p| p.round() as i32)
    }

    #[cfg(any(test, target_os = "linux"))]
    pub(crate) fn x11(logical: [i32; 4], scale: i32) -> [i32; 4] {
        logical.map(|v| v.saturating_mul(scale.max(1)))
    }
}

use onbit_core::{Application, Monitor, RedrawHandle};
use std::cell::RefCell;

// Native move/map callbacks may run synchronously while the host is rendering.
// Queue the final layout on its existing wake channel, before processing input
// samples. Preserve an intervening hide even when a restore arrives immediately.
pub(crate) struct Observer {
    wake: RedrawHandle,
    last: Option<Area>,
    pending: Option<Area>,
    hidden: bool,
    close: Close,
    closed: bool,
    monitors: Option<Vec<Monitor>>,
    maximized: Option<bool>,
    last_maximized: Option<bool>,
}

const OBSERVER: crate::windows_state::Field<RefCell<Option<Observer>>> =
    crate::windows_state::Field::new(|state| &state.observer);

pub(crate) fn start(model: &mut dyn Application, wake: RedrawHandle) {
    OBSERVER.with(|o| {
        *o.borrow_mut() = Some(Observer {
            wake: wake.clone(),
            last: None,
            pending: None,
            hidden: false,
            close: Close::for_window(model, crate::frame::popup().is_some()),
            closed: false,
            monitors: None,
            maximized: None,
            last_maximized: None,
        })
    });
    model.window_ready(wake);
}

pub(crate) fn stop() {
    OBSERVER.with(|o| o.borrow_mut().take());
}

pub(crate) fn valid_bounds([x, y, w, h]: [i32; 4]) -> bool {
    (1..=65535).contains(&w)
        && (1..=65535).contains(&h)
        && x.checked_add(w).is_some()
        && y.checked_add(h).is_some()
        && x != i32::MIN
        && y != i32::MIN
}
fn queue(update: impl FnOnce(&mut Observer) -> bool) -> bool {
    let wake = OBSERVER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let observer = slot.as_mut()?;
        update(observer).then(|| observer.wake.clone())
    });
    if let Some(wake) = wake {
        wake.request();
        true
    } else {
        false
    }
}
pub(crate) fn request_redraw() {
    queue(|_| true);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Close {
    Default,
    Hide,
    Defer,
}

impl Close {
    fn for_window(model: &dyn Application, popup: bool) -> Self {
        if !model.observes_window_events() {
            Self::Default
        } else if !popup && model.defer_window_close() {
            Self::Defer
        } else if model.hide_on_close() {
            Self::Hide
        } else {
            Self::Default
        }
    }
}

pub(crate) fn close_requested() -> Close {
    let mut action = Close::Default;
    queue(|o| {
        action = o.close;
        action != Close::Default && !std::mem::replace(&mut o.closed, true)
    });
    action
}
pub(crate) fn maximized(value: bool) {
    queue(|o| {
        if o.last_maximized.replace(value) == Some(value) {
            return false;
        }
        o.maximized = Some(value);
        true
    });
}
pub(crate) fn monitors(monitors: Vec<Monitor>) {
    queue(|o| {
        o.monitors = Some(monitors);
        true
    });
}

pub(crate) fn report_area(area: Area) {
    let wake = OBSERVER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let observer = slot.as_mut()?;
        area.change(&mut observer.last)?;
        observer.hidden |= !area.visible;
        observer.pending = Some(area);
        Some(observer.wake.clone())
    });
    if let Some(wake) = wake {
        wake.request()
    }
}

pub(crate) fn deliver(model: &mut dyn Application) {
    if let Some((close, monitors, maximized)) = OBSERVER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let o = slot.as_mut()?;
        Some((
            std::mem::take(&mut o.closed),
            o.monitors.take(),
            o.maximized.take(),
        ))
    }) {
        if close {
            model.window_close_requested();
        }
        if let Some(list) = monitors {
            model.monitors_changed(&list);
        }
        if let Some(maximized) = maximized {
            model.window_maximized_changed(maximized);
        }
    }
    let pending = OBSERVER.with(|slot| {
        let mut slot = slot.borrow_mut();
        let observer = slot.as_mut()?;
        Some((
            observer.pending.take()?,
            std::mem::take(&mut observer.hidden),
        ))
    });
    if let Some((area, hidden)) = pending {
        if hidden && area.visible {
            model.window_content_bounds_changed(None, false);
        }
        model.window_content_bounds_changed(area.bounds, area.visible);
    }
}

#[cfg(test)]
mod tests {
    use super::Area;
    #[test]
    fn visible_with_unknown_origin_is_distinct_from_hidden() {
        let mut last = None;
        let bounds = Some([-1250, 30, 1200, 900]);
        assert_eq!(
            Area::new(false, bounds).change(&mut last),
            Some((None, false))
        );
        assert_eq!(Area::new(false, None).change(&mut last), None);
        assert_eq!(Area::new(true, None).change(&mut last), Some((None, true)));
        assert_eq!(Area::new(true, Some([0; 4])).change(&mut last), None);
        assert_eq!(
            Area::new(true, bounds).change(&mut last),
            Some((bounds, true))
        );
        assert_eq!(Area::new(true, bounds).change(&mut last), None);
        assert!(
            Area::new(true, Some([-1260, 30, 1200, 900]))
                .change(&mut last)
                .is_some()
        );
        assert_eq!(
            Area::new(false, bounds).change(&mut last),
            Some((None, false))
        );
        assert_eq!(
            Area::new(true, bounds).change(&mut last),
            Some((bounds, true))
        );
    }

    #[test]
    fn redraw_sees_latest_position_and_hidden_boundary_before_samples() {
        let window = crate::backend::WINDOWS.with(|windows| windows.insert());
        use super::*;
        use onbit_core::{Action, Ui, WindowEvent};
        #[derive(Default)]
        struct Client {
            events: Vec<(Option<[i32; 4]>, bool)>,
            redraw: Vec<usize>,
        }
        impl Application for Client {
            fn observes_window_events(&self) -> bool {
                true
            }
            fn window_content_bounds_changed(&mut self, bounds: Option<[i32; 4]>, visible: bool) {
                self.events.push((bounds, visible));
            }
            fn window_event(&mut self, event: WindowEvent) -> bool {
                assert_eq!(event, WindowEvent::Redraw);
                self.redraw.push(self.events.len());
                false
            }
            fn title(&self) -> &str {
                ""
            }
            fn size(&self) -> (i32, i32) {
                (80, 60)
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
        let mut client = Client::default();
        let (tx, rx) = std::sync::mpsc::channel();
        let queue = crate::wake::WakeQueue::default();
        start(&mut client, queue.handle(move |wake| tx.send(wake).is_ok()));
        let rect = Some([80, 120, 640, 360]);
        report_area(Area::new(true, Some([10, 20, 640, 360])));
        report_area(Area::new(true, rect));
        assert!(rx.try_recv().unwrap().take() != 0);
        crate::wake::deliver_redraw(&mut client);
        report_area(Area::new(true, rect));
        assert!(rx.try_recv().is_err());
        report_area(Area::new(false, rect));
        report_area(Area::new(true, None));
        assert!(rx.try_recv().unwrap().take() != 0);
        crate::wake::deliver_redraw(&mut client);
        assert_eq!(client.events, [(rect, true), (None, false), (None, true)]);
        assert_eq!(client.redraw, [1, 3]);
        stop();
        report_area(Area::new(false, None));
        assert!(rx.try_recv().is_err());
        crate::backend::WINDOWS.with(|windows| windows.remove(window));
    }

    #[test]
    fn preserve_negative_displays_and_convert_only_once() {
        assert_eq!(
            Area::appkit(1080., [-750., 1080., 720., 450.]),
            [-750, -450, 720, 450]
        );
        assert_eq!(
            Area::appkit(1080., [125., -100., 400., 650.]),
            [125, 530, 400, 650]
        );
        assert_eq!(Area::x11([-800, 32, 760, 500], 2), [-1600, 64, 1520, 1000]);
    }
}

#[cfg(test)]
mod lifecycle {
    use super::*;
    use onbit_core::{Action, Ui};
    #[derive(Default)]
    struct Viewer {
        close: bool,
        defer: bool,
        finish: bool,
        log: Vec<&'static str>,
        bounds: Option<[i32; 4]>,
        visible: Option<bool>,
    }
    impl Application for Viewer {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn hide_on_close(&self) -> bool {
            self.close
        }
        fn defer_window_close(&self) -> bool {
            self.defer
        }
        fn take_window_close_request(&mut self) -> bool {
            std::mem::take(&mut self.finish)
        }
        fn window_close_requested(&mut self) {
            self.log.push("close")
        }
        fn monitors_changed(&mut self, list: &[Monitor]) {
            assert_eq!(list[0].work_area, [-1200, 24, 1200, 876]);
            self.log.push("screens")
        }
        fn window_maximized_changed(&mut self, maximized: bool) {
            assert!(maximized);
            self.log.push("maximized")
        }
        fn window_content_bounds_changed(&mut self, _: Option<[i32; 4]>, visible: bool) {
            self.log.push(if visible { "visible" } else { "hidden" })
        }
        fn take_activation_request(&mut self) -> bool {
            true
        }
        fn take_window_bounds_request(&mut self) -> Option<[i32; 4]> {
            self.bounds.take()
        }
        fn take_window_visibility_request(&mut self) -> Option<bool> {
            self.visible.take()
        }
        fn title(&self) -> &str {
            "Window"
        }
        fn size(&self) -> (i32, i32) {
            (800, 600)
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
    #[test]
    fn deferred_close_stays_visible_and_allows_explicit_hide_or_finish() {
        let window = crate::backend::WINDOWS.with(|windows| windows.insert());
        let mut viewer = Viewer {
            defer: true,
            close: true,
            ..Viewer::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        assert_eq!(Close::for_window(&viewer, true), Close::Hide);
        viewer.close = false;
        assert_eq!(Close::for_window(&viewer, true), Close::Default);
        assert_eq!(Close::for_window(&viewer, false), Close::Defer);
        viewer.close = true;
        start(
            &mut viewer,
            RedrawHandle::from_scheduler(move || tx.send(()).unwrap()),
        );
        assert_eq!(close_requested(), Close::Defer);
        assert_eq!(close_requested(), Close::Defer);
        assert!(rx.try_recv().is_ok());
        assert!(rx.try_recv().is_err());
        assert!(viewer.log.is_empty());
        let first = crate::wake::deliver_redraw(&mut viewer);
        assert!(!first.close);
        assert_eq!(first.visible, None);
        assert_eq!(viewer.log, ["close"]);
        viewer.visible = Some(false);
        assert_eq!(
            crate::wake::deliver_redraw(&mut viewer).visible,
            Some(false)
        );
        viewer.visible = Some(true);
        assert_eq!(crate::wake::deliver_redraw(&mut viewer).visible, Some(true));
        assert_eq!(close_requested(), Close::Defer);
        viewer.finish = true;
        assert!(crate::wake::deliver_redraw(&mut viewer).close);
        assert_eq!(viewer.log, ["close", "close"]);
        stop();
        assert_eq!(close_requested(), Close::Default);
        crate::backend::WINDOWS.with(|windows| windows.remove(window));
    }
    #[test]
    fn explicit_hide_on_close_delivers_the_close_before_hiding_and_preserves_restore() {
        let window = crate::backend::WINDOWS.with(|windows| windows.insert());
        let mut viewer = Viewer::default();
        start(&mut viewer, RedrawHandle::from_scheduler(|| {}));
        assert_eq!(close_requested(), Close::Default);
        stop();
        viewer.close = true;
        start(&mut viewer, RedrawHandle::from_scheduler(|| {}));
        assert_eq!(close_requested(), Close::Hide);
        let display = Monitor {
            id: 7,
            scale: 1.5,
            primary: false,
            bounds: [-1200, 0, 1200, 900],
            work_area: [-1200, 24, 1200, 876],
        };
        monitors(vec![display]);
        maximized(true);
        report_area(Area::new(false, None));
        report_area(Area::new(true, Some(display.work_area)));
        deliver(&mut viewer);
        maximized(true);
        deliver(&mut viewer);
        assert_eq!(
            viewer.log,
            ["close", "screens", "maximized", "hidden", "visible"]
        );
        stop();
        assert_eq!(close_requested(), Close::Default);
        crate::backend::WINDOWS.with(|windows| windows.remove(window));
    }
    #[test]
    fn content_and_close_notifications_stay_with_their_window() {
        use crate::backend::WINDOWS;
        use std::sync::mpsc;

        WINDOWS.with(|windows| {
            let root = windows.insert();
            let first = windows.insert();
            let second = windows.insert();
            let mut recorder = Viewer {
                close: true,
                ..Viewer::default()
            };
            let mut other = Viewer::default();
            let (first_tx, first_rx) = mpsc::channel();
            let (second_tx, second_rx) = mpsc::channel();
            windows.scope(first, || {
                start(
                    &mut recorder,
                    RedrawHandle::from_scheduler(move || {
                        first_tx.send(()).unwrap();
                    }),
                );
                assert_eq!(close_requested(), Close::Hide);
            });
            windows.scope(second, || {
                start(
                    &mut other,
                    RedrawHandle::from_scheduler(move || {
                        second_tx.send(()).unwrap();
                    }),
                );
                assert_eq!(close_requested(), Close::Default);
                report_area(Area::new(true, Some([1, 2, 800, 600])));
                deliver(&mut other);
            });
            assert_eq!(other.log, ["visible"]);
            assert!(recorder.log.is_empty());
            assert!(first_rx.try_recv().is_ok());
            assert!(second_rx.try_recv().is_ok());
            windows.scope(first, || {
                deliver(&mut recorder);
                stop();
            });
            windows.remove(first);
            assert_eq!(recorder.log, ["close"]);
            windows.scope(second, || {
                report_area(Area::new(false, None));
                deliver(&mut other);
                stop();
            });
            assert_eq!(other.log, ["visible", "hidden"]);
            windows.remove(second);
            windows.remove(root);
        });
    }

    #[test]
    fn hide_beats_activation_and_content_placement_preserves_negative_coordinates() {
        let window = crate::backend::WINDOWS.with(|windows| windows.insert());
        let mut viewer = Viewer {
            bounds: Some([-980, -360, 840, 580]),
            visible: Some(false),
            ..Viewer::default()
        };
        let r = crate::wake::deliver_redraw(&mut viewer);
        assert!(!r.activate);
        assert_eq!(r.visible, Some(false));
        assert_eq!(r.bounds, Some([-980, -360, 840, 580]));
        assert!(crate::wake::deliver_redraw(&mut viewer).activate);
        for invalid in [
            [0, 0, -1, 1],
            [0, 0, 1, 0],
            [i32::MAX, 1, 2, 2],
            [0, i32::MIN, 32, 32],
        ] {
            viewer.bounds = Some(invalid);
            assert!(crate::wake::deliver_redraw(&mut viewer).bounds.is_none());
        }
        crate::backend::WINDOWS.with(|windows| windows.remove(window));
    }
}

#[cfg(any(feature = "svg", feature = "png"))]
pub(crate) fn resolve_images(ui: &mut onbit_core::Ui, scale: impl FnOnce() -> f64) {
    if ui
        .items
        .iter()
        .any(|i| matches!(i.kind, onbit_core::Kind::Image(_)))
    {
        OBSERVER.with(|o| {
            if let Some(observer) = o.borrow().as_ref() {
                ui.resolve_images(scale(), &observer.wake);
            }
        });
    }
}
