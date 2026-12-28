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
