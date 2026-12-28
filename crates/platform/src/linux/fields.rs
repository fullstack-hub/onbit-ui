//! Text typed into a field reaches the model with the next action. A render
//! can come first, for example when the window moves, so a control takes the
//! model's value only when the application replaced it.
use super::*;

/// The model's value as the control last showed or committed it.
const SEEN: &CStr = c"onbit-field-value";

unsafe extern "C" fn free(data: Ptr) {
    drop(Box::from_raw(data.cast::<String>()));
}

pub(super) unsafe fn seen(widget: Ptr, value: &str) {
    let data = Box::into_raw(Box::new(value.to_owned()));
    g_object_set_data_full(widget, SEEN.as_ptr(), data.cast(), free);
}

/// True when `value` is new to the control, which should then display it.
pub(super) unsafe fn replaced(widget: Ptr, value: &str) -> bool {
    let data = g_object_get_data(widget, SEEN.as_ptr()).cast::<String>();
    let new = data.as_ref().is_none_or(|seen| seen != value);
    if new {
        seen(widget, value);
    }
    new
}
