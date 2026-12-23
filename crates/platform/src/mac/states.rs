//! Disabled controls, progress names and control descriptions.
use super::*;

/// Apply after opacity and tooltips, which set the same view properties.
pub(super) unsafe fn sync(ui: &Ui, old: &Ui, views: &[Id], window: Id) {
    let described = !ui.descriptions.is_empty() || !old.descriptions.is_empty();
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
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
                enable(ui, index, item, view, window);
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

unsafe fn enable(ui: &Ui, index: usize, item: &Item, view: Id, window: Id) {
    let wanted = !ui.disables(index);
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
    // AppKit does not dim a title or a background that the application chose,
    // and an empty field or a switch that is off looks the same when disabled.
    let faint = match item.kind {
        Kind::Btn(style) => {
            ui.looks.contains_key(&index)
                || ui.theme.button_colors(style).is_some()
                || matches!(style, Button::Selected | Button::ActiveRow)
        }
        Kind::Field(_) | Kind::TextArea | Kind::Switch(_) => true,
        _ => false,
    };
    if !wanted && faint {
        let _: () = msg_send![view,setAlphaValue:ui.item_opacity(index) * 0.5];
    }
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
        let help: *const NSString = msg_send![views[2], accessibilityHelp];
        assert_eq!(text(help), None);
    }
}
