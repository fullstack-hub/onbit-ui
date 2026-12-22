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

use onbit_core::{Application, RedrawHandle};
use std::cell::RefCell;

// Native move/map callbacks may run synchronously while the host is rendering.
// Queue the final layout on its existing wake channel, before processing input
// samples. Preserve an intervening hide even when a restore arrives immediately.
struct Observer {
    wake: RedrawHandle,
    last: Option<Area>,
    pending: Option<Area>,
    hidden: bool,
}

thread_local! {
    static OBSERVER: RefCell<Option<Observer>> = const { RefCell::new(None) };
}

pub(crate) fn start(model: &mut dyn Application, wake: RedrawHandle) {
    OBSERVER.with(|o| {
        *o.borrow_mut() = Some(Observer {
            wake: wake.clone(),
            last: None,
            pending: None,
            hidden: false,
        })
    });
    model.window_ready(wake);
}

pub(crate) fn stop() {
    OBSERVER.with(|o| o.borrow_mut().take());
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
        assert!(rx.try_recv().unwrap().consume());
        crate::wake::deliver_redraw(&mut client);
        report_area(Area::new(true, rect));
        assert!(rx.try_recv().is_err());
        report_area(Area::new(false, rect));
        report_area(Area::new(true, None));
        assert!(rx.try_recv().unwrap().consume());
        crate::wake::deliver_redraw(&mut client);
        assert_eq!(client.events, [(rect, true), (None, false), (None, true)]);
        assert_eq!(client.redraw, [1, 3]);
        stop();
        report_area(Area::new(false, None));
        assert!(rx.try_recv().is_err());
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
