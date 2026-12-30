//! Disabled controls, progress names and control descriptions.
use super::*;

/// Tooltips can contribute to a control's accessibility help.
pub(super) unsafe fn sync(ui: &Ui, old: &Ui, views: &[Id], window: Id) {
    let faded = !ui.opacities.is_empty()
        || !old.opacities.is_empty()
        || !ui.disabled.is_empty()
        || !old.disabled.is_empty();
    let described = !ui.descriptions.is_empty() || !old.descriptions.is_empty();
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        let disabled = ui.disables(index);
        if faded {
            let mut alpha = ui.item_opacity(index);
            // A disabled view should never briefly return to full opacity between
            // renders. AppKit invalidates the backing layer on each alpha change.
            if disabled && dims(ui, index, item) {
                alpha *= 0.5;
            }
            let current: f64 = msg_send![view, alphaValue];
            if current != alpha {
                let _: () = msg_send![view, setAlphaValue:alpha];
            }
        }
        match item.kind {
            Kind::Progress(_) | Kind::IndeterminateProgress => {
                // A reused bar keeps the name of an earlier render.
                let named: Id = msg_send![view, accessibilityLabel];
                if !item.text.is_empty() || !named.is_null() {
                    let name = (!item.text.is_empty()).then(|| ns(&item.text));
                    let name = name.as_deref().map_or(null_mut(), |name| {
                        std::ptr::from_ref(name).cast_mut().cast::<Obj>()
                    });
                    let _: () = msg_send![view,setAccessibilityLabel:name];
                }
            }
            Kind::Text(_) | Kind::Box(..) | Kind::Icon(..) | Kind::Image(_) => {}
            Kind::NativeSurface(_) => {}
            _ => {
                name(ui, old, item, view);
                enable(item, view, window, !disabled);
                if described && ui.picker_part(index).is_none() {
                    let text = ui.item_description(index);
                    let tooltip = ui.control_tooltip(index).is_some();
                    // Tooltips have already set the help of their controls.
                    if text.is_some() || !tooltip {
                        let text = text.map(ns);
                        let text = text.as_deref().map_or(null_mut(), |text| {
                            std::ptr::from_ref(text).cast_mut().cast::<Obj>()
                        });
                        let _: () = msg_send![view,setAccessibilityHelp:text];
                    }
                }
            }
        }
    }
}

// AppKit can expose an NSControl's cell as the editable element.
// Keep the label separate from its value, including for secure fields.
pub(super) unsafe fn cell_label(view: Id, name: &NSString) {
    let _: () = msg_send![view,setAccessibilityLabel:name];
    let cell: Id = msg_send![view, cell];
    if !cell.is_null() {
        let _: () = msg_send![cell,setAccessibilityLabel:name];
    }
}

/// Report the name that the application set for the action of a control.
/// `make_button` names buttons.
unsafe fn name(ui: &Ui, old: &Ui, item: &Item, view: Id) {
    if matches!(item.kind, Kind::Btn(_)) {
        return;
    }
    let given = ui.action_name(&item.action);
    // Without a name now, a reused control goes back to its own.
    if given.is_none() && old.action_name(&item.action).is_none() {
        return;
    }
    let target: Id = if matches!(item.kind, Kind::Tree(_) | Kind::TextArea) {
        msg_send![view, documentView]
    } else {
        view
    };
    let text = ns(given.unwrap_or(&item.text));
    match item.kind {
        Kind::Check(_) => check_name(target, &text),
        Kind::Field(_) | Kind::Calendar(_) | Kind::Range(_) => cell_label(target, &text),
        _ => {
            if matches!(item.kind, Kind::Radio { .. }) {
                let _: () = msg_send![target,setAccessibilityTitle:&*text];
            }
            let _: () = msg_send![target,setAccessibilityLabel:&*text];
        }
    }
}

// AppKit retains explicit accessibility titles when the visible title
// changes, even when removing a previously supplied action name.
pub(super) unsafe fn check_name(view: Id, text: &NSString) {
    let cell: Id = msg_send![view, cell];
    for element in [view, cell] {
        let _: () = msg_send![element,setAccessibilityTitle:text];
        let _: () = msg_send![element,setAccessibilityLabel:text];
    }
}

fn dims(ui: &Ui, index: usize, item: &Item) -> bool {
    // AppKit does not dim a title or a background that the application chose,
    // and an empty field or a switch that is off looks the same when disabled.
    match item.kind {
        Kind::Btn(style) => {
            ui.looks.contains_key(&index)
                || ui.theme.button_colors(style).is_some()
                || matches!(style, Button::Selected | Button::ActiveRow)
        }
        Kind::Field(_) | Kind::TextArea | Kind::Switch(_) => true,
        _ => false,
    }
}

unsafe fn enable(item: &Item, view: Id, window: Id, wanted: bool) {
    let target: Id = if matches!(item.kind, Kind::Tree(_) | Kind::TextArea) {
        msg_send![view, documentView]
    } else {
        view
    };
    let text: bool = msg_send![target,isKindOfClass:class!(NSTextView)];
    let enabled: bool = if text {
        // A read-only text view stays selectable.
        msg_send![target, isSelectable]
    } else {
        msg_send![target, isEnabled]
    };
    if enabled == wanted {
        return;
    }
    if !wanted && !window.is_null() {
        // A disabled control must not keep the keyboard. A field editor is a
        // subview of its field.
        let focus: Id = msg_send![window, firstResponder];
        if !focus.is_null()
            && focus != window
            && msg_send![focus,isKindOfClass:class!(NSView)]
            && msg_send![focus,isDescendantOf:view]
        {
            let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
        }
    }
    if text {
        // NSTextView has no enabled state of its own.
        let _: () = msg_send![target,setEditable:wanted];
        let _: () = msg_send![target,setSelectable:wanted];
        let color: Id = if wanted {
            msg_send![class!(NSColor), textColor]
        } else {
            msg_send![class!(NSColor), disabledControlTextColor]
        };
        let _: () = msg_send![target,setTextColor:color];
        let _: () = msg_send![target,setAccessibilityEnabled:wanted];
    } else {
        if matches!(item.kind, Kind::Btn(Button::Normal)) {
            button_title::enabled(view, wanted);
        }
        let _: () = msg_send![target,setEnabled:wanted];
    }
}

