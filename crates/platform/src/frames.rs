//! When the display-rate tick of a window runs. Backends own the tick source
//! and the step timer, this module decides when they may exist.
use onbit_core::AnimationFrame;
use std::time::Instant;

/// `S` is the native tick source and `W` a native settings observer. Dropping
/// either one releases it.
pub(crate) struct Slot<S, W = ()> {
    source: Option<S>,
    pub watcher: Option<W>,
    start: Option<Instant>,
    last: Option<Instant>,
    settled: bool,
    in_frame: bool,
    closed: bool,
    shown: Option<bool>,
    reduced: Option<bool>,
}

impl<S, W> Default for Slot<S, W> {
    fn default() -> Self {
        Self {
            source: None,
            watcher: None,
            start: None,
            last: None,
            settled: false,
            in_frame: false,
            closed: false,
            shown: None,
            reduced: None,
        }
    }
}

impl<S, W> Slot<S, W> {
    /// Start or drop the tick source. `reduced` is only read while the
    /// application wants frames.
    pub fn sync(
        &mut self,
        wanted: bool,
        shown: bool,
        reduced: impl FnOnce() -> bool,
        create: impl FnOnce() -> Option<S>,
    ) {
        if !wanted {
            self.start = None;
            self.last = None;
            self.settled = false;
        } else if !(self.in_frame && reduced()) {
            // Under reduced motion one frame follows each change that did not
            // come from a frame itself, so a looping animation cannot spin.
            self.settled = false;
        }
        if self.closed || !wanted || !shown || self.settled {
            self.source = None;
        } else if self.source.is_none() {
            self.source = create();
        }
    }

    #[cfg(windows)]
    pub fn source(&self) -> Option<&S> {
        self.source.as_ref()
    }

    /// The frame for a tick, or `None` when the tick should do nothing. Call
    /// `end` after the application has handled it.
    pub fn begin(
        &mut self,
        now: Instant,
        wanted: bool,
        shown: bool,
        reduced: bool,
    ) -> Option<AnimationFrame> {
        if self.closed || !wanted || !shown || self.source.is_none() {
            return None;
        }
        let start = *self.start.get_or_insert(now);
        let last = self.last.replace(now).unwrap_or(now);
        self.settled = reduced;
        self.in_frame = true;
        Some(AnimationFrame {
            elapsed: now.saturating_duration_since(start),
            delta: now.saturating_duration_since(last),
            reduced_motion: reduced,
        })
    }

    pub fn end(&mut self) {
        self.in_frame = false;
    }

    /// Note whether the window can be seen. True when this differs from the
    /// last note, so a running step timer is not restarted on every move.
    pub fn visibility(&mut self, shown: bool) -> bool {
        self.shown.replace(shown) != Some(shown)
    }

    /// True when the reduced motion setting differs from the last one seen.
    pub fn motion(&mut self, reduced: bool) -> bool {
        self.reduced
            .replace(reduced)
            .is_some_and(|old| old != reduced)
    }

    /// The window is closing. Nothing starts again.
    pub fn close(&mut self) {
        self.closed = true;
        self.source = None;
        self.watcher = None;
    }
}

