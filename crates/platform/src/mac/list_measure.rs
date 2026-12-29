//! Native wheel input for the list diagnostic. AppKit does not expose a
//! presentation timestamp tied to this window's updates, so none is reported.
mod layers;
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
    static TRACE: Cell<bool> = const { Cell::new(false) };
}

impl Measurement {
    fn advance(&mut self, frame: Option<(i64, i64)>) -> Option<i32> {
        // One event pump can dispatch several frames before the outer loop
        // invalidates its display link. The first None has saved the trial.
        if self.done {
            return None;
        }
        if let Some((timestamp, duration)) = frame
            && timestamp > self.last_composition
            && duration > 0
        {
            self.last_composition = timestamp;
            self.probe.composition(timestamp, duration);
        }
        self.last_tick = Instant::now();
        let rows = self.probe.tick();
        self.done = rows.is_none();
        rows
    }
}

pub(super) struct Span(&'static str, Instant);
impl Drop for Span {
    fn drop(&mut self) {
        let elapsed = self.1.elapsed();
        MEASUREMENT.with(|slot| {
            // AppKit can draw synchronously inside a display-link callback.
            if let Ok(mut slot) = slot.try_borrow_mut()
                && let Some(state) = slot.as_mut()
                && !state.done
            {
                state.probe.stage(self.0, 1, elapsed);
            }
        });
    }
}
pub(super) fn span(name: &'static str) -> Option<Span> {
    TRACE.get().then(|| Span(name, Instant::now()))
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
    let frame = (has_timestamp && has_duration)
        .then(|| {
            let timestamp: f64 = msg_send![source, timestamp];
            let duration: f64 = msg_send![source, duration];
            (timestamp, duration)
        })
        .filter(|(t, d)| t.is_finite() && d.is_finite())
        .map(|(t, d)| ((t * 1_000_000.) as i64, (d * 1_000_000.) as i64));
    let rows = MEASUREMENT.with_borrow_mut(|slot| slot.as_mut()?.advance(frame));
    let Some(rows) = rows.filter(|rows| *rows != 0) else {
        return;
    };
    let _wheel = span("wheel");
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
    let point: NSPoint = msg_send![view,convertPoint:center,toView:null_mut::<Obj>()];
    if let Some(native) = wheel_event(point, rows) {
        let _: () = msg_send![view,scrollWheel:&*native];
    }
    let _: () = msg_send![view, release];
}

// A CGEvent converted directly into an NSEvent has no associated window.
// Unlike an event posted through WindowServer, it reaches the target with
// screen coordinates in locationInWindow. Both targets consume that value
// as a window point. Supply the content point, independent of window origin.
unsafe fn wheel_event(point: NSPoint, rows: i32) -> Option<Retained<Obj>> {
    let screens: Id = msg_send![class!(NSScreen), screens];
    let primary: Id = msg_send![screens, firstObject];
    if primary.is_null() {
        return None;
    }
    let screen: NSRect = msg_send![primary, frame];
    local_wheel(point, rows, screen.size.height)
}

unsafe fn local_wheel(point: NSPoint, rows: i32, height: f64) -> Option<Retained<Obj>> {
    let event = CGEventCreateScrollWheelEvent2(null_mut(), 0, 1, rows.saturating_mul(-48), 0, 0);
    if event.is_null() {
        return None;
    }
    CGEventSetLocation(event, NSPoint::new(point.x, height - point.y));
    let native: Option<Retained<Obj>> = msg_send![class!(NSEvent),eventWithCGEvent:event];
    CFRelease(event);
    native
}

thread_local! {
    static COMPARISON: RefCell<Option<objc2::rc::Weak<Obj>>> = const {RefCell::new(None)};
}

unsafe fn titled_window(windows: Id, name: &str) -> Option<Retained<Obj>> {
    let count: usize = msg_send![windows, count];
    let title = ns(name);
    let mut found = None;
    for i in 0..count {
        let window: Id = msg_send![windows,objectAtIndex:i];
        let text: Id = msg_send![window, title];
        if !text.is_null() && msg_send![text,isEqualToString:&*title] {
            if found.is_some() {
                return None;
            }
            found = Retained::retain(window);
        }
    }
    found
}

/// Resolve the comparison window after the foreign event loop has initialized
/// AppKit. Its first UI callback runs before it orders the window on screen.
#[doc(hidden)]
pub fn prepare_comparison_window(title: &str, size: (i32, i32)) -> bool {
    assert!(MainThreadMarker::new().is_some(), "AppKit main thread");
    autoreleasepool(|_| unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let windows: Id = msg_send![app, windows];
        let Some(window) = titled_window(windows, title) else {
            eprintln!("expected one measurement window titled {title}");
            return false;
        };
        let Some([x, y]) = measure::comparison_origin(size) else {
            eprintln!("no display fits the comparison window");
            return false;
        };
        let screens: Id = msg_send![class!(NSScreen), screens];
        let first: Id = msg_send![screens, firstObject];
        if first.is_null() {
            return false;
        }
        let main: NSRect = msg_send![first, frame];
        let content = frame(
            x.into(),
            main.origin.y + main.size.height - f64::from(y) - f64::from(size.1),
            size.0.into(),
            size.1.into(),
        );
        let outer: NSRect = msg_send![&*window,frameRectForContentRect:content];
        let _: () = msg_send![&*window,setFrameOrigin:outer.origin];
        COMPARISON.with_borrow_mut(|slot| *slot = Some(objc2::rc::Weak::from_retained(&window)));
        true
    })
}

