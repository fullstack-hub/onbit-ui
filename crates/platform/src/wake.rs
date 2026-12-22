use onbit_core::{Application, RedrawHandle, WindowEvent};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const IDLE: u8 = 0;
const QUEUED: u8 = 1;
const CLOSED: u8 = 2;

pub fn deliver_redraw(model: &mut dyn Application) -> bool {
    if model.observes_window_events() {
        model.window_event(WindowEvent::Redraw);
    }
    model.take_activation_request()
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
fn redraw_consumes_activation_after_delivering_the_event() {
    use onbit_core::{Action, Ui};

    #[derive(Default)]
    struct Model {
        pending: bool,
        request_on_next_event: bool,
    }

    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }

        fn window_event(&mut self, event: WindowEvent) -> bool {
            assert_eq!(event, WindowEvent::Redraw);
            self.pending |= std::mem::take(&mut self.request_on_next_event);
            false
        }

        fn take_activation_request(&mut self) -> bool {
            std::mem::take(&mut self.pending)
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
    assert!(!deliver_redraw(&mut model));
    model.request_on_next_event = true;
    assert!(deliver_redraw(&mut model));
    assert!(!deliver_redraw(&mut model));
}
