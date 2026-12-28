//! Composition-paced tick, motion setting and visibility of one Win32 window.
use super::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Instant,
};

pub(crate) type Frames = crate::frames::Slot<Ticker>;
const FRAMES: Field<RefCell<Frames>> = Field::new(|state| &state.frames);

const FRAME: u32 = WM_APP + 37;
const SHOWN: u32 = WM_APP + 38;
const MOTION: u32 = WM_APP + 39;
pub(super) const STEP: usize = 0x4e41;
// A menu or dialog can hold the model while it pumps messages, so wait with a
// timer instead of posting again at once.
const SHOWN_RETRY: usize = 0x4e44;
const MOTION_RETRY: usize = 0x4e45;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmFlush() -> i32;
}

/// A thread that posts one `FRAME` after each composition. Dropping it ends
/// the thread before returning.
pub(crate) struct Ticker {
    stop: Arc<AtomicBool>,
    pending: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn ticker(hwnd: HWND) -> Option<Ticker> {
    let stop = Arc::new(AtomicBool::new(false));
    let pending = Arc::new(AtomicBool::new(false));
    let (flag, queued, window) = (stop.clone(), pending.clone(), hwnd as usize);
    let thread = std::thread::Builder::new()
        .name("onbit-frames".into())
        .spawn(move || {
            crate::frames::pace(
                &flag,
                || unsafe { DwmFlush() >= 0 },
                || {
                    // One message at a time, so a slow frame cannot fill the queue.
                    if !queued.swap(true, Ordering::AcqRel)
                        && unsafe { PostMessageW(window as HWND, FRAME, 0, 0) } == 0
                    {
                        queued.store(false, Ordering::Release);
                    }
                },
            )
        })
        .ok()?;
    Some(Ticker {
        stop,
        pending,
        thread: Some(thread),
    })
}

pub(super) unsafe fn reduced_motion() -> bool {
    let mut enabled = 1i32;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0);
    enabled == 0
}

/// Start or stop the tick to match the application and the window.
pub(super) unsafe fn sync(host: &mut Host, hwnd: HWND) {
    let wanted = host.app.get_mut().wants_animation_frames();
    let shown = wanted && window_shown(hwnd);
    FRAMES.with(|frames| {
        frames.borrow_mut().sync(
            wanted,
            shown,
            || unsafe { reduced_motion() },
            || ticker(hwnd),
        )
    });
}

/// Whether a timer that runs with `running` fires too late for `delay`.
/// Setting a running timer starts its wait again, so a window that renders more
/// often than the delay would never step.
fn replaces(running: Option<u32>, delay: u32) -> bool {
    running.is_none_or(|running| running > delay)
}

pub(super) unsafe fn start_step(host: &mut Host, hwnd: HWND) {
    let delay = if host.clock.1.active() { 16 } else { 100 };
    if replaces(host.step, delay) && SetTimer(hwnd, STEP, delay, None) != 0 {
        host.step = Some(delay);
    }
}

pub(super) unsafe fn stop_step(host: &mut Host, hwnd: HWND) {
    if host.step.take().is_some() {
        KillTimer(hwnd, STEP);
    }
}

/// Whether the 100 ms step timer may run for this window.
pub(super) unsafe fn can_step(hwnd: HWND) -> bool {
    let shown = window_shown(hwnd);
    if !shown {
        FRAMES.with(|frames| frames.borrow_mut().visibility(false));
    }
    shown
}

unsafe fn tick(hwnd: HWND) {
    HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return;
        };
        let Some(host) = slot.as_mut() else { return };
        let wanted = host.app.get_mut().wants_animation_frames();
        let shown = window_shown(hwnd);
        let frame = FRAMES.with(|frames| {
            frames
                .borrow_mut()
                .begin(Instant::now(), wanted, shown, reduced_motion())
        });
        let Some(frame) = frame else {
            sync(host, hwnd);
            return;
        };
        if host.app.get_mut().animation_frame(frame) {
            host.render(hwnd);
        } else {
            sync(host, hwnd);
        }
        FRAMES.with(|frames| frames.borrow_mut().end());
    });
    events::sync_text_input(hwnd);
}

/// Window messages of this module. `None` lets the message continue.
pub(super) unsafe fn message(hwnd: HWND, message: u32, wparam: WPARAM) -> Option<LRESULT> {
    match message {
        WM_TIMER if wparam == SHOWN_RETRY => {
            KillTimer(hwnd, wparam);
            shown_changed(hwnd);
            Some(0)
        }
        WM_TIMER if wparam == MOTION_RETRY => {
            KillTimer(hwnd, wparam);
            motion_changed(hwnd);
            Some(0)
        }
        FRAME => {
            tick(hwnd);
            // Cleared after the frame, so input is read before the next one.
            FRAMES.with(|frames| {
                if let Some(ticker) = frames.borrow().source() {
                    ticker.pending.store(false, Ordering::Release);
                }
            });
            Some(0)
        }
        SHOWN => {
            shown_changed(hwnd);
            Some(0)
        }
        MOTION => {
            motion_changed(hwnd);
            Some(0)
        }
        // Posted, because these arrive from inside calls that hold the model.
        WM_SIZE | WM_WINDOWPOSCHANGED | WM_SHOWWINDOW => {
            PostMessageW(hwnd, SHOWN, 0, 0);
            None
        }
        WM_SETTINGCHANGE => {
            PostMessageW(hwnd, MOTION, 0, 0);
            None
        }
        WM_DESTROY => {
            FRAMES.with(|frames| frames.borrow_mut().close());
            None
        }
        _ => None,
    }
}

unsafe fn shown_changed(hwnd: HWND) {
    HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            SetTimer(hwnd, SHOWN_RETRY, 16, None);
            return;
        };
        let Some(host) = slot.as_mut() else { return };
        let shown = window_shown(hwnd);
        let changed = FRAMES.with(|frames| frames.borrow_mut().visibility(shown));
        sync(host, hwnd);
        items::animate_progress(host, hwnd);
        if !changed {
            return;
        }
        if !shown {
            stop_step(host, hwnd);
        } else if host.clock.active() || host.app.get_mut().animating() {
            start_step(host, hwnd);
        }
    });
}

unsafe fn motion_changed(hwnd: HWND) {
    HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            SetTimer(hwnd, MOTION_RETRY, 16, None);
            return;
        };
        let Some(host) = slot.as_mut() else { return };
        let reduced = reduced_motion();
        if FRAMES.with(|frames| frames.borrow_mut().motion(reduced)) {
            host.app.get_mut().set_reduced_motion(reduced);
            host.render(hwnd);
        }
    });
}

/// Remember the setting that the application was told before its first render.
pub(super) unsafe fn watch() {
    FRAMES.with(|frames| frames.borrow_mut().motion(reduced_motion()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_render_keeps_the_running_step_timer_unless_it_needs_a_shorter_wait() {
        assert!(replaces(None, 100));
        assert!(!replaces(Some(100), 100));
        assert!(!replaces(Some(16), 100));
        assert!(replaces(Some(100), 16));
    }
}
