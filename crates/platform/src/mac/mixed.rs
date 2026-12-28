//! Check boxes that are partly on, in AppKit's mixed state, which also reports
//! it to assistive technology.
use super::*;

const MIXED: isize = -1;

/// Also after reuse, since a button keeps the state of an earlier render. The
/// third state is allowed only while it shows, or a click would cycle into it.
pub(super) unsafe fn sync(ui: &Ui, views: &[Id]) {
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        let Kind::Check(on) = item.kind else {
            continue;
        };
        let mixed = ui.is_mixed(index);
        let allowed: bool = msg_send![view, allowsMixedState];
        if allowed != mixed {
            let _: () = msg_send![view, setAllowsMixedState: mixed];
        }
        let wanted = if mixed { MIXED } else { isize::from(on) };
        let state: isize = msg_send![view, state];
        if state != wanted {
            let _: () = msg_send![view, setState: wanted];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::rc::autoreleasepool;

    #[test]
    fn a_mixed_box_uses_the_mixed_state_and_leaves_it() {
        autoreleasepool(|_| unsafe {
            let view = make(class!(NSButton), frame(0., 0., 80., 30.));
            // NSButtonTypeSwitch
            let _: () = msg_send![view, setButtonType: 3_usize];
            let mut ui = Ui::default();
            ui.check([0, 0, 80, 30], "All", Action::none(), true);
            let shown = |ui: &Ui| -> (isize, bool) {
                sync(ui, &[view]);
                (msg_send![view, state], msg_send![view, allowsMixedState])
            };
            assert_eq!(shown(&ui), (1, false));
            ui.mixed.insert(0);
            assert_eq!(shown(&ui), (MIXED, true));
            let cell: Id = msg_send![view, cell];
            let value: Id = msg_send![cell, accessibilityValue];
            let value: isize = msg_send![value, integerValue];
            assert_eq!(value, 2, "the accessibility value of a mixed box");
            ui.mixed.clear();
            assert_eq!(shown(&ui), (1, false));
        });
    }
}
