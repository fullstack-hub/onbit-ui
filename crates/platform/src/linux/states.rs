//! Disabled controls, progress names and control descriptions.
use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_set_sensitive(widget: Ptr, sensitive: i32);
    fn gtk_widget_get_sensitive(widget: Ptr) -> i32;
    fn gtk_widget_is_ancestor(widget: Ptr, ancestor: Ptr) -> i32;
    fn gtk_widget_set_opacity(widget: Ptr, opacity: f64);
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_widget_get_parent(widget: Ptr) -> Ptr;
}
#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_object_get_name(object: Ptr) -> *const std::ffi::c_char;
}

/// Apply after opacity and tooltips, which set the same widget properties.
pub(super) unsafe fn sync(window: Ptr, ui: &Ui, old: &Ui, widgets: &[Ptr]) {
    let described = !ui.descriptions.is_empty() || !old.descriptions.is_empty();
    // Panels let the pointer through. Those of an open list must not, or a
    // click beside its options reaches the control that the list covers.
    if !ui.popups.is_empty() || !old.popups.is_empty() {
        for (index, (item, &widget)) in ui.items.iter().zip(widgets).enumerate() {
            let parent = gtk_widget_get_parent(widget);
            if matches!(item.kind, Kind::Box(..)) && !parent.is_null() {
                let listed = ui.popups.iter().any(|list| list.contains(&index));
                gtk_overlay_set_overlay_pass_through(parent, widget, i32::from(!listed));
            }
        }
    }
    for (index, (item, &widget)) in ui.items.iter().zip(widgets).enumerate() {
        match item.kind {
            Kind::Text(_)
            | Kind::Box(..)
            | Kind::Icon(..)
            | Kind::Image(_)
            | Kind::NativeSurface(_) => continue,
            Kind::Progress(_) | Kind::IndeterminateProgress => {
                let accessible = gtk_widget_get_accessible(widget);
                if !item.text.is_empty() && !accessible.is_null() {
                    atk_object_set_name(accessible, c(&item.text).as_ptr());
                }
                continue;
            }
            _ => {}
        }
        // The control of a text area or tree is inside its scrolled window.
        if matches!(item.kind, Kind::TextArea | Kind::Tree(_)) {
            let accessible = gtk_widget_get_accessible(gtk_bin_get_child(widget));
            let name = c(ui.action_name(&item.action).unwrap_or(&item.text));
            let current = atk_object_get_name(accessible);
            if current.is_null() || CStr::from_ptr(current) != name.as_c_str() {
                atk_object_set_name(accessible, name.as_ptr());
            }
        }
        let wanted = !ui.disables(index);
        // The application's style sheet replaces the theme's disabled colors.
        if !wanted
            && matches!(
                item.kind,
                Kind::Btn(_) | Kind::Switch(_) | Kind::Range(_) | Kind::Field(_) | Kind::TextArea
            )
        {
            gtk_widget_set_opacity(widget, ui.item_opacity(index) * 0.5);
        }
        if (gtk_widget_get_sensitive(widget) != 0) != wanted {
            let focus = gtk_window_get_focus(window);
            // A disabled control must not keep the keyboard.
            if !wanted
                && !focus.is_null()
                && (focus == widget || gtk_widget_is_ancestor(focus, widget) != 0)
            {
                gtk_window_set_focus(window, null_mut());
            }
            gtk_widget_set_sensitive(widget, i32::from(wanted));
        }
        if described && ui.picker_part(index).is_none() {
            let accessible = gtk_widget_get_accessible(widget);
            let text = ui.item_description(index);
            if !accessible.is_null() && (text.is_some() || ui.control_tooltip(index).is_none()) {
                atk_object_set_description(accessible, c(text.unwrap_or("")).as_ptr());
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_get_description(object: Ptr) -> *const std::ffi::c_char;
    }
    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn g_object_ref_sink(object: Ptr) -> Ptr;
        fn gtk_button_new() -> Ptr;
        fn gtk_progress_bar_new() -> Ptr;
        fn gtk_switch_new() -> Ptr;
    }

    /// Run by the GTK test that owns the thread.
    pub(crate) unsafe fn states_reach_the_widgets() {
        let r = [0, 0, 100, 30];
        let mut ui = Ui::default();
        ui.button(r, "Save", Action::none().id("save"), Button::Normal);
        ui.progress_label("Upload", |ui| ui.progress(r, 0.5));
        ui.description("Uses data", |ui| {
            ui.switch(r, "Sync", Action::none().id("sync"), true)
        });
        ui.disabled.extend([0, 2]);
        let window = gtk_window_new(0);
        let widgets = [gtk_button_new(), gtk_progress_bar_new(), gtk_switch_new()];
        let read = |text: *const std::ffi::c_char| CStr::from_ptr(text).to_string_lossy();
        sync(window, &ui, &Ui::default(), &widgets);
        assert_eq!(gtk_widget_get_sensitive(widgets[0]), 0);
        assert_eq!(gtk_widget_get_sensitive(widgets[2]), 0);
        let bar = gtk_widget_get_accessible(widgets[1]);
        assert_eq!(read(atk_object_get_name(bar)), "Upload");
        let switch = gtk_widget_get_accessible(widgets[2]);
        assert_eq!(read(atk_object_get_description(switch)), "Uses data");
        let mut plain = ui.clone();
        plain.disabled.clear();
        plain.descriptions.clear();
        sync(window, &plain, &ui, &widgets);
        assert_eq!(gtk_widget_get_sensitive(widgets[0]), 1);
        assert_eq!(read(atk_object_get_description(switch)), "");
        for widget in widgets {
            g_object_ref_sink(widget);
            gtk_widget_destroy(widget);
            g_object_unref(widget);
        }
        gtk_widget_destroy(window);
    }
}