unsafe fn comparison_window(app: Id) -> Option<Retained<Obj>> {
    COMPARISON.with_borrow(|slot| match slot {
        Some(window) => window.load(),
        None => Retained::retain(msg_send![app, keyWindow]),
    })
}

/// Queue input for this process only, even if another window has focus.
pub(super) fn comparison_wheel(rows: i32) {
    if rows == 0 {
        return;
    }
    assert!(MainThreadMarker::new().is_some(), "AppKit main thread");
    autoreleasepool(|_| unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let Some(window) = comparison_window(app) else {
            return;
        };
        if !measure::on_target(Retained::as_ptr(&window).cast_mut()) {
            return;
        }
        let content: Id = msg_send![&*window, contentView];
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
        if let Some(native) = wheel_event(point, rows) {
            let _: () = msg_send![hit, performSelector:sel!(scrollWheel:), withObject:&*native, afterDelay:0.0_f64];
        }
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
                let expected = model.size();
                let Some((host, placement)) = measure::measured_host(model) else {
                    return;
                };
                let (window, target) = (host.window, host.target);
                prepare_window(host, &placement, false);
                let _: () = msg_send![app,finishLaunching];
                show_window(app, window, target, &placement, None);
                if !measure::full_size(window, expected) {
                    return;
                }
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
                let trace = std::env::var_os("ONBIT_LIST_TRACE");
                TRACE.set(trace.is_some());
                let mut layers=trace.as_deref().is_some_and(|value| value=="layers").then(layers::Layers::default);
                let started = Instant::now();
                loop {
                    pump_gallery(app, 0.05);
                    if let Some(trace) = &mut layers {
                        autoreleasepool(|_| trace.sample(view));
                    }
                    let stop = MEASUREMENT.with(|slot| {
                        slot.borrow().as_ref().is_none_or(|state| {
                            state.done || state.last_tick.elapsed() > Duration::from_secs(3)
                        })
                    });
                    if stop || started.elapsed() > Duration::from_secs(180) {
                        break;
                    }
                }
                TRACE.set(false);
                if let Some(trace) = layers {
                    trace.report();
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

#[test]
fn a_completed_trial_ignores_extra_display_link_and_timer_callbacks() {
    struct Once(bool);
    impl crate::ListProbe for Once {
        fn tick(&mut self) -> Option<i32> {
            assert!(!self.0, "tried to save the same trial twice");
            self.0 = true;
            None
        }
        fn composition(&mut self, _: i64, _: i64) {
            assert!(!self.0, "composition after save");
        }
        fn presented(&mut self, _: i64, _: i64, _: i64) {
            unreachable!();
        }
    }
    let mut measurement = Measurement {
        probe: Box::new(Once(false)),
        done: false,
        last_tick: Instant::now(),
        last_composition: 0,
    };
    assert_eq!(measurement.advance(Some((100, 16))), None);
    assert!(measurement.done);
    let last = measurement.last_tick;
    assert_eq!(measurement.advance(Some((116, 16))), None);
    assert_eq!(measurement.advance(None), None);
    assert_eq!(measurement.last_tick, last);
    assert_eq!(measurement.last_composition, 100);
}

#[test]
fn comparison_input_requires_one_matching_title_and_never_follows_a_dropped_target() {
    autoreleasepool(|_| unsafe {
        // Use objects with AppKit's title selectors. A test worker cannot
        // create NSWindows, which require the application's main thread.
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let name = "Onbit List Comparison";
        let targets: Id = msg_send![class!(NSMutableArray), array];
        let one: Retained<Obj> = msg_send![class!(NSButtonCell), new];
        let other: Retained<Obj> = msg_send![class!(NSButtonCell), new];
        let _: () = msg_send![&*one,setTitle:&*ns(name)];
        let _: () = msg_send![&*other,setTitle:&*ns("Different")];
        let _: () = msg_send![targets,addObject:&*other];
        assert!(titled_window(targets, name).is_none());
        let _: () = msg_send![targets,addObject:&*one];
        let matched = titled_window(targets, name).unwrap();
        assert_eq!(Retained::as_ptr(&matched), Retained::as_ptr(&one));
        let _: () = msg_send![&*other,setTitle:&*ns(name)];
        assert!(titled_window(targets, name).is_none());
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let ephemeral: Retained<Obj> = msg_send![class!(NSObject), new];
        COMPARISON.with_borrow_mut(|slot| *slot = Some(objc2::rc::Weak::from_retained(&ephemeral)));
        assert_eq!(
            Retained::as_ptr(&comparison_window(app).unwrap()),
            Retained::as_ptr(&ephemeral)
        );
        drop(ephemeral);
        assert!(comparison_window(app).is_none());
        COMPARISON.with_borrow_mut(|slot| *slot = None);
    });
}

#[test]
fn local_wheel_targets_the_window_center_with_pixel_deltas() {
    autoreleasepool(|_| unsafe {
        // Derive the primary height in the same coordinate space as the event
        // without consulting the main-thread-only application window.
        let event = local_wheel(NSPoint::new(0., 0.), 1, 0.).unwrap();
        let origin: NSPoint = msg_send![&*event, locationInWindow];
        let point = NSPoint::new(400., 300.);
        for rows in [1, -1, 6, -6] {
            let event = local_wheel(point, rows, origin.y).unwrap();
            let actual: NSPoint = msg_send![&*event, locationInWindow];
            let delta: f64 = msg_send![&*event, scrollingDeltaY];
            let precise: bool = msg_send![&*event, hasPreciseScrollingDeltas];
            assert_eq!(actual, point);
            assert!(precise);
            assert_eq!(delta, f64::from(-48 * rows));
        }
    });
}
