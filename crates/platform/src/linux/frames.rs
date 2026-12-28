//! Frame clock tick, motion setting and visibility of one GTK window.
use super::*;
use std::time::Instant;

pub(crate) type Frames = crate::frames::Slot<Ticker>;
const FRAMES: Field<RefCell<Frames>> = Field::new(|state| &state.frames);
const RETRY: u32 = 16;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_add_tick_callback(
        widget: Ptr,
        callback: unsafe extern "C" fn(Ptr, Ptr, Ptr) -> i32,
        data: Ptr,
        notify: Ptr,
    ) -> u32;
    fn gtk_widget_remove_tick_callback(widget: Ptr, id: u32);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_connect_object(
        instance: Ptr,
        signal: *const c_char,
        callback: *const c_void,
        object: Ptr,
        flags: u32,
    ) -> usize;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_source_remove(id: u32) -> i32;
}

/// A tick callback of the window's frame clock.
pub(crate) struct Ticker {
    window: Ptr,
    id: u32,
}

impl Drop for Ticker {
    fn drop(&mut self) {
        unsafe { gtk_widget_remove_tick_callback(self.window, self.id) };
    }
}

unsafe extern "C" fn ticked(_: Ptr, _: Ptr, data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || tick());
    // `Ticker` removes the callback, also from inside it.
    1
}

unsafe fn ticker(window: Ptr) -> Option<Ticker> {
    let data = WINDOWS.with(Windows::current).0 as Ptr;
    let id = gtk_widget_add_tick_callback(window, ticked, data, null_mut());
    (id != 0).then_some(Ticker { window, id })
}

pub(super) unsafe fn reduced_motion(window: Ptr) -> bool {
    let mut enabled = 1_i32;
    g_object_get(
        gtk_widget_get_settings(window),
        c"gtk-enable-animations".as_ptr(),
        &raw mut enabled,
        null_mut::<c_char>(),
    );
    enabled == 0
}

/// Start or stop the tick to match the application and the window.
pub(super) unsafe fn sync(host: &Host) {
    let wanted = host.model.wants_animation_frames();
    let window = host.window;
    let shown = wanted && events::surface_state(window).0;
    FRAMES.with(|frames| {
        frames.borrow_mut().sync(
            wanted,
            shown,
            || unsafe { reduced_motion(window) },
            || unsafe { ticker(window) },
        )
    });
}

/// Whether the 100 ms step timer may run for this window.
pub(super) unsafe fn can_step(window: Ptr) -> bool {
    let shown = events::surface_state(window).0;
    if !shown {
        FRAMES.with(|frames| frames.borrow_mut().visibility(false));
    }
    shown
}

unsafe fn tick() {
    HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return;
        };
        let Some(host) = slot.as_mut() else { return };
        let wanted = host.model.wants_animation_frames();
        let shown = events::surface_state(host.window).0;
        let reduced = reduced_motion(host.window);
        let frame = FRAMES.with(|frames| {
            frames
                .borrow_mut()
                .begin(Instant::now(), wanted, shown, reduced)
        });
        let Some(frame) = frame else {
            sync(host);
            return;
        };
        host.commit_fields();
        if host.model.animation_frame(frame) {
            host.render();
        } else {
            sync(host);
        }
        FRAMES.with(|frames| frames.borrow_mut().end());
    });
    events::sync_text_input();
}

/// Connect the visibility and motion setting signals of the current window.
pub(super) unsafe fn watch(window: Ptr) {
    const SWAPPED: u32 = 1 << 1;
    let data = WINDOWS.with(Windows::current).0 as Ptr;
    for signal in [c"map", c"unmap", c"window-state-event"] {
        g_signal_connect_data(
            window,
            signal.as_ptr(),
            visibility as *const c_void,
            data,
            null_mut(),
            SWAPPED,
        );
    }
    g_signal_connect_object(
        gtk_widget_get_settings(window),
        c"notify::gtk-enable-animations".as_ptr(),
        motion_changed as *const c_void,
        window,
        SWAPPED,
    );
    let reduced = reduced_motion(window);
    FRAMES.with(|frames| frames.borrow_mut().motion(reduced));
}

/// Deferred, because GTK emits these from inside calls that hold the model.
unsafe extern "C" fn visibility(data: Ptr) -> i32 {
    g_timeout_add(RETRY, shown_changed, data);
    0
}

unsafe extern "C" fn motion_changed(window: Ptr) {
    in_widget(window, || {
        let data = WINDOWS.with(Windows::current).0 as Ptr;
        g_timeout_add(RETRY, motion, data);
    });
}

/// Run `f` with the host. A non-zero result keeps the timeout while the model
/// is busy, for example in a nested loop.
unsafe fn with_host(data: Ptr, f: impl FnOnce(&mut Host)) -> i32 {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                return 1;
            };
            if let Some(host) = slot.as_mut() {
                f(host);
            }
            0
        })
    })
    .unwrap_or(0)
}

unsafe extern "C" fn shown_changed(data: Ptr) -> i32 {
    with_host(data, |host| unsafe {
        let shown = events::surface_state(host.window).0;
        let changed = FRAMES.with(|frames| frames.borrow_mut().visibility(shown));
        sync(host);
        items::animate_progress(host);
        if !changed {
            return;
        }
        if !shown {
            cancel_step(host);
        } else if host.clock.active() || host.model.animating() {
            host.schedule_step();
        }
    })
}

unsafe extern "C" fn motion(data: Ptr) -> i32 {
    with_host(data, |host| unsafe {
        let reduced = reduced_motion(host.window);
        if FRAMES.with(|frames| frames.borrow_mut().motion(reduced)) {
            host.model.set_reduced_motion(reduced);
            host.render();
        }
    })
}

unsafe fn cancel_step(host: &mut Host) {
    let id = std::mem::take(&mut host.scheduled);
    if id != 0 {
        g_source_remove(id);
    }
}

/// Release the tick and the step timer of a closing window.
pub(super) fn close() {
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            unsafe {
                cancel_step(host);
                items::stop(host);
            }
        }
    });
    FRAMES.with(|frames| frames.borrow_mut().close());
}
