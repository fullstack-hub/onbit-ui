use onbit_core::{Application, RedrawHandle, WindowEvent, WindowMode};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const REDRAW: u8 = 1;
const WAKE: u8 = 2;
const CLOSED: u8 = 4;

#[derive(Default)]
pub struct WindowRequests {
    pub activate: bool,
    #[cfg(any(target_os = "linux", test))]
    pub activation_token: Option<String>,
    pub minimize: bool,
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
    let activate = model.take_activation_request() && visible != Some(false);
    WindowRequests {
        close: false,
        new_windows,
        visible,
        bounds: model
            .take_window_bounds_request()
            .filter(|r| crate::content::valid_bounds(*r)),
        maximized: model.take_window_maximized_request(),
        activate,
        #[cfg(any(target_os = "linux", test))]
        activation_token: activate.then(|| model.take_activation_token()).flatten(),
        mode: model.take_window_mode_request(),
        minimize: model.take_window_minimize_request(),
    }
}

/// Redraw and wake requests of one window, combined into one native message.
#[derive(Clone, Default)]
pub struct WakeQueue(Arc<AtomicU8>);

impl WakeQueue {
    pub fn handle(&self, schedule: impl Fn(Self) -> bool + Send + Sync + 'static) -> RedrawHandle {
        let schedule = Arc::new(schedule);
        let (queue, other, wake) = (self.clone(), self.clone(), schedule.clone());
        RedrawHandle::from_schedulers(
            move || queue.push(REDRAW, &*schedule),
            move || other.push(WAKE, &*wake),
        )
    }

    fn push(&self, request: u8, schedule: &impl Fn(Self) -> bool) {
        let before = self
            .0
            .try_update(Ordering::AcqRel, Ordering::Acquire, |state| {
                (state & CLOSED == 0).then_some(state | request)
            });
        if before == Ok(0) && !schedule(self.clone()) {
            self.take();
        }
    }

    /// Remove the pending requests. Requests made from here on schedule again.
    pub fn take(&self) -> u8 {
        self.0.fetch_and(CLOSED, Ordering::AcqRel) & !CLOSED
    }

    /// True when only a wake is pending. GTK queues it below painting.
    #[cfg(any(target_os = "linux", test))]
    pub fn wake_only(&self) -> bool {
        self.0.load(Ordering::Acquire) == WAKE
    }

    /// Run the woken callback if asked. True when the window should redraw.
    pub fn deliver(&self, model: &mut dyn Application) -> bool {
        let pending = self.take();
        let woke = pending & WAKE != 0 && model.woken();
        woke || pending & REDRAW != 0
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
    assert_eq!(recv.try_recv().unwrap().take(), REDRAW);
    assert!(recv.try_recv().is_err());

    handle.request();
    queue.close();
    assert_eq!(recv.try_recv().unwrap().take(), 0);
    handle.request();
    handle.wake();
    assert!(recv.try_recv().is_err());
}

#[cfg(test)]
#[derive(Default)]
struct Woken {
    calls: usize,
    render: bool,
    again: Option<RedrawHandle>,
}

#[cfg(test)]
impl Application for Woken {
    fn woken(&mut self) -> bool {
        self.calls += 1;
        if let Some(handle) = self.again.take() {
            handle.wake();
        }
        self.render
    }

    fn title(&self) -> &str {
        ""
    }

    fn size(&self) -> (i32, i32) {
        (0, 0)
    }

    fn render(&self) -> onbit_core::Ui {
        unreachable!("a wake does not render")
    }

    fn value(&self, _: &str) -> &str {
        ""
    }

    fn edit(&mut self, _: &str, _: String) {}

    fn dispatch(&mut self, _: &onbit_core::Action) {}
}

#[cfg(test)]
#[test]
fn a_wake_runs_work_and_renders_only_when_asked() {
    let queue = WakeQueue::default();
    let (send, recv) = std::sync::mpsc::channel();
    let handle = queue.handle(move |wake| send.send(wake).is_ok());
    let mut model = Woken::default();

    std::thread::scope(|scope| {
        scope.spawn(|| (0..100).for_each(|_| handle.wake()));
    });
    let queued = recv.try_recv().unwrap();
    assert!(recv.try_recv().is_err());
    assert!(queued.wake_only());
    assert!(!queued.deliver(&mut model));
    assert_eq!(model.calls, 1);

    // A wake from inside the callback is delivered by another message.
    model.again = Some(handle.clone());
    handle.wake();
    assert!(!recv.try_recv().unwrap().deliver(&mut model));
    assert!(!recv.try_recv().unwrap().deliver(&mut model));
    assert_eq!(model.calls, 3);

    // A redraw joins a queued wake, and the work still runs first.
    handle.wake();
    handle.request();
    let queued = recv.try_recv().unwrap();
    assert!(recv.try_recv().is_err());
    assert!(!queued.wake_only());
    assert!(queued.deliver(&mut model));
    assert_eq!(model.calls, 4);
    handle.request();
    assert!(recv.try_recv().unwrap().deliver(&mut model));
    assert_eq!(model.calls, 4);

    model.render = true;
    handle.wake();
    assert!(recv.try_recv().unwrap().deliver(&mut model));
}

#[cfg(test)]
#[test]
fn a_failed_schedule_does_not_block_later_requests() {
    let queue = WakeQueue::default();
    let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = tries.clone();
    let handle = queue.handle(move |_| {
        count.fetch_add(1, Ordering::Relaxed);
        false
    });
    handle.wake();
    handle.request();
    assert_eq!(tries.load(Ordering::Relaxed), 2);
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
        token: Option<String>,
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

        fn take_activation_token(&mut self) -> Option<String> {
            self.token.take()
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
    model.token = Some("token".into());
    assert_eq!(deliver_redraw(&mut model).activation_token, None);
    model.request_on_next_event = true;
    let requests = deliver_redraw(&mut model);
    assert!(requests.activate);
    assert_eq!(requests.activation_token.as_deref(), Some("token"));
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
