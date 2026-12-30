use super::*;

/// The registration domain lives only for this process.
pub(super) unsafe fn register_delay() {
    let defaults: Id = msg_send![class!(NSUserDefaults), standardUserDefaults];
    let delay: Id = msg_send![class!(NSNumber), numberWithUnsignedInt:crate::TOOLTIP_DELAY_MS];
    let values: Id = msg_send![class!(NSDictionary), dictionaryWithObject:delay, forKey:&*ns("NSInitialToolTipDelay")];
    let _: () = msg_send![defaults, registerDefaults:values];
}

fn contains([x, y, w, h]: [i32; 4], [a, b, c, d]: [i32; 4]) -> bool {
    x <= a
        && y <= b
        && x.saturating_add(w) >= a.saturating_add(c)
        && y.saturating_add(h) >= b.saturating_add(d)
}

fn named_by_tooltip(ui: &Ui, index: usize, (w, h): (i32, i32)) -> bool {
    let item = &ui.items[index];
    if !matches!(item.kind, Kind::Btn(_)) {
        return false;
    }
    let area = ui.scroll_of(index);
    if area.is_none() && contains(item.rect, [0, 0, w, h]) {
        return false;
    }
    if !item.text.trim().is_empty() {
        // The native title may be truncated.
        return item
            .text
            .chars()
            .map(|c| if c.is_ascii() { 9 } else { 16 })
            .sum::<i32>()
            + 28
            > item.rect[2];
    }
    // An empty native title can have a separate label drawn over it.
    !(index + 1..ui.items.len()).any(|i| {
        let label = &ui.items[i];
        matches!(label.kind, Kind::Text(_))
            && contains(item.rect, label.rect)
            && !label.text.trim().is_empty()
            && ui.scroll_of(i) == area
            && ui.item_opacity(i) > 0.
            && !ui.is_covered(i)
    })
}

/// AppKit replaces the tracking region even when setting the same tooltip.
/// Compare the view itself since it may have moved to a different slot.
unsafe fn set_tip(view: Id, wanted: Option<&str>) {
    let shown: Id = msg_send![view, toolTip];
    if let Some(text) = wanted {
        let text = ns(text);
        if shown.is_null() || !msg_send![shown, isEqualToString: &*text] {
            let _: () = msg_send![view, setToolTip: &*text];
        }
    } else if !shown.is_null() {
        let _: () = msg_send![view, setToolTip: null_mut::<Obj>()];
    }
}

fn explicit(ui: &Ui, index: usize) -> Option<&str> {
    if ui.items[index].action.is_empty() {
        ui.item_tooltip(index)
    } else {
        ui.control_tooltip(index)
    }
}

/// Resolve tooltips after all labels and their visibility are known.
pub(super) unsafe fn sync(ui: &Ui, old: &Ui, views: &[Id], previous: &[Id], size: (i32, i32)) {
    if ui.tooltips.is_empty() && old.tooltips.is_empty() {
        close_covered(ui, views, size);
        return;
    }
    for (index, &view) in views.iter().take(ui.items.len()).enumerate() {
        let tip = explicit(ui, index);
        // Other views need no AppKit writes when one explicit tooltip
        // changes. Moved views must still discard their old help.
        let stable = previous.get(index) == Some(&view)
            && old.picker_part(index).is_none()
            && old.item_description(index) == ui.item_description(index)
            && explicit(old, index) == tip;
        if stable && tip.is_none() && !matches!(ui.items[index].kind, Kind::Btn(_)) {
            continue;
        }
        let name = || ui.accessible_name(index);
        let wanted = tip
            .or_else(|| named_by_tooltip(ui, index, size).then(name))
            .filter(|_| !ui.is_covered(index));
        set_tip(view, wanted);
        // Pickers describe their role there.
        if ui.picker_part(index).is_none() && (!stable || old.accessible_name(index) != name()) {
            // AppKit reads the tooltip as help. Do not repeat the name.
            let help = tip.filter(|text| *text == name()).map(|_| ns(""));
            let help = help.as_deref().map_or(null_mut(), |text| {
                std::ptr::from_ref(text).cast_mut().cast::<Obj>()
            });
            let _: () = msg_send![view,setAccessibilityHelp:help];
        }
    }
}

