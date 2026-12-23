//! Whether the current window has its input method off for raw keys. See
//! [`Ui::raw_keyboard`](onbit_core::Ui::raw_keyboard). Backends switch outside
//! a render, because the input method can call back while they do.
use std::cell::Cell;

const APPLIED: crate::windows_state::Field<Cell<bool>> =
    crate::windows_state::Field::new(|state| &state.raw_keyboard);

pub(crate) fn applied() -> bool {
    APPLIED.with(Cell::get)
}

/// Record what the view asks for. The new value when it is another one.
pub(crate) fn change(wanted: bool) -> Option<bool> {
    (APPLIED.with(|applied| applied.replace(wanted)) != wanted).then_some(wanted)
}
