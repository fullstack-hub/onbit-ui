//! A quit that the application holds until it has finished its work.
use super::*;
use std::cell::Cell;
use std::time::Duration;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Running,
    Held,
    Ended,
}

thread_local! {
    static STATE: Cell<State> = const { Cell::new(State::Running) };
}

/// The `NSApplicationTerminateReply` for a request to quit.
pub(super) fn requested(target: &Target, hold: impl FnOnce() -> Option<Duration>) -> usize {
    const NOW: usize = 1;
    const LATER: usize = 2;
    match STATE.get() {
        State::Ended => NOW,
        State::Held => LATER,
        State::Running => match hold() {
            Some(limit) => {
                STATE.set(State::Held);
                unsafe { later(target, sel!(onbitQuitLimit:), limit) };
                LATER
            }
            None => NOW,
        },
    }
}

/// Send `selector` after `delay`, also while AppKit waits for the reply. A
/// timer fires even if the quit came from the main queue, which then stands
/// still.
unsafe fn later(target: &Obj, selector: Sel, delay: Duration) {
    let modes: Id = msg_send![class!(NSArray), arrayWithObject: &*ns("kCFRunLoopCommonModes")];
    let _: () = msg_send![
        target,
        performSelector: selector,
        withObject: null_mut::<Obj>(),
        afterDelay: delay.as_secs_f64(),
        inModes: modes
    ];
}

/// The root window closed, which ends the application.
pub(super) unsafe fn root_closed(app: Id, target: &Obj) {
    if STATE.get() == State::Held {
        end();
    } else {
        STATE.set(State::Ended);
        let _: () = msg_send![app, terminate: target];
    }
}

/// Let a held quit go on.
pub(super) unsafe fn end() {
    if STATE.replace(State::Ended) == State::Held {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, replyToApplicationShouldTerminate: true];
    }
}
