use onbit_core::RedrawHandle;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const IDLE: u8 = 0;
const QUEUED: u8 = 1;
const CLOSED: u8 = 2;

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
