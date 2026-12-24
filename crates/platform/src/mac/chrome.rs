//! Borderless popups and application content in the title bar.
use super::*;
use crate::content;
use crate::frame::{self, FRAME};
use onbit_core::{Popup, TitleBarInsets};

const NONACTIVATING_PANEL: usize = 1 << 7;
const RESIZABLE: usize = 1 << 3;
const FULL_SCREEN: usize = 1 << 14;
const FULL_SIZE_CONTENT: usize = 1 << 15;
const ABOVE: isize = 1;

pub(super) fn style(observes: bool) -> usize {
    if frame::popup().is_some() {
        return NONACTIVATING_PANEL; // Borderless is zero.
    }
    let base = if observes { 15 } else { 7 };
    if FRAME.with(|frame| frame.titled.get()) {
        base | FULL_SIZE_CONTENT
    } else {
        base
    }
}

pub(super) unsafe fn configure(window: Id) {
    if let Some(popup) = frame::popup() {
        let _: () = msg_send![window,setHidesOnDeactivate:false];
        let _: () = msg_send![window,setLevel:level(popup)];
        // NSWindowCollectionBehaviorFullScreenAuxiliary
        let _: () = msg_send![window,setCollectionBehavior:1_usize << 8];
        if popup.transparent {
            let _: () = msg_send![window,setOpaque:false];
            let clear: Id = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![window,setBackgroundColor:clear];
        }
    } else if FRAME.with(|frame| frame.titled.get()) {
        let _: () = msg_send![window,setTitlebarAppearsTransparent:true];
        let _: () = msg_send![window,setTitleVisibility:1_isize];
        // Only declared drag regions move the window. The system would
        // otherwise drag it from any view under the title bar.
        let _: () = msg_send![window,setMovable:false];
    }
}

fn level(popup: Popup) -> isize {
    // NSFloatingWindowLevel or NSNormalWindowLevel
    if popup.always_on_top { 3 } else { 0 }
}

fn parent_window() -> Option<Id> {
    WINDOWS.with(|windows| {
        let parent = windows.parent(windows.current())?;
        windows.scope(parent, || {
            NATIVE_WINDOW.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .map(|window| Retained::as_ptr(window).cast_mut())
            })
        })?
    })
}

/// Initial position of a popup without explicit screen bounds.
pub(super) unsafe fn position(window: Id, popup: Popup, (w, h): (i32, i32)) {
    let Some(parent) = parent_window() else {
        let _: () = msg_send![window, center];
        return;
    };
    let view: Id = msg_send![parent, contentView];
    let shown: NSRect = msg_send![view, frame];
    let logical: NSRect = msg_send![view, bounds];
    let scale = shown.size.width / logical.size.width.max(1.);
    let [x, y, width, height] = events::content_rect(parent);
    let at = |v: i32| (f64::from(v) * scale).round() as i32;
    let origin = match popup.anchor {
        Some([a, b]) => [x + at(a), y + at(b)],
        None => [x + (width - w) / 2, y + (height - h) / 2],
    };
    let areas: Vec<_> = events::monitors().iter().map(|m| m.work_area).collect();
    events::place(window, frame::anchored(origin, [w, h], &areas));
}

/// Order a popup above its opening window without activating the application.
pub(super) unsafe fn show(window: Id, popup: Popup) {
    if let Some(parent) = parent_window() {
        let attached: Id = msg_send![window, parentWindow];
        if attached.is_null() && msg_send![parent, isVisible] {
            let _: () = msg_send![parent,addChildWindow:window,ordered:ABOVE];
            let _: () = msg_send![window,setLevel:level(popup)];
        }
    }
    if popup.focusable {
        let _: () = msg_send![window,makeKeyAndOrderFront:null_mut::<Obj>()];
    } else {
        let _: () = msg_send![window, orderFrontRegardless];
    }
}

/// A button went down in the current window, or outside the application.
pub(super) fn pressed(inside: bool) {
    WINDOWS.with(|windows| {
        let at = inside.then(|| windows.current());
        for id in windows.dismissed_by(at) {
            events::schedule(id.0 as *mut std::ffi::c_void, close_popup, false);
        }
    });
}

extern "C" fn close_popup(data: *mut std::ffi::c_void) {
    in_window(WindowId(data as usize), || unsafe { close() });
}