/// Body of a thread that paces frames: wait for the display, then post. A wait
/// that fails or returns at once must not turn into a busy loop.
#[cfg(any(windows, test))]
pub(crate) fn pace(
    stop: &std::sync::atomic::AtomicBool,
    mut wait: impl FnMut() -> bool,
    mut post: impl FnMut(),
) {
    use std::{sync::atomic::Ordering, time::Duration};
    while !stop.load(Ordering::Acquire) {
        let started = Instant::now();
        if !wait() || started.elapsed() < Duration::from_millis(2) {
            std::thread::sleep(Duration::from_millis(16));
        }
        if !stop.load(Ordering::Acquire) {
            post();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc, time::Duration};

    struct Source(Rc<Cell<usize>>);
    impl Drop for Source {
        fn drop(&mut self) {
            self.0.set(self.0.get() - 1);
        }
    }

    #[derive(Default)]
    struct Window {
        slot: Slot<Source>,
        live: Rc<Cell<usize>>,
        created: usize,
    }
    impl Window {
        fn sync(&mut self, wanted: bool, shown: bool, reduced: bool) -> usize {
            let live = self.live.clone();
            let created = &mut self.created;
            self.slot.sync(
                wanted,
                shown,
                || reduced,
                || {
                    live.set(live.get() + 1);
                    *created += 1;
                    Some(Source(live.clone()))
                },
            );
            self.live.get()
        }
    }

    #[test]
    fn source_exists_only_while_wanted_shown_and_open() {
        let mut w = Window::default();
        assert_eq!(w.sync(false, true, false), 0);
        assert_eq!(w.sync(true, false, false), 0);
        assert_eq!(w.sync(true, true, false), 1);
        assert_eq!(w.sync(true, true, false), 1);
        assert_eq!(w.created, 1);
        assert_eq!(w.sync(true, false, false), 0);
        assert_eq!(w.sync(true, true, false), 1);
        assert_eq!(w.sync(false, true, false), 0);
        assert_eq!(w.sync(true, true, false), 1);
        w.slot.close();
        assert_eq!(w.live.get(), 0);
        assert_eq!(w.sync(true, true, false), 0);
        assert!(w.slot.begin(Instant::now(), true, true, false).is_none());
    }

    #[test]
    fn frames_report_real_time_across_drops_and_hiding() {
        let mut w = Window::default();
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert!(w.slot.begin(t, true, true, false).is_none());
        w.sync(true, true, false);
        let at = |w: &mut Window, offset| {
            let frame = w.slot.begin(t + ms(offset), true, true, false).unwrap();
            w.slot.end();
            (frame.elapsed, frame.delta)
        };
        assert_eq!(at(&mut w, 0), (ms(0), ms(0)));
        assert_eq!(at(&mut w, 8), (ms(8), ms(8)));
        assert_eq!(at(&mut w, 58), (ms(58), ms(50)));
        w.sync(true, false, false);
        assert!(w.slot.begin(t + ms(60), true, false, false).is_none());
        w.sync(true, true, false);
        assert_eq!(at(&mut w, 1058), (ms(1058), ms(1000)));
        w.sync(false, true, false);
        w.sync(true, true, false);
        assert_eq!(at(&mut w, 2000), (ms(0), ms(0)));
    }

    #[test]
    fn reduced_motion_gives_one_frame_per_outside_change() {
        let mut w = Window::default();
        assert_eq!(w.sync(true, true, true), 1);
        let frame = w.slot.begin(Instant::now(), true, true, true).unwrap();
        assert!(frame.reduced_motion);
        // The application keeps asking, and renders from inside the frame.
        assert_eq!(w.sync(true, true, true), 0);
        w.slot.end();
        assert!(w.slot.begin(Instant::now(), true, true, true).is_none());
        // A later action starts another transition.
        assert_eq!(w.sync(true, true, true), 1);
    }

    #[test]
    fn a_setting_change_during_an_animation_is_applied() {
        let mut w = Window::default();
        w.sync(true, true, false);
        assert!(
            !w.slot
                .begin(Instant::now(), true, true, false)
                .unwrap()
                .reduced_motion
        );
        assert_eq!(w.sync(true, true, false), 1);
        w.slot.end();
        assert!(
            w.slot
                .begin(Instant::now(), true, true, true)
                .unwrap()
                .reduced_motion
        );
        assert_eq!(w.sync(true, true, true), 0);
        w.slot.end();
        assert_eq!(w.sync(true, true, false), 1);

        assert!(!w.slot.motion(false));
        assert!(!w.slot.motion(false));
        assert!(w.slot.motion(true));
        assert!(w.slot.motion(false));
    }

    #[test]
    fn visibility_reports_changes_only() {
        let mut slot = Slot::<()>::default();
        assert!(slot.visibility(true));
        assert!(!slot.visibility(true));
        assert!(slot.visibility(false));
        assert!(slot.visibility(true));
    }

    #[test]
    fn pacing_thread_ends_when_stopped_even_if_the_wait_fails() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (send, recv) = mpsc::channel();
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            pace(
                &flag,
                || false,
                || {
                    let _ = send.send(());
                },
            );
        });
        recv.recv_timeout(Duration::from_secs(5)).unwrap();
        stop.store(true, Ordering::Release);
        thread.join().unwrap();
    }
}