/// Reused buttons can gain or lose a label without changing their title.
/// Avoid resetting unchanged tracking regions while a tooltip is open.
unsafe fn close_covered(ui: &Ui, views: &[Id], size: (i32, i32)) {
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        if !matches!(item.kind, Kind::Btn(_)) {
            continue;
        }
        let wanted = (named_by_tooltip(ui, index, size) && !ui.is_covered(index))
            .then(|| ui.accessible_name(index));
        set_tip(view, wanted);
    }
}

#[test]
fn tooltips_are_set_cleared_and_leave_automatic_names() {
    use onbit_core::{Button, Style};
    let mut old = Ui::default();
    let r = [0, 0, 200, 30];
    old.button(r, "", Action::none().id("add"), Button::Plain);
    old.text([200, 0, 90, 30], "Total", Style::Body);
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
        sync(&ui, &old, &views, &[], (300, 100));
        assert_eq!(tip(views[0]).as_deref(), Some("Add a file"));
        assert_eq!(tip(views[1]).as_deref(), Some("Sum of all rows"));
        sync(&ui, &ui, &views, &views, (300, 100));
        assert_eq!(tip(views[1]).as_deref(), Some("Sum of all rows"));
        let mut changed = ui.clone();
        changed.tooltips.remove(&1);
        sync(&changed, &ui, &views, &views, (300, 100));
        assert_eq!(tip(views[1]), None);
        assert_eq!(tip(views[0]).as_deref(), Some("Add a file"));
        sync(&old, &changed, &views, &views, (300, 100));
        assert_eq!(tip(views[0]).as_deref(), Some("Add"));
        assert_eq!(tip(views[1]), None);

        // The same button can acquire or lose a separate label.
        let mut labeled = old.clone();
        labeled.items[1].rect = [8, 4, 100, 20];
        sync(&labeled, &old, &views, &[], (300, 100));
        assert_eq!(tip(views[0]), None);
        assert_eq!(labeled.accessible_name(0), "Add");
        let mut custom = Ui::default();
        custom.tooltip("Add a file", |ui| {
            ui.button(r, "", Action::none().id("add"), Button::Plain);
            ui.text([8, 4, 100, 20], "Add", Style::Body);
        });
        sync(&custom, &labeled, &views, &[], (300, 100));
        assert_eq!(tip(views[0]).as_deref(), Some("Add a file"));
        sync(&labeled, &custom, &views, &[], (300, 100));
        assert_eq!(tip(views[0]), None);

        let mut icon = labeled.clone();
        icon.opacities.insert(1, 0.);
        icon.icon([4, 4, 22, 22], onbit_core::Icon::Close, Style::Secondary);
        let views = [
            views[0],
            views[1],
            make(class!(NSView), frame(4., 4., 22., 22.)),
        ];
        sync(&icon, &labeled, &views, &[], (300, 100));
        assert_eq!(tip(views[0]).as_deref(), Some("Add"));

        // A resize alone can turn a button into a full-window backdrop.
        sync(&icon, &icon, &views, &[], (200, 30));
        assert_eq!(tip(views[0]), None);
        let mut explicit = icon.clone();
        explicit.tooltips.insert(0, "Dismiss".into());
        sync(&explicit, &icon, &views, &[], (200, 30));
        assert_eq!(tip(views[0]).as_deref(), Some("Dismiss"));
    }
}

#[test]
fn only_visible_labels_in_the_same_area_suppress_icon_help() {
    let mut ui = Ui::default();
    let r = [0, 0, 80, 30];
    ui.button(r, "", Action::none().id("file"), Button::Plain);
    ui.icon([4, 4, 22, 22], Icon::Close, Style::Body);
    ui.text(r, "  ", Style::Body);
    ui.scroll_area(r, "other", ScrollAxes::Vertical, [80, 100], |ui, _| {
        ui.text(r, "Other", Style::Body);
    });
    assert!(named_by_tooltip(&ui, 0, (400, 300)));
    ui.text(r, "File", Style::Body);
    assert!(!named_by_tooltip(&ui, 0, (400, 300)));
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
