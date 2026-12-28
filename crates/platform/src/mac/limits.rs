use super::*;
use std::ffi::c_void;

const RESIZABLE: usize = 1 << 3;

/// Only a live drag. Programmatic bounds and the system's zoom, tiling and
/// fullscreen transitions must not be projected onto the media aspect.
pub(super) unsafe fn resize(window: &Obj, proposed: NSSize) -> NSSize {
    let Some(aspect) = crate::limits::aspect() else {
        return proposed;
    };
    let live: bool = msg_send![window, inLiveResize];
    if !live || fullscreen::busy() {
        return proposed;
    }
    let frame: NSRect = msg_send![window, frame];
    let content: NSRect = msg_send![window,contentRectForFrameRect:frame];
    let dx = frame.size.width - content.size.width;
    let dy = frame.size.height - content.size.height;
    let from_width =
        (proposed.width - frame.size.width).abs() >= (proposed.height - frame.size.height).abs();
    let client = [
        (proposed.width - dx).round() as i32,
        (proposed.height - dy).round() as i32,
    ];
    let [w, h] = crate::limits::current()
        .unwrap_or_default()
        .constrain(aspect, client, 1., from_width);
    NSSize::new(f64::from(w) + dx, f64::from(h) + dy)
}

pub(super) fn schedule() {
    let id = WINDOWS.with(Windows::current).0 as *mut c_void;
    events::schedule(id, apply_later, false);
}

extern "C" fn apply_later(data: *mut c_void) {
    in_window(WindowId(data as usize), || unsafe { apply() });
}

/// Run while the host is free, so that the new size reaches the application.
pub(super) unsafe fn apply() {
    let Some(limits) = crate::limits::current() else {
        return;
    };
    let host = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        Some(slot.as_ref().map(|host| (host.window, host.scale)))
    });
    let Some(host) = host else {
        return schedule();
    };
    let Some((window, scale)) = host else { return };
    // Fullscreen asks again when the window is back.
    if fullscreen::busy() {
        return;
    }
    let mask: usize = msg_send![window, styleMask];
    let wanted = if limits.resizable {
        mask | RESIZABLE
    } else {
        mask & !RESIZABLE
    };
    if wanted != mask {
        let _: () = msg_send![window,setStyleMask:wanted];
        chrome::refresh_title();
    }
    let (w, h) = limits.min_size.unwrap_or((0, 0));
    let min = NSSize::new(f64::from(w) * scale, f64::from(h) * scale);
    let _: () = msg_send![window,setContentMinSize:min];
    let outer: NSRect = msg_send![window, frame];
    let mut content: NSRect = msg_send![window,contentRectForFrameRect:outer];
    if content.size.width >= min.width && content.size.height >= min.height {
        return;
    }
    content.size.width = content.size.width.max(min.width);
    content.size.height = content.size.height.max(min.height);
    let mut grown: NSRect = msg_send![window,frameRectForContentRect:content];
    // The top left corner stays.
    grown.origin.x = outer.origin.x;
    grown.origin.y = outer.origin.y + outer.size.height - grown.size.height;
    let _: () = msg_send![window,setFrame:grown,display:true];
}
