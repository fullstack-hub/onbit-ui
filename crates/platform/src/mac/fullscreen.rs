use super::*;
use std::ffi::c_void;

#[derive(Default)]
pub(super) struct Transition {
    mode: WindowMode,
    pending: Option<WindowMode>,
    active: bool,
}

impl Transition {
    fn start_pending(&mut self) -> bool {
        if self.active {
            return false;
        }
        self.active = self.pending.take().is_some_and(|mode| mode != self.mode);
        self.active
    }

    fn finish(&mut self, mode: Option<WindowMode>) -> Option<WindowMode> {
        self.active = false;
        mode.filter(|&mode| std::mem::replace(&mut self.mode, mode) != mode)
    }
}

const TRANSITION: Field<RefCell<Transition>> = Field::new(|state| &state.transition);

pub(super) fn request(mode: WindowMode) {
    TRANSITION.with(|state| state.borrow_mut().pending = Some(mode));
    schedule_pending();
}

pub(super) fn schedule_pending() {
    let ready = TRANSITION.with(|state| {
        let state = state.borrow();
        state.pending.is_some() && !state.active
    });
    if ready {
        events::schedule(
            WINDOWS.with(Windows::current).0 as *mut c_void,
            apply,
            false,
        );
    }
}

extern "C" fn apply(data: *mut c_void) {
    in_window(WindowId(data as usize), || apply_window(data));
}

fn apply_window(data: *mut c_void) {
    let window = match HOST.with(|slot| {
        let slot = slot.try_borrow()?;
        Ok::<_, std::cell::BorrowError>(slot.as_ref().map(|host| host.window))
    }) {
        Ok(Some(window)) => window,
        Ok(None) => return,
        Err(_) => {
            events::schedule(data, apply, true);
            return;
        }
    };
    unsafe {
        let visible: bool = msg_send![window, isVisible];
        let minimized: bool = msg_send![window, isMiniaturized];
        if visible && !minimized && TRANSITION.with(|state| state.borrow_mut().start_pending()) {
            const FULLSCREEN_PRIMARY: usize = 1 << 7;
            // A window that cannot be resized would not fill the display.
            let mask: usize = msg_send![window, styleMask];
            if crate::limits::current().is_some_and(|limits| !limits.resizable) {
                let _: () = msg_send![window, setStyleMask:mask | (1 << 3)];
            }
            let behavior: usize = msg_send![window, collectionBehavior];
            let _: () = msg_send![window, setCollectionBehavior:behavior | FULLSCREEN_PRIMARY];
            let _: () = msg_send![window, toggleFullScreen:null_mut::<Obj>()];
        }
    }
}

pub(super) fn begin() {
    TRANSITION.with(|state| state.borrow_mut().active = true);
}

pub(super) fn finish(mode: Option<WindowMode>) {
    if let Some(mode) = TRANSITION.with(|state| state.borrow_mut().finish(mode)) {
        events::emit(WindowEvent::ModeChanged(mode), true);
    }
    chrome::refresh_title();
    limits::schedule();
    schedule_pending();
}

#[test]
fn uses_latest_request_after_native_transition() {
    let mut transition = Transition {
        pending: Some(WindowMode::Fullscreen),
        ..Transition::default()
    };
    assert!(transition.start_pending());
    transition.pending = Some(WindowMode::Windowed);
    assert!(!transition.start_pending());
    assert_eq!(
        transition.finish(Some(WindowMode::Fullscreen)),
        Some(WindowMode::Fullscreen)
    );
    assert!(transition.start_pending());
    assert_eq!(
        transition.finish(Some(WindowMode::Windowed)),
        Some(WindowMode::Windowed)
    );
    transition.pending = Some(WindowMode::Windowed);
    assert!(!transition.start_pending());
}

#[test]
fn can_retry_after_native_failure() {
    let mut transition = Transition {
        pending: Some(WindowMode::Fullscreen),
        ..Transition::default()
    };
    assert!(transition.start_pending());
    assert_eq!(transition.finish(None), None);
    assert_eq!(transition.mode, WindowMode::Windowed);
    transition.pending = Some(WindowMode::Fullscreen);
    assert!(transition.start_pending());
}

pub(super) fn busy() -> bool {
    TRANSITION.with(|s| {
        let s = s.borrow();
        s.active || s.mode == WindowMode::Fullscreen
    })
}