unsafe fn close() {
    let Some(window) = own_window() else { return };
    if !msg_send![window, isVisible] || crate::dialog::open().is_some() {
        return;
    }
    match content::close_requested() {
        content::Close::Hide => {
            let _: () = msg_send![window,orderOut:null_mut::<Obj>()];
            events::visibility();
        }
        content::Close::Default => {
            let _: () = msg_send![window, close];
        }
        content::Close::Defer => {}
    }
}

fn own_window() -> Option<Id> {
    NATIVE_WINDOW.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|window| Retained::as_ptr(window).cast_mut())
    })
}

/// A focused popup lost the keyboard. Wait for the next key window.
pub(super) fn resigned() {
    if frame::popup().is_some_and(|p| p.close_on_outside_click) {
        let id = WINDOWS.with(Windows::current);
        events::schedule(id.0 as *mut std::ffi::c_void, check_focus, false);
    }
}

extern "C" fn check_focus(data: *mut std::ffi::c_void) {
    let id = WindowId(data as usize);
    in_window(id, || unsafe {
        let Some(window) = own_window() else { return };
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let key: Id = msg_send![app, keyWindow];
        let kept = key == window
            || WINDOWS.with(|windows| {
                windows
                    .id_for_native(key as usize)
                    .is_some_and(|key| windows.within(key, id))
            });
        if !kept {
            close();
        }
    });
}

/// Press in a drag region: move the window or apply the double click setting.
pub(super) unsafe fn drag(window: Id, event: Id) -> bool {
    let inside = HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return false;
        };
        let Some(host) = slot.as_ref() else {
            return false;
        };
        if host.window != window || host.root.is_null() || host.ui.drag_regions.is_empty() {
            return false;
        }
        let point: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![host.root, convertPoint:point,fromView:null_mut::<Obj>()];
        let (_, h) = host.app.size();
        host.ui.drags_window(
            point.x.floor() as i32,
            (f64::from(h) - point.y).floor() as i32,
        )
    });
    let sheet: Id = msg_send![window, attachedSheet];
    if !inside || !sheet.is_null() {
        return false;
    }
    // The window buttons lie over the drag region and take their own clicks.
    let at: NSPoint = msg_send![event, locationInWindow];
    let buttons =
        [0_usize, 1, 2].map(|kind| -> Id { msg_send![window, standardWindowButton: kind] });
    if on_button(&buttons, at) {
        return false;
    }
    if on_edge(window, at) {
        return false;
    }
    let clicks: isize = msg_send![event, clickCount];
    if clicks == 1 {
        let _: () = msg_send![window,performWindowDragWithEvent:event];
    } else if clicks == 2 && frame::popup().is_none() {
        double_click(window);
    }
    true
}

/// Whether a point of the window is on one of its buttons that shows.
unsafe fn on_button(buttons: &[Id], at: NSPoint) -> bool {
    buttons.iter().any(|&button| {
        if button.is_null() || msg_send![button, isHiddenOrHasHiddenAncestor] {
            return false;
        }
        let none: Id = null_mut();
        let point: NSPoint = msg_send![button, convertPoint: at, fromView: none];
        let bounds: NSRect = msg_send![button, bounds];
        point.x >= bounds.origin.x
            && point.y >= bounds.origin.y
            && point.x < bounds.origin.x + bounds.size.width
            && point.y < bounds.origin.y + bounds.size.height
    })
}

/// Whether a press belongs to a scroll bar or resizes the window.
pub(super) unsafe fn takes_press(window: Id, event: Id) -> bool {
    let at: NSPoint = msg_send![event, locationInWindow];
    let content: Id = msg_send![window, contentView];
    let edge: Id = msg_send![content, superview];
    if edge.is_null() {
        return false;
    }
    bars::is_bar(msg_send![edge, hitTest: at]) || on_edge(window, at)
}

/// Whether AppKit resizes the window from a point. Its frame view then takes the
/// press itself, although the content reaches there.
unsafe fn on_edge(window: Id, at: NSPoint) -> bool {
    let mask: usize = msg_send![window, styleMask];
    if mask & RESIZABLE == 0 || mask & FULL_SCREEN != 0 {
        return false;
    }
    let content: Id = msg_send![window, contentView];
    let edge: Id = msg_send![content, superview];
    if edge.is_null() {
        return false;
    }
    let hit: Id = msg_send![edge, hitTest: at];
    hit == edge
}

