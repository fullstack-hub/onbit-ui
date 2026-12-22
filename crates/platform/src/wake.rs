use onbit_core::{Application, RedrawHandle, WindowEvent, WindowMode};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const IDLE: u8 = 0;
const QUEUED: u8 = 1;
const CLOSED: u8 = 2;

#[derive(Default)]
pub struct WindowRequests {
    pub activate: bool,
    pub bounds: Option<[i32; 4]>,
    pub visible: Option<bool>,
    pub maximized: Option<bool>,
    pub mode: Option<WindowMode>,
    pub close: bool,
    pub new_windows: Vec<Box<dyn Application>>,
}

pub fn deliver_redraw(model: &mut dyn Application) -> WindowRequests {
    if model.observes_window_events() {
        crate::content::deliver(model);
        model.window_event(WindowEvent::Redraw);
    }
    if model.take_window_close_request() {
        return WindowRequests {
            close: true,
            ..WindowRequests::default()
        };
    }
    let mut new_windows = Vec::new();
    while let Some(window) = model.take_new_window() {
        new_windows.push(window);
    }
    let visible = model.take_window_visibility_request();
    WindowRequests {
        close: false,
        new_windows,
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
        closing: bool,
        children: std::collections::VecDeque<Box<dyn Application>>,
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

        fn take_new_window(&mut self) -> Option<Box<dyn Application>> {
            self.children.pop_front()
        }

        fn take_window_close_request(&mut self) -> bool {
            std::mem::take(&mut self.closing)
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

    let window = crate::backend::WINDOWS.with(|windows| windows.insert());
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
    model.children.push_back(Box::<Model>::default());
    model.children.push_back(Box::<Model>::default());
    let requests = deliver_redraw(&mut model);
    assert_eq!(requests.new_windows.len(), 2);
    assert!(!requests.close);
    assert!(deliver_redraw(&mut model).new_windows.is_empty());

    model.closing = true;
    model.pending = true;
    model.children.push_back(Box::<Model>::default());
    let requests = deliver_redraw(&mut model);
    assert!(requests.close);
    assert!(!requests.activate);
    assert!(requests.new_windows.is_empty());
    assert_eq!(model.children.len(), 1);

    crate::backend::WINDOWS.with(|windows| windows.remove(window));
}