#[test]
fn controls_are_disabled_named_and_described_by_appkit() {
    use onbit_core::Button;
    let r = [0, 0, 100, 30];
    let mut ui = Ui::default();
    ui.button(r, "Save", Action::none().id("save"), Button::Normal);
    ui.progress_label("Upload", |ui| ui.progress(r, 0.5));
    ui.description("Uses data", |ui| {
        ui.switch(r, "Sync", Action::none().id("sync"), true)
    });
    ui.disabled.extend([0, 2]);
    unsafe {
        let views = [
            make(class!(NSButton), frame(0., 0., 100., 30.)),
            make(class!(NSProgressIndicator), frame(0., 0., 100., 30.)),
            make(class!(NSSwitch), frame(0., 0., 100., 30.)),
        ];
        let text = |value: *const NSString| value.as_ref().map(ToString::to_string);
        let enabled = |view: Id| {
            let enabled: bool = msg_send![view, isEnabled];
            enabled
        };
        sync(&ui, &Ui::default(), &views, null_mut());
        assert!(!enabled(views[0]) && !enabled(views[2]));
        let alpha: f64 = msg_send![views[2], alphaValue];
        assert_eq!(alpha, 0.5);
        let name: *const NSString = msg_send![views[1], accessibilityLabel];
        assert_eq!(text(name).as_deref(), Some("Upload"));
        let help: *const NSString = msg_send![views[2], accessibilityHelp];
        assert_eq!(text(help).as_deref(), Some("Uses data"));
        let mut plain = ui.clone();
        plain.disabled.clear();
        plain.descriptions.clear();
        sync(&plain, &ui, &views, null_mut());
        assert!(enabled(views[0]) && enabled(views[2]));
        let alpha: f64 = msg_send![views[2], alphaValue];
        assert_eq!(alpha, 1.0);
        let help: *const NSString = msg_send![views[2], accessibilityHelp];
        assert_eq!(text(help), None);
    }
}

#[test]
fn every_control_reports_the_name_of_its_action() {
    let r = [0, 0, 100, 30];
    let mut plain = Ui::default();
    plain.field(r, "Search", "query", false);
    plain.field(r, "", "password", true);
    plain.text_area(r, "Notes", "notes");
    plain.check(r, "Save", Action::none().id("save"), false);
    plain.switch(r, "Sync", Action::none().id("sync"), true);
    let mut named = plain.clone();
    for key in ["query", "password", "notes", "save", "sync"] {
        named.label_action(key, format!("The {key}"));
    }
    unsafe {
        let views = [
            make(class!(NSTextField), frame(0., 0., 100., 30.)),
            make(class!(NSSecureTextField), frame(0., 0., 100., 30.)),
            editing::create(&plain, 2, frame(0., 0., 100., 60.), "", 1.),
            make(class!(NSButton), frame(0., 0., 100., 30.)),
            make(class!(NSSwitch), frame(0., 0., 100., 30.)),
        ];
        let targets = [
            views[0],
            views[1],
            editing::editor(views[2]),
            views[3],
            views[4],
        ];
        let names = || {
            targets.map(|view| {
                let name: *const NSString = msg_send![view, accessibilityLabel];
                name.as_ref().map(ToString::to_string).unwrap_or_default()
            })
        };
        sync(&named, &Ui::default(), &views, null_mut());
        assert_eq!(
            names(),
            [
                "The query",
                "The password",
                "The notes",
                "The save",
                "The sync"
            ]
        );
        let exposed_names = || {
            [0, 1, 3].map(|i| {
                let target = controls::exposed(views[i]);
                let label: *const NSString = msg_send![target, accessibilityLabel];
                label.as_ref().map(ToString::to_string).unwrap_or_default()
            })
        };
        assert_eq!(exposed_names(), ["The query", "The password", "The save"]);
        let title: *const NSString = msg_send![views[3], accessibilityTitle];
        assert_eq!((*title).to_string(), "The save");
        sync(&plain, &named, &views, null_mut());
        assert_eq!(names(), ["Search", "", "Notes", "Save", "Sync"]);
        assert_eq!(exposed_names(), ["Search", "", "Save"]);
        let _: () = msg_send![views[3],setTitle:&*ns("Keep")];
        check_name(views[3], &ns("Keep"));
        let current: *const NSString = msg_send![controls::exposed(views[3]), accessibilityTitle];
        assert_eq!(current.as_ref().unwrap().to_string(), "Keep");
    }
}

#[test]
fn slider_label_does_not_change_the_value() {
    autoreleasepool(|_| unsafe {
        let view = make(class!(NSSlider), frame(0., 0., 100., 24.));
        let _: () = msg_send![view,setMaxValue:100_f64];
        let _: () = msg_send![view,setIntValue:42_i32];
        cell_label(view, &ns("크기"));
        let title: *const NSString = msg_send![controls::exposed(view), accessibilityLabel];
        assert_eq!(title.as_ref().unwrap().to_string(), "크기");
        let value: i32 = msg_send![view, intValue];
        assert_eq!(value, 42);
    })
}