unsafe fn double_click(window: Id) {
    let defaults: Id = msg_send![class!(NSUserDefaults), standardUserDefaults];
    let action: *const NSString = msg_send![defaults,stringForKey:&*ns("AppleActionOnDoubleClick")];
    let minimize: bool = msg_send![defaults,boolForKey:&*ns("AppleMiniaturizeOnDoubleClick")];
    let action = action.as_ref().map(ToString::to_string);
    let sender = null_mut::<Obj>();
    match action.as_deref() {
        Some("None") => {}
        Some("Minimize") => {
            let _: () = msg_send![window,performMiniaturize:sender];
        }
        None if minimize => {
            let _: () = msg_send![window,performMiniaturize:sender];
        }
        _ => {
            let _: () = msg_send![window,performZoom:sender];
        }
    }
}

/// Give the system title bar the color of the window. Dragging, double click
/// and the window buttons stay with the system.
pub(super) unsafe fn sync_blend(host: &Host) {
    let Some(blend) = frame::blend_change(&*host.app, host.ui.theme) else {
        return;
    };
    let window = host.window;
    let _: () = msg_send![window,setTitlebarAppearsTransparent:true];
    // NSTitlebarSeparatorStyleNone
    let _: () = msg_send![window,setTitlebarSeparatorStyle:1_isize];
    let _: () = msg_send![window,setTitleVisibility:isize::from(blend.hide_title)];
    let _: () = msg_send![window,setBackgroundColor:color(blend.background)];
}

/// Place the window buttons and report the space they take.
pub(super) unsafe fn sync_title(host: &mut Host) {
    let Some(bar) = frame::title_bar(&*host.app) else {
        return;
    };
    let window = host.window;
    let mask: usize = msg_send![window, styleMask];
    let insets = if mask & FULL_SCREEN != 0 {
        TitleBarInsets::default()
    } else {
        let close: Id = msg_send![window,standardWindowButton:0_usize];
        let minimize: Id = msg_send![window,standardWindowButton:1_usize];
        let zoom: Id = msg_send![window,standardWindowButton:2_usize];
        if let Some([x, y]) = bar.traffic_lights {
            let button: NSRect = msg_send![close, frame];
            let next: NSRect = msg_send![minimize, frame];
            let spacing = next.origin.x - button.origin.x;
            let titlebar: Id = msg_send![close, superview];
            let container: Id = msg_send![titlebar, superview];
            let outer: NSRect = msg_send![window, frame];
            // The buttons are clipped to the title bar, so it grows with them.
            let height = button.size.height + 2. * f64::from(y);
            let strip = frame(0., outer.size.height - height, outer.size.width, height);
            let _: () = msg_send![container,setFrame:strip];
            for (i, view) in [close, minimize, zoom].into_iter().enumerate() {
                let origin = NSPoint::new(
                    f64::from(x) + i as f64 * spacing,
                    (height - button.size.height) / 2.,
                );
                let _: () = msg_send![view,setFrameOrigin:origin];
            }
        }
        let first: NSRect = msg_send![close, frame];
        let last: NSRect = msg_send![zoom, frame];
        TitleBarInsets {
            left: ((last.origin.x + last.size.width + first.origin.x) / host.scale).ceil() as i32,
            right: 0,
            height: bar.height,
        }
    };
    if frame::insets(&mut *host.app, insets) {
        content::request_redraw();
    }
}

pub(super) fn refresh_title() {
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            unsafe { sync_title(host) };
        }
    });
}

#[test]
fn a_window_button_over_a_drag_region_takes_its_own_click() {
    autoreleasepool(|_| unsafe {
        let strip = make(class!(NSView), frame(0., 0., 200., 40.));
        let button = make(class!(NSView), frame(20., 13., 14., 14.));
        let _: () = msg_send![strip, addSubview: button];
        let buttons = [null_mut(), button];
        assert!(on_button(&buttons, NSPoint::new(27., 20.)));
        assert!(!on_button(&buttons, NSPoint::new(40., 20.)));
        let _: () = msg_send![button, setHidden: true];
        assert!(!on_button(&buttons, NSPoint::new(27., 20.)));
    });
}
