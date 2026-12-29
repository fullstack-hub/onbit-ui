//! Native wheel input for the list diagnostic. AppKit does not expose a
//! presentation timestamp tied to this window's updates, so none is reported.
use super::*;
use std::{
    cell::Cell,
    ffi::c_void,
    time::{Duration, Instant},
};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        units: u32,
        count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> *mut c_void;
    fn CGEventSetLocation(event: *mut c_void, point: NSPoint);
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: *const c_void);
}
unsafe extern "C" {
    static NSRunLoopCommonModes: &'static NSString;
}

struct Measurement {
    probe: Box<dyn crate::ListProbe>,
    done: bool,
    last_tick: Instant,
    last_composition: i64,
}
thread_local! {
    static MEASUREMENT: RefCell<Option<Measurement>> = const { RefCell::new(None) };
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[ivars = WindowId]
    struct ListTarget;
    impl ListTarget {
        #[unsafe(method(frame:))]
        fn frame(&self, source: &Obj) {
            if BUSY.replace(true) { return; }
            in_window(*self.ivars(), || autoreleasepool(|_| unsafe { tick(source) }));
            BUSY.set(false);
        }
    }
);

unsafe fn tick(source: &Obj) {
    let has_timestamp: bool = msg_send![source, respondsToSelector:sel!(timestamp)];
    let has_duration: bool = msg_send![source, respondsToSelector:sel!(duration)];
    if has_timestamp && has_duration {
        let timestamp: f64 = msg_send![source, timestamp];
        let duration: f64 = msg_send![source, duration];
        if timestamp.is_finite() && duration.is_finite() && timestamp > 0. && duration > 0. {
            let timestamp = (timestamp * 1_000_000.) as i64;
            let duration = (duration * 1_000_000.) as i64;
            MEASUREMENT.with(|slot| {
                if let Some(state) = slot.borrow_mut().as_mut() {
                    if timestamp > state.last_composition && duration > 0 {
                        state.last_composition = timestamp;
                        state.probe.composition(timestamp, duration);
                    }
                }
            });
        }
    }
    let rows = MEASUREMENT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let state = slot.as_mut()?;
        state.last_tick = Instant::now();
        let rows = state.probe.tick();
        if rows.is_none() {
            state.done = true;
        }
        rows
    });
    let Some(rows) = rows.filter(|rows| *rows != 0) else {
        return;
    };
    // Retain across delivery: the scroll notification can cause a render and
    // replace the hierarchy while AppKit is handling the event.
    let view = HOST.with(|slot| {
        let slot = slot.borrow();
        let host = slot.as_ref()?;
        let center = NSPoint::new(400., 300.);
        host.areas.iter().find_map(|area| {
            let bounds: NSRect = msg_send![area.view, bounds];
            let point: NSPoint =
                msg_send![area.view,convertPoint:center,fromView:null_mut::<Obj>()];
            (point.x >= bounds.origin.x
                && point.y >= bounds.origin.y
                && point.x < bounds.origin.x + bounds.size.width
                && point.y < bounds.origin.y + bounds.size.height)
                .then(|| {
                    let retained: Id = msg_send![area.view, retain];
                    retained
                })
        })
    });
    let Some(view) = view else { return };
    let bounds: NSRect = msg_send![view, bounds];
    let center = NSPoint::new(
        bounds.origin.x + bounds.size.width / 2.,
        bounds.origin.y + bounds.size.height / 2.,
    );
    let window: Id = msg_send![view, window];
    let point: NSPoint = msg_send![view,convertPoint:center,toView:null_mut::<Obj>()];
    let screen: NSPoint = msg_send![window,convertPointToScreen:point];
    let screens: Id = msg_send![class!(NSScreen), screens];
    let primary: Id = msg_send![screens, firstObject];
    let screen_frame: NSRect = msg_send![primary, frame];
    let event = CGEventCreateScrollWheelEvent2(null_mut(), 0, 1, rows.saturating_mul(-48), 0, 0);
    if !event.is_null() {
        CGEventSetLocation(
            event,
            NSPoint::new(screen.x, screen_frame.size.height - screen.y),
        );
        let native: Id = msg_send![class!(NSEvent),eventWithCGEvent:event];
        if !native.is_null() {
            let _: () = msg_send![view,scrollWheel:native];
        }
        CFRelease(event);
    }
    let _: () = msg_send![view, release];
}

