//! Window size limits as last read from the model. Backends apply them from the
//! event loop, where the resulting size events can reach the application.
use onbit_core::{Application, WindowLimits};
use std::cell::Cell;

/// `None` for popups and for windows that do not observe window events.
#[derive(Default)]
pub(crate) struct Stored(Cell<Option<WindowLimits>>);

const STORED: crate::windows_state::Field<Stored> =
    crate::windows_state::Field::new(|state| &state.limits);

/// Read the model. True when the limits changed.
pub(crate) fn read(model: &dyn Application) -> bool {
    let next = (crate::frame::popup().is_none() && model.observes_window_events())
        .then(|| model.window_limits());
    STORED.with(|stored| stored.0.replace(next) != next)
}

pub(crate) fn current() -> Option<WindowLimits> {
    STORED.with(|stored| stored.0.get())
}

/// A requested content size, raised to the minimum in the same units as
/// `scale` times logical units.
pub(crate) fn raise([x, y, w, h]: [i32; 4], scale: f64) -> [i32; 4] {
    let (a, b) = current()
        .and_then(|limits| limits.min_size)
        .unwrap_or((0, 0));
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    [x, y, w.max(px(a)), h.max(px(b))]
}
