//! The window is the drop target for files. Text editors keep GTK's own
//! handling, and other widgets and surfaces pass the drag to the window.
use super::pointer::gtk_widget_translate_coordinates;
use super::*;
use std::{cell::Cell, os::unix::ffi::OsStringExt, path::PathBuf};

const COPY: i32 = 1 << 1; // GDK_ACTION_COPY

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_drag_dest_set(widget: Ptr, flags: i32, targets: Ptr, count: i32, actions: i32);
    fn gtk_drag_dest_add_uri_targets(widget: Ptr);
    fn gtk_drag_get_data(widget: Ptr, context: Ptr, target: Ptr, time: u32);
    fn gtk_drag_finish(context: Ptr, success: i32, delete: i32, time: u32);
    fn gtk_selection_data_get_uris(data: Ptr) -> *mut *mut c_char;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_atom_intern(name: *const c_char, only_if_exists: i32) -> Ptr;
    fn gdk_drag_status(context: Ptr, action: i32, time: u32);
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_filename_from_uri(
        uri: *const c_char,
        host: *mut *mut c_char,
        error: *mut Ptr,
    ) -> *mut c_char;
    fn g_strfreev(strings: *mut *mut c_char);
    fn g_free(memory: Ptr);
}

#[derive(Clone, Copy, Default)]
pub(super) struct State {
    // Set from the first motion until the drag ends.
    requested: bool,
    // GTK reports a leave right before a drop, so the leave waits a turn.
    leaving: bool,
    at: (f64, f64),
}

const STATE: Field<Cell<State>> = Field::new(|state| &state.dropping);

pub(super) unsafe fn register(window: Ptr) {
    gtk_drag_dest_set(window, 0, null_mut(), 0, COPY);
    gtk_drag_dest_add_uri_targets(window);
    for (signal, callback) in [
        (c"drag-motion", motion as *const c_void),
        (c"drag-data-received", received as *const c_void),
        (c"drag-leave", left as *const c_void),
        (c"drag-drop", dropped as *const c_void),
    ] {
        g_signal_connect_data(window, signal.as_ptr(), callback, null_mut(), null_mut(), 0);
    }
}

fn update(change: impl FnOnce(&mut State)) -> State {
    STATE.with(|cell| {
        let mut state = cell.get();
        change(&mut state);
        cell.set(state);
        state
    })
}

/// Run one step with the model, then render. Positions are window relative.
unsafe fn deliver(
    step: impl FnOnce(&mut dyn Application, (f64, f64)) -> crate::drag::Reply,
) -> bool {
    let at = STATE.with(Cell::get).at;
    HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = slot.as_mut() else {
            return false;
        };
        let (mut left, mut top) = (0, 0);
        if !host.overlay.is_null() {
            gtk_widget_translate_coordinates(host.overlay, host.window, 0, 0, &mut left, &mut top);
        }
        host.commit_fields();
        let reply = step(
            &mut *host.model,
            (at.0 - f64::from(left), at.1 - f64::from(top)),
        );
        if reply.delivered {
            host.render();
        }
        reply.accepted
    })
}

unsafe extern "C" fn motion(widget: Ptr, context: Ptr, x: i32, y: i32, time: u32, _: Ptr) -> i32 {
    in_widget(widget, || {
        let requested = STATE.with(Cell::get).requested;
        update(|state| {
            state.requested = true;
            state.leaving = false;
            state.at = (f64::from(x), f64::from(y));
        });
        if requested {
            let accepted = deliver(crate::drag::motion);
            gdk_drag_status(context, if accepted { COPY } else { 0 }, time);
        } else {
            let target = gdk_atom_intern(c"text/uri-list".as_ptr(), 0);
            gtk_drag_get_data(widget, context, target, time);
        }
    });
    1
}

unsafe fn paths(selection: Ptr) -> Vec<PathBuf> {
    let uris = gtk_selection_data_get_uris(selection);
    if uris.is_null() {
        return Vec::new();
    }
    let mut paths = Vec::new();
    let mut next = uris;
    while !(*next).is_null() {
        // Remote locations without a local path are skipped.
        let name = g_filename_from_uri(*next, null_mut(), null_mut());
        if !name.is_null() {
            let bytes = CStr::from_ptr(name).to_bytes().to_vec();
            paths.push(std::ffi::OsString::from_vec(bytes).into());
            g_free(name.cast());
        }
        next = next.add(1);
    }
    g_strfreev(uris);
    paths
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn received(
    widget: Ptr,
    context: Ptr,
    _: i32,
    _: i32,
    selection: Ptr,
    _: u32,
    time: u32,
    _: Ptr,
) {
    in_widget(widget, || {
        if !STATE.with(Cell::get).requested {
            return;
        }
        let paths = paths(selection);
        let accepted = deliver(|model, at| crate::drag::enter(model, at, paths));
        gdk_drag_status(context, if accepted { COPY } else { 0 }, time);
    });
}

unsafe extern "C" fn left(widget: Ptr, _: Ptr, _: u32, _: Ptr) {
    in_widget(widget, || {
        update(|state| state.leaving = true);
        let id = WINDOWS.with(Windows::current).0;
        g_timeout_add(0, finish_leave, id as Ptr);
    });
}

unsafe extern "C" fn finish_leave(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        if STATE.with(Cell::get).leaving {
            deliver(|model, _| crate::drag::leave(model));
            STATE.with(|state| state.set(State::default()));
        }
    });
    0
}

unsafe extern "C" fn dropped(widget: Ptr, context: Ptr, x: i32, y: i32, time: u32, _: Ptr) -> i32 {
    in_widget(widget, || {
        update(|state| {
            state.leaving = false;
            state.at = (f64::from(x), f64::from(y));
        });
        let accepted = deliver(crate::drag::drop);
        STATE.with(|state| state.set(State::default()));
        gtk_drag_finish(context, i32::from(accepted), 0, time);
    });
    1
}
