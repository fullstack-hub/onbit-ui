use super::*;

/// The registration domain lives only for this process.
pub(super) unsafe fn register_delay() {
    let defaults: Id = msg_send![class!(NSUserDefaults), standardUserDefaults];
    let delay: Id = msg_send![class!(NSNumber), numberWithUnsignedInt:crate::TOOLTIP_DELAY_MS];
    let values: Id = msg_send![class!(NSDictionary), dictionaryWithObject:delay, forKey:&*ns("NSInitialToolTipDelay")];
    let _: () = msg_send![defaults, registerDefaults:values];
}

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
        if ui.items != old.items {
            close_covered(ui, views);
        }
        return;
    }
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        let explicit = if item.action.is_empty() {
            ui.item_tooltip(index)
        } else {
            ui.control_tooltip(index)
        };
        let name = || ui.accessible_name(index);
        let automatic = matches!(item.kind, Kind::Btn(_)) && named_by_tooltip(item);
        let wanted = explicit
            .or_else(|| automatic.then(name))
            .filter(|_| !ui.is_covered(index));
        let text = wanted.map(ns);
        let text = text.as_deref().map_or(null_mut(), |text| {
            std::ptr::from_ref(text).cast_mut().cast::<Obj>()
        });
        let _: () = msg_send![view,setToolTip:text];
        // Pickers describe their role there.
        if ui.picker_part(index).is_none() {
            // AppKit reads the tooltip as help. Do not repeat the name.
            let help = explicit.filter(|text| *text == name()).map(|_| ns(""));
            let help = help.as_deref().map_or(null_mut(), |text| {
                std::ptr::from_ref(text).cast_mut().cast::<Obj>()
            });
            let _: () = msg_send![view,setAccessibilityHelp:help];
        }
    }
}

/// The tooltips that buttons with a shortened or missing label have on their
/// own. Without the text, AppKit closes a tooltip that is open.
unsafe fn close_covered(ui: &Ui, views: &[Id]) {
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        if !matches!(item.kind, Kind::Btn(_)) || !named_by_tooltip(item) {
            continue;
        }
        let shown: Id = msg_send![view, toolTip];
        if ui.is_covered(index) != shown.is_null() {
            let name = ns(ui.accessible_name(index));
            let text = if shown.is_null() {
                std::ptr::from_ref(&*name).cast_mut().cast::<Obj>()
            } else {
                null_mut()
            };
            let _: () = msg_send![view, setToolTip: text];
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

#[test]
fn tooltip_delay_is_registered_in_process() {
    unsafe {
        register_delay();
        let defaults: Id = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let registration: Id =
            msg_send![defaults, volatileDomainForName:&*ns("NSRegistrationDomain")];
        let value: Id = msg_send![registration, objectForKey:&*ns("NSInitialToolTipDelay")];
        assert!(!value.is_null());
        let ms: u32 = msg_send![value, unsignedIntValue];
        assert!((1..=100).contains(&ms));
    }
}