/// Queue a wheel event for the current application's key window without
/// re-entering its event handler or posting input to other processes.
pub(super) fn comparison_wheel(rows: i32) {
    if rows == 0 {
        return;
    }
    assert!(MainThreadMarker::new().is_some(), "AppKit main thread");
    autoreleasepool(|_| unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let window: Id = msg_send![app, keyWindow];
        if window.is_null() {
            return;
        }
        let content: Id = msg_send![window, contentView];
        if content.is_null() {
            return;
        }
        let bounds: NSRect = msg_send![content, bounds];
        let center = NSPoint::new(
            bounds.origin.x + bounds.size.width / 2.,
            bounds.origin.y + bounds.size.height / 2.,
        );
        let hit: Id = msg_send![content, hitTest:center];
        if hit.is_null() {
            return;
        }
        let point: NSPoint = msg_send![content, convertPoint:center, toView:null_mut::<Obj>()];
        let screen: NSPoint = msg_send![window, convertPointToScreen:point];
        let screens: Id = msg_send![class!(NSScreen), screens];
        let primary: Id = msg_send![screens, firstObject];
        if primary.is_null() {
            return;
        }
        let frame: NSRect = msg_send![primary, frame];
        let event =
            CGEventCreateScrollWheelEvent2(null_mut(), 0, 1, rows.saturating_mul(-48), 0, 0);
        if event.is_null() {
            return;
        }
        CGEventSetLocation(event, NSPoint::new(screen.x, frame.size.height - screen.y));
        let native: Id = msg_send![class!(NSEvent), eventWithCGEvent:event];
        if !native.is_null() {
            let _: () = msg_send![hit, performSelector:sel!(scrollWheel:), withObject:native, afterDelay:0.0_f64];
        }
        CFRelease(event);
    });
}

pub(super) fn run(model: impl Application + 'static, probe: Box<dyn crate::ListProbe>) {
    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    autoreleasepool(|_| {
        WINDOWS.with(|windows| unsafe {
            tooltips::register_delay();
            let app: Id = msg_send![class!(NSApplication), sharedApplication];
            let _: bool = msg_send![app,setActivationPolicy:0_isize];
            standard_menu(app);
            let root = windows.insert();
            windows.scope(root, || {
                let (host, placement) = make_host(Box::new(model), None);
                let (window, target) = (host.window, host.target);
                prepare_window(host, &placement, false);
                let _: () = msg_send![app,finishLaunching];
                show_window(app, window, target, &placement, None);
                MEASUREMENT.with(|slot| {
                    *slot.borrow_mut() = Some(Measurement {
                        probe,
                        done: false,
                        last_tick: Instant::now(),
                        last_composition: 0,
                    });
                });
                let target = ListTarget::alloc(mtm).set_ivars(root);
                let target: Retained<ListTarget> = msg_send![super(target), init];
                let view: Id = msg_send![window,contentView];
                let run_loop: Id = msg_send![class!(NSRunLoop),mainRunLoop];
                let linked: bool = msg_send![view,respondsToSelector:sel!(displayLinkWithTarget:selector:)];
                let source: Retained<Obj> = if linked {
                    msg_send![view,displayLinkWithTarget:&*target,selector:sel!(frame:)]
                } else {
                    msg_send![class!(NSTimer),timerWithTimeInterval:1.0_f64 / 60.0,target:&*target,selector:sel!(frame:),userInfo:null_mut::<Obj>(),repeats:true]
                };
                if linked {
                    let _: () = msg_send![&*source,addToRunLoop:run_loop,forMode:NSRunLoopCommonModes];
                } else {
                    let _: () = msg_send![run_loop,addTimer:&*source,forMode:NSRunLoopCommonModes];
                }
                let started = Instant::now();
                loop {
                    pump_gallery(app, 0.05);
                    let stop = MEASUREMENT.with(|slot| {
                        slot.borrow().as_ref().is_none_or(|state| {
                            state.done || state.last_tick.elapsed() > Duration::from_secs(3)
                        })
                    });
                    if stop || started.elapsed() > Duration::from_secs(180) {
                        break;
                    }
                }
                let _: () = msg_send![&*source,invalidate];
                MEASUREMENT.with(|slot| { slot.borrow_mut().take(); });
            });
            windows.scope(root, events::stop);
            close_children();
            dispose_window(root);
        });
    });
}
