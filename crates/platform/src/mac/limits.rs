use super::*;
use std::ffi::c_void;

const RESIZABLE: usize = 1 << 3;

/// Only a live drag. Zoom has its own callback. Leave programmatic bounds,
/// tiling and fullscreen transitions to AppKit.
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

/// Give AppKit the final zoom target before it starts the animation.
pub(super) unsafe fn standard_frame(window: &Obj, default_frame: NSRect) -> NSRect {
    let Some(aspect) = crate::limits::aspect() else {
        return default_frame;
    };
    if fullscreen::busy() {
        return default_frame;
    }
    let content: NSRect = msg_send![window, contentRectForFrameRect:default_frame];
    let limits = crate::limits::current().unwrap_or_default();
    let fitted = zoom_content(content, aspect, limits);
    msg_send![window, frameRectForContentRect:fitted]
}

fn zoom_content(mut content: NSRect, aspect: WindowAspect, limits: WindowLimits) -> NSRect {
    let size = [
        content.size.width.round() as i32,
        content.size.height.round() as i32,
    ];
    let mut fitted = limits.constrain(aspect, size, 1., false);
    if fitted[0] > size[0] {
        fitted = limits.constrain(aspect, size, 1., true);
    }
    let [w, h] = fitted.map(f64::from);
    content.origin.x += (content.size.width - w) / 2.;
    content.origin.y += content.size.height - h;
    content.size = NSSize::new(w, h);
    content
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

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::ClassType;

    #[test]
    fn delegate_handles_the_standard_zoom_frame() {
        assert!(
            Target::class()
                .instance_method(sel!(windowWillUseStandardFrame:defaultFrame:))
                .is_some()
        );
    }

    #[test]
    fn zoom_without_an_aspect_keeps_the_exact_default_frame() {
        let frame = NSRect::new(NSPoint::new(10.5, 30.), NSSize::new(1250.5, 940.));
        WINDOWS.with(|windows| {
            let id = windows.insert();
            let result = windows.scope(id, || unsafe { standard_frame(&NSObject::new(), frame) });
            windows.remove(id);
            assert_eq!(result, Some(frame));
        });
    }

    #[test]
    fn zoom_centers_the_content_with_fixed_controls_on_its_screen() {
        let content = NSRect::new(NSPoint::new(-1600., 40.), NSSize::new(1600., 940.));
        let aspect = WindowAspect::new(4, 3).excluding(80, 40);
        let fitted = zoom_content(content, aspect, WindowLimits::new());
        assert_eq!(fitted.size, NSSize::new(1280., 940.));
        assert_eq!(fitted.origin, NSPoint::new(-1440., 40.));
    }

    #[test]
    fn wide_content_fits_the_available_width_and_keeps_the_top_edge() {
        let content = NSRect::new(NSPoint::new(0., 40.), NSSize::new(1280., 900.));
        let fitted = zoom_content(content, WindowAspect::new(16, 9), WindowLimits::new());
        assert_eq!(fitted.size, NSSize::new(1280., 720.));
        assert_eq!(fitted.origin, NSPoint::new(0., 220.));
    }
}
