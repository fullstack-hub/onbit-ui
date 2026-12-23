use super::*;

/// A button whose label may be cut, or which shows an icon only, names itself.
pub(super) fn named_by_tooltip(item: &Item) -> bool {
    item.text.trim().is_empty()
        || item
            .text
            .chars()
            .map(|c| if c.is_ascii() { 9 } else { 16 })
            .sum::<i32>()
            + 28
            > item.rect[2]
}

/// Set the application's tooltips on the views of the mounted items. Buttons
/// without one keep their own.
pub(super) unsafe fn sync(ui: &Ui, old: &Ui, views: &[Id]) {
    if ui.tooltips.is_empty() && old.tooltips.is_empty() {
        return;
    }
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        let explicit = if item.action.is_empty() {
            ui.item_tooltip(index)
        } else {
            ui.control_tooltip(index)
        };
        let name = ui.accessible_name(index);
        let automatic = matches!(item.kind, Kind::Btn(_)) && named_by_tooltip(item);
        let wanted = explicit.or(automatic.then_some(name));
        let text = wanted.map(ns);
        let text = text.as_deref().map_or(null_mut(), |text| {
            std::ptr::from_ref(text).cast_mut().cast::<Obj>()
        });
        let _: () = msg_send![view,setToolTip:text];
        // Pickers describe their role there.
        if ui.picker_part(index).is_none() {
            // AppKit reads the tooltip as help. Do not repeat the name.
            let help = (explicit == Some(name)).then(|| ns(""));
            let help = help.as_deref().map_or(null_mut(), |text| {
                std::ptr::from_ref(text).cast_mut().cast::<Obj>()
            });
            let _: () = msg_send![view,setAccessibilityHelp:help];
        }
    }
}

#[test]
fn tooltips_are_set_cleared_and_leave_automatic_names() {
    use onbit_core::{Button, Style};
    let mut old = Ui::default();
    let r = [0, 0, 200, 30];
    old.button(r, "", Action::none().id("add"), Button::Plain);
    old.text(r, "Total", Style::Body);
    old.label_action("add", "Add");
    let mut ui = old.clone();
    ui.tooltips.insert(0, "Add a file".into());
    ui.tooltips.insert(1, "Sum of all rows".into());
    unsafe {
        let views = [
            make(class!(NSButton), frame(0., 0., 200., 30.)),
            make(class!(NSTextField), frame(0., 0., 200., 30.)),
        ];
        let tip = |view: Id| {
            let tip: *const NSString = msg_send![view, toolTip];
            tip.as_ref().map(ToString::to_string)
        };
        sync(&ui, &old, &views);
        assert_eq!(tip(views[0]).as_deref(), Some("Add a file"));
        assert_eq!(tip(views[1]).as_deref(), Some("Sum of all rows"));
        sync(&old, &ui, &views);
        assert_eq!(tip(views[0]).as_deref(), Some("Add"));
        assert_eq!(tip(views[1]), None);
    }
}
