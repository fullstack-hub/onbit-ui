//! Display link, motion setting and visibility of one AppKit window.
use super::*;
use std::{ffi::c_void, time::Instant};

pub(crate) type Frames = crate::frames::Slot<Ticker, Watcher>;
const FRAMES: Field<RefCell<Frames>> = Field::new(|state| &state.frames);

unsafe extern "C" {
    static NSRunLoopCommonModes: &'static NSString;
}

define_class!(
    #[unsafe(super=NSObject)]
    #[thread_kind=MainThreadOnly]
    #[ivars = WindowId]
    struct FrameTarget;
    impl FrameTarget {
        #[unsafe(method(frame:))]
        fn frame(&self, _link: &Obj) {
            in_window(*self.ivars(), || autoreleasepool(|_| unsafe { tick() }));
        }
        #[unsafe(method(motionChanged:))]
        fn motion_changed(&self, _note: &Obj) {
            post(*self.ivars(), motion);
        }
    }
);

unsafe fn target() -> Retained<FrameTarget> {
    let id = WINDOWS.with(Windows::current);
    let this =
        FrameTarget::alloc(MainThreadMarker::new().expect("AppKit main thread")).set_ivars(id);
    msg_send![super(this), init]
}

/// A `CADisplayLink`, or a 60 Hz `NSTimer` before macOS 14.
pub(crate) struct Ticker(Retained<Obj>);
impl Drop for Ticker {
    fn drop(&mut self) {
        // Both release their target and leave the run loop.
        unsafe {
            let _: () = msg_send![&*self.0, invalidate];
        }
    }
}

unsafe fn ticker(window: Id) -> Option<Ticker> {
    let target = target();
    let view: Id = msg_send![window, contentView];
    if view.is_null() {
        return None;
    }
    let run_loop: Id = msg_send![class!(NSRunLoop), mainRunLoop];
    let linked: bool = msg_send![view,respondsToSelector:sel!(displayLinkWithTarget:selector:)];
    let source: Retained<Obj> = if linked {
        let link: Option<Retained<Obj>> =
            msg_send![view,displayLinkWithTarget:&*target,selector:sel!(frame:)];
        let link = link?;
        let _: () = msg_send![&*link,addToRunLoop:run_loop,forMode:NSRunLoopCommonModes];
        link
    } else {
        let timer: Retained<Obj> = msg_send![class!(NSTimer),timerWithTimeInterval:1.0_f64 / 60.0,target:&*target,selector:sel!(frame:),userInfo:null_mut::<Obj>(),repeats:true];
        let _: () = msg_send![run_loop,addTimer:&*timer,forMode:NSRunLoopCommonModes];
        timer
    };
    Some(Ticker(source))
}

pub(crate) struct Watcher(Retained<FrameTarget>);
impl Drop for Watcher {
    fn drop(&mut self) {
        unsafe {
            let workspace: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
            let center: Id = msg_send![workspace, notificationCenter];
            let _: () = msg_send![center,removeObserver:&*self.0];
        }
    }
}

pub(super) unsafe fn reduced_motion() -> bool {
    let workspace: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
    msg_send![workspace, accessibilityDisplayShouldReduceMotion]
}

/// Observe the motion setting for the current window.
pub(super) fn watch() {
    unsafe {
        let target = target();
        let workspace: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
        let center: Id = msg_send![workspace, notificationCenter];
        let name =
            NSString::from_str("NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification");
        let _: () = msg_send![center,addObserver:&*target,selector:sel!(motionChanged:),name:&*name,object:null_mut::<Obj>()];
        FRAMES.with(|frames| {
            let mut frames = frames.borrow_mut();
            frames.motion(reduced_motion());
            frames.watcher = Some(Watcher(target));
        });
    }
}

/// Start or stop the tick to match the application and the window.
pub(super) unsafe fn sync(host: &Host) {
    let wanted = host.app.wants_animation_frames();
    let window = host.window;
    let shown = wanted && events::shown(window);
    FRAMES.with(|frames| {
        frames.borrow_mut().sync(
            wanted,
            shown,
            || unsafe { reduced_motion() },
            || unsafe { ticker(window) },
        )
    });
}

/// Whether the 100 ms step timer may be scheduled for this window.
pub(super) unsafe fn can_step(window: Id) -> bool {
    let shown = events::shown(window);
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
        let wanted = host.app.wants_animation_frames();
        let shown = events::shown(host.window);
        let frame = FRAMES.with(|frames| {
            frames
                .borrow_mut()
                .begin(Instant::now(), wanted, shown, reduced_motion())
        });
        let Some(frame) = frame else {
            sync(host);
            return;
        };
        host.commit_fields();
        if host.app.animation_frame(frame) {
            host.render();
        } else {
            sync(host);
        }
        FRAMES.with(|frames| frames.borrow_mut().end());
    });
    events::sync_text_input();
}

/// The window was shown, hidden, minimized or restored. Delivered later,
/// because AppKit reports these from inside other calls.
pub(super) fn visibility() {
    post(WINDOWS.with(Windows::current), shown_changed);
}

fn post(id: WindowId, callback: extern "C" fn(*mut c_void)) {
    events::schedule(id.0 as *mut c_void, callback, false);
}

/// Run `f` with the host, or try again while it is busy.
fn with_host(data: *mut c_void, retry: extern "C" fn(*mut c_void), f: unsafe fn(&mut Host)) {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                events::schedule(data, retry, true);
                return;
            };
            if let Some(host) = slot.as_mut() {
                autoreleasepool(|_| unsafe { f(host) });
            }
        })
    });
}

extern "C" fn shown_changed(data: *mut c_void) {
    with_host(data, shown_changed, |host| unsafe {
        let shown = events::shown(host.window);
        let changed = FRAMES.with(|frames| frames.borrow_mut().visibility(shown));
        sync(host);
        super::items::animate_progress(host);
        if !changed {
            return;
        }
        if !shown {
            cancel_step(host);
        } else if host.clock.active() || host.app.animating() {
            host.schedule_step();
        }
    });
}

extern "C" fn motion(data: *mut c_void) {
    with_host(data, motion, |host| unsafe {
        let reduced = reduced_motion();
        if FRAMES.with(|frames| frames.borrow_mut().motion(reduced)) {
            host.app.set_reduced_motion(reduced);
            host.render();
        }
    });
}

unsafe fn cancel_step(host: &mut Host) {
    if std::mem::take(&mut host.scheduled) {
        let _: () = msg_send![class!(NSObject),cancelPreviousPerformRequestsWithTarget:host.target,selector:sel!(animationStep:),object:host.target];
    }
}

/// Release the tick, the observer and the step timer of a closing window.
pub(super) fn close(host: Option<&mut Host>) {
    if let Some(host) = host {
        unsafe { cancel_step(host) };
    }
    FRAMES.with(|frames| frames.borrow_mut().close());
}
