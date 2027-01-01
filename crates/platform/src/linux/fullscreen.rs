//! After a Wayland remap, Mutter needs a normal frame to remember where
//! to put the window when fullscreen ends. GTK 3 and 4 share the tick ABI.
use super::*;

#[cfg(not(feature = "gtk4"))]
pub(super) type Monitor = i32;
#[cfg(feature = "gtk4")]
pub(super) type Monitor = gdk::Monitor;

unsafe extern "C" {
    fn gtk_widget_add_tick_callback(
        widget: Ptr,
        callback: unsafe extern "C" fn(Ptr, Ptr, Ptr) -> i32,
        data: Ptr,
        notify: Ptr,
    ) -> u32;
    fn gtk_widget_remove_tick_callback(widget: Ptr, id: u32);
    fn g_source_remove(id: u32) -> i32;
}

const RESTORE: Field<RefCell<Option<Restore>>> = Field::new(|s| &s.fullscreen_restore);
const MONITOR: Field<std::cell::Cell<Option<Monitor>>> = Field::new(|s| &s.fullscreen_monitor);

pub(super) struct Restore {
    monitor: Option<Monitor>,
    tick: u32,
    timer: u32,
    phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Mapping,
    Painting,
    Requested,
    Confirmed,
    Settling,
}

impl Phase {
    // GTK ticks precede painting. Wait through one paint in each mode.
    // Only the move into Requested can issue the native fullscreen request.
    fn advance(self, timeout: bool) -> Option<Self> {
        match (self, timeout) {
            (Self::Mapping, false) => Some(Self::Painting),
            (Self::Mapping | Self::Painting, _) => Some(Self::Requested),
            (Self::Requested, false) => Some(Self::Requested),
            (Self::Confirmed, false) => Some(Self::Settling),
            _ => None,
        }
    }
}

pub(super) fn pending() -> bool {
    RESTORE.with(|s| s.borrow().is_some())
}

// Mutter can move a minimizing surface across outputs before it leaves them.
// Keep the output the window occupied when it lost focus.
pub(super) fn remember(monitor: Option<Monitor>) {
    MONITOR.with(|m| m.set(monitor));
}

pub(super) unsafe fn begin(window: Ptr, current: Option<Monitor>) {
    let monitor = MONITOR.with(|m| m.take()).or(current);
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    let tick = unsafe { gtk_widget_add_tick_callback(window, frame, id, null_mut()) };
    // Occluded surfaces may not receive a frame callback.
    let timer = unsafe { g_timeout_add(200, timeout, id) };
    RESTORE.with(|s| {
        s.replace(Some(Restore {
            monitor,
            tick,
            timer,
            phase: Phase::Mapping,
        }))
    });
}

pub(super) fn cancel(window: Ptr) -> bool {
    let Some(restore) = RESTORE.with(|s| s.take()) else {
        return false;
    };
    unsafe {
        if restore.tick != 0 {
            gtk_widget_remove_tick_callback(window, restore.tick);
        }
        if restore.timer != 0 {
            g_source_remove(restore.timer);
        }
    }
    true
}

/// The mode change precedes GTK's new allocation, so keep filtering through
/// the first fullscreen paint as well.
pub(super) fn internal_mode(window: Ptr, fullscreen: bool) -> bool {
    let exit = RESTORE.with(|s| {
        let mut slot = s.borrow_mut();
        let r = slot.as_mut()?;
        if fullscreen && r.phase == Phase::Requested {
            r.phase = Phase::Confirmed;
        }
        Some(!fullscreen && matches!(r.phase, Phase::Confirmed | Phase::Settling))
    });
    if exit == Some(true) {
        cancel(window);
    }
    exit == Some(false)
}

unsafe extern "C" fn frame(window: Ptr, _: Ptr, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || advance(window, false)).unwrap_or(0)
}

unsafe extern "C" fn timeout(data: Ptr) -> i32 {
    let id = WindowId(data as usize);
    in_window(id, || {
        WINDOWS
            .with(|w| w.native(id))
            .map_or(0, |window| advance(window as Ptr, true))
    })
    .unwrap_or(0)
}

fn advance(window: Ptr, timeout: bool) -> i32 {
    // Drop the borrow before calling GTK. A mode notification can be synchronous.
    let mut target = None;
    let keep = RESTORE.with(|s| {
        let mut slot = s.borrow_mut();
        let Some(r) = slot.as_mut() else { return false };
        let Some(next) = r.phase.advance(timeout) else {
            // Returning zero removes the current callback.
            if timeout {
                r.timer = 0
            } else {
                r.tick = 0
            }
            return false;
        };
        if next == Phase::Requested && r.phase != next {
            target = Some(r.monitor.take());
        }
        r.phase = next;
        true
    });
    if !keep {
        cancel(window);
    } else if let Some(monitor) = target {
        unsafe { events::resume_fullscreen(window, monitor) };
    }
    i32::from(keep)
}

#[cfg(all(test, not(feature = "gtk4")))]
pub(super) unsafe fn withhold_frames(window: Ptr) {
    let tick = RESTORE.with(|s| std::mem::take(&mut s.borrow_mut().as_mut().unwrap().tick));
    unsafe { gtk_widget_remove_tick_callback(window, tick) };
}

#[test]
fn fullscreen_request_waits_for_paint_or_timeout_and_does_not_repeat() {
    use Phase::*;
    assert_eq!(Mapping.advance(false), Some(Painting));
    assert_eq!(Painting.advance(false), Some(Requested));
    for before in [Mapping, Painting] {
        assert_eq!(before.advance(true), Some(Requested));
    }
    assert_eq!(Requested.advance(false), Some(Requested));
    assert_eq!(Requested.advance(true), None);
    assert_eq!(Confirmed.advance(false), Some(Settling));
    assert_eq!(Settling.advance(false), None);
}
