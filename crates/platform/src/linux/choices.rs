use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_radio_button_new_with_label(group: Ptr, name: Str) -> Ptr;
    fn gtk_radio_button_join_group(button: Ptr, source: Ptr);
    fn gtk_switch_new() -> Ptr;
    fn gtk_switch_get_active(widget: Ptr) -> i32;
    fn gtk_switch_set_active(widget: Ptr, on: i32);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_ref_sink(widget: Ptr) -> Ptr;
}

const GROUP: &CStr = c"onbit-radio-group";

pub(super) unsafe fn radio(label: Str) -> Ptr {
    let widget = gtk_radio_button_new_with_label(null_mut(), label);
    // GTK deactivates the old member before activating the new member.
    // Process only the final activation emitted by the selected member.
    g_signal_connect_data(
        widget,
        c"clicked".as_ptr(),
        radio_clicked as *const c_void,
        null_mut(),
        null_mut(),
        1,
    );
    widget
}

unsafe extern "C" fn radio_clicked(widget: Ptr, _: Ptr) {
    if gtk_toggle_button_get_active(widget) != 0 {
        clicked(widget, null_mut());
    }
}

unsafe extern "C" fn release_group(group: Ptr) {
    g_object_unref(group);
}

pub(super) unsafe fn sync_radios(ui: &Ui, widgets: &[Ptr]) {
    let mut groups = HashMap::<&str, (Ptr, Ptr)>::new();
    for (index, item) in ui.items.iter().enumerate() {
        let Kind::Radio { ref group, on } = item.kind else {
            continue;
        };
        let radio = widgets[index];
        let old_group = g_object_get_data(radio, GROUP.as_ptr());
        let (sentinel, selected) = groups.entry(group).or_insert_with(|| {
            // An invisible member represents an explicitly unselected group,
            // such as a required field that the user has not answered.
            let sentinel = if old_group.is_null() {
                gtk_radio_button_new_with_label(null_mut(), c"".as_ptr())
            } else {
                old_group
            };
            (sentinel, sentinel)
        });
        if *sentinel != old_group {
            gtk_radio_button_join_group(radio, *sentinel);
            g_object_set_data_full(
                radio,
                GROUP.as_ptr(),
                g_object_ref_sink(*sentinel),
                release_group,
            );
        }
        if on {
            *selected = radio;
        }
    }

    for (_, selected) in groups.into_values() {
        if gtk_toggle_button_get_active(selected) == 0 {
            gtk_toggle_button_set_active(selected, 1);
        }
    }
}

pub(super) unsafe fn toggle(on: bool) -> Ptr {
    let widget = gtk_switch_new();
    gtk_switch_set_active(widget, i32::from(on));
    g_signal_connect_data(
        widget,
        c"notify::active".as_ptr(),
        switch_changed as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    widget
}

unsafe extern "C" fn switch_changed(widget: Ptr, _: Ptr, _: Ptr) {
    clicked(widget, null_mut());
}

pub(super) unsafe fn toggle_value(widget: Ptr) -> bool {
    gtk_switch_get_active(widget) != 0
}

pub(super) unsafe fn set_toggle(widget: Ptr, on: bool) {
    if toggle_value(widget) != on {
        gtk_switch_set_active(widget, i32::from(on));
    }
}

/// Mark a check box or radio button that has no label.
pub(super) unsafe fn bare(widget: Ptr, label: &str) {
    let context = gtk_widget_get_style_context(widget);
    if label.is_empty() {
        gtk_style_context_add_class(context, c"onbit-bare".as_ptr());
    } else {
        gtk_style_context_remove_class(context, c"onbit-bare".as_ptr());
    }
}
