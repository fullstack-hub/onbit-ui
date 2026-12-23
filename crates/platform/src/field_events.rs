//! Which declared field has the focus. Backends look from the event loop, so
//! that a focus passing through several views reports only where it stops.
use onbit_core::{Application, Ui};
use std::cell::RefCell;

#[derive(Default)]
pub(crate) struct Focused(RefCell<Option<String>>);

const FOCUSED: crate::windows_state::Field<Focused> =
    crate::windows_state::Field::new(|state| &state.field_focus);

/// After every render. A field that left the view loses the focus silently.
/// True when the backend should look at the focus.
pub(crate) fn rendered(ui: &Ui) -> bool {
    FOCUSED.with(|focused| {
        let mut focused = focused.0.borrow_mut();
        if focused
            .as_ref()
            .is_some_and(|key| !ui.reports_field_events(key))
        {
            *focused = None;
        }
    });
    !ui.event_fields.is_empty()
}

/// Record the declared field that has the focus now. The result is what to
/// report: the loss first.
pub(crate) fn moved(now: Option<&str>) -> Vec<(String, bool)> {
    FOCUSED.with(|focused| {
        let mut focused = focused.0.borrow_mut();
        if focused.as_deref() == now {
            return Vec::new();
        }
        let lost = std::mem::replace(&mut *focused, now.map(str::to_owned));
        let lost = lost.map(|key| (key, false));
        lost.into_iter()
            .chain(now.map(|key| (key.to_owned(), true)))
            .collect()
    })
}

pub(crate) fn report(model: &mut dyn Application, changes: &[(String, bool)]) {
    for (key, focused) in changes {
        model.field_focus_changed(key, *focused);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::WINDOWS;

    #[test]
    fn changes_report_once_and_a_removed_field_reports_nothing() {
        let window = WINDOWS.with(|windows| windows.insert());
        WINDOWS.with(|windows| {
            windows.scope(window, || {
                let pair = |key: &str, on| (key.to_owned(), on);
                let mut ui = Ui::default();
                assert!(!rendered(&ui));
                ui.field_events("a");
                ui.field_events("b");
                assert!(rendered(&ui));
                assert_eq!(moved(Some("a")), [pair("a", true)]);
                assert!(moved(Some("a")).is_empty());
                assert_eq!(moved(Some("b")), [pair("a", false), pair("b", true)]);
                assert_eq!(moved(None), [pair("b", false)]);
                moved(Some("a"));
                rendered(&Ui::default());
                assert!(moved(None).is_empty());
            })
        });
        WINDOWS.with(|windows| windows.remove(window));
    }
}
