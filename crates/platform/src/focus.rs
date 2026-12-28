//! Focus requests. Backends take them after a render and apply them from the
//! event loop, where committing composed text can reach the application.
use onbit_core::{Application, FocusRequest, Ui};
use std::cell::RefCell;

/// Room around a revealed control, for its focus ring.
const MARGIN: i32 = 8;

#[derive(Default)]
pub(crate) struct Pending(RefCell<Option<FocusRequest>>);

const PENDING: crate::windows_state::Field<Pending> =
    crate::windows_state::Field::new(|state| &state.focus);

/// Keep the last request. True when the caller must schedule [`take`].
pub(crate) fn collect(model: &mut dyn Application) -> bool {
    let mut last = None;
    while let Some(request) = model.take_focus_request() {
        last = Some(request);
    }
    if crate::frame::popup().is_some_and(|popup| !popup.focusable) {
        return false;
    }
    last.is_some_and(|request| PENDING.with(|p| p.0.replace(Some(request)).is_none()))
}

/// Replace the pending request. The caller applies it.
pub(crate) fn push(request: FocusRequest) {
    PENDING.with(|p| p.0.replace(Some(request)));
}

pub(crate) fn take() -> Option<FocusRequest> {
    PENDING.with(|p| p.0.take())
}

/// A scroll area and the offset that shows a control in it.
pub(crate) type Reveal = Option<(usize, [f64; 2])>;

/// The item for a request and what to scroll first.
pub(crate) fn resolve(ui: &Ui, request: &FocusRequest) -> Option<(usize, Reveal)> {
    let item = ui.focus_target(&request.action)?;
    let scroll = ui.scroll_of(item).and_then(|index| {
        let area = &ui.scrolls[index];
        let [x, y, w, h] = area.relative(ui.items[item].rect);
        let offset = area.reveal([x - MARGIN, y - MARGIN, w + 2 * MARGIN, h + 2 * MARGIN]);
        (offset != area.offset).then_some((index, offset))
    });
    Some((item, scroll))
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, Button, ScrollAxes};

    #[test]
    fn a_request_reveals_its_control_and_unknown_keys_are_dropped() {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 200, 100],
            "list",
            ScrollAxes::Vertical,
            [200, 400],
            |ui, _| {
                ui.button(
                    [0, 300, 200, 30],
                    "Far",
                    Action::none().id("far"),
                    Button::Row,
                );
            },
        );
        let found = resolve(&ui, &FocusRequest::new("far"));
        assert_eq!(found, Some((0, Some((0, [0., 238.])))));
        assert_eq!(resolve(&ui, &FocusRequest::new("none")), None);
    }
}
