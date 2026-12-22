use onbit_core::{Application, RedrawHandle, WindowEvent, WindowMode};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const IDLE: u8 = 0;
const QUEUED: u8 = 1;
const CLOSED: u8 = 2;

pub struct WindowRequests {
    pub activate: bool,
    pub bounds: Option<[i32; 4]>,
    pub visible: Option<bool>,
    pub maximized: Option<bool>,
    pub mode: Option<WindowMode>,
}

pub fn deliver_redraw(model: &mut dyn Application) -> WindowRequests {
    if model.observes_window_events() {
        crate::content::deliver(model);
        model.window_event(WindowEvent::Redraw);
    }
    let visible = model.take_window_visibility_request();
    WindowRequests {
        visible,
        bounds: model
            .take_window_bounds_request()
            .filter(|r| crate::content::valid_bounds(*r)),
        maximized: model.take_window_maximized_request(),
        activate: model.take_activation_request() && visible != Some(false),
        mode: model.take_window_mode_request(),
    }
}

#[derive(Clone, Default)]
pub struct WakeQueue(Arc<AtomicU8>);

impl WakeQueue {
    pub fn handle(&self, schedule: impl Fn(Self) -> bool + Send + Sync + 'static) -> RedrawHandle {
        let queue = self.clone();
        RedrawHandle::from_scheduler(move || {
            if queue
                .0
                .compare_exchange(IDLE, QUEUED, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
                && !schedule(queue.clone())
            {
                queue.consume();
            }
        })
    }

    pub fn consume(&self) -> bool {
        self.0
            .compare_exchange(QUEUED, IDLE, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub fn close(&self) {
        self.0.store(CLOSED, Ordering::Release);
    }
}

#[cfg(test)]
#[test]
fn combines_requests_until_delivery_and_ignores_late_work() {
    let queue = WakeQueue::default();
    let (send, recv) = std::sync::mpsc::channel();
    let handle = queue.handle(move |wake| send.send(wake).is_ok());
    for _ in 0..100 {
        handle.request();
    }
    assert!(recv.try_recv().unwrap().consume());
    assert!(recv.try_recv().is_err());

    handle.request();
    queue.close();
    assert!(!recv.try_recv().unwrap().consume());
    handle.request();
    assert!(recv.try_recv().is_err());
}

#[cfg(test)]
#[test]
fn redraw_consumes_window_requests_after_delivering_the_event() {
    use onbit_core::{Action, Ui};

    #[derive(Default)]
    struct Model {
        pending: bool,
        mode: Option<WindowMode>,
        request_on_next_event: bool,
    }

    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }

        fn window_event(&mut self, event: WindowEvent) -> bool {
            assert_eq!(event, WindowEvent::Redraw);
            if std::mem::take(&mut self.request_on_next_event) {
                self.pending = true;
                self.mode = Some(WindowMode::Fullscreen);
            }
            false
        }

        fn take_activation_request(&mut self) -> bool {
            std::mem::take(&mut self.pending)
        }

        fn take_window_mode_request(&mut self) -> Option<WindowMode> {
            self.mode.take()
        }

        fn title(&self) -> &str {
            ""
        }

        fn size(&self) -> (i32, i32) {
            (0, 0)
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

    let mut model = Model::default();
    let requests = deliver_redraw(&mut model);
    assert!(!requests.activate);
    assert_eq!(requests.mode, None);
    model.request_on_next_event = true;
    let requests = deliver_redraw(&mut model);
    assert!(requests.activate);
    assert_eq!(requests.mode, Some(WindowMode::Fullscreen));
    let requests = deliver_redraw(&mut model);
    assert!(!requests.activate);
    assert_eq!(requests.mode, None);
}
