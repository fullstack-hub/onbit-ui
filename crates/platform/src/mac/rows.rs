//! A row list is an accessibility list around its rows. The names of the rows
//! say their place, the count and the selection.
use super::*;
use onbit_core::Gesture;

pub(super) unsafe fn announce(ui: &Ui, areas: &[scroll::Area]) {
    for (area, native) in ui.scrolls.iter().zip(areas) {
        for gesture in &ui.gestures[area.gestures.clone()] {
            let Gesture::Rows { label, .. } = gesture else {
                continue;
            };
            let _: () = msg_send![native.document,setAccessibilityElement:true];
            let _: () = msg_send![native.document,setAccessibilityRole:&*ns("AXList")];
            let _: () = msg_send![native.document,setAccessibilityLabel:&*ns(label)];
        }
    }
}

pub(super) unsafe fn recycle(
    ui: &Ui,
    old: &Ui,
    slots: &mut [Option<usize>],
    views: &[Id],
    window: Id,
) {
    let focus = std::cell::LazyCell::new(|| -> Id { msg_send![window, firstResponder] });
    crate::row_slots::recycle(ui, old, slots, |index| {
        let view = views[index];
        view == *focus || msg_send![view, isHighlighted] || msg_send![view, isAccessibilityFocused]
    });
}

pub(super) unsafe fn rebind(view: Id, ui: &Ui, i: usize) {
    let name = ns(ui.accessible_name(i));
    let _: () = msg_send![view,setAccessibilityIdentifier:&*ns(&ui.items[i].action)];
    let _: () = msg_send![view,setAccessibilityTitle:&*name];
    let _: () = msg_send![view,setAccessibilityLabel:&*name];
}
