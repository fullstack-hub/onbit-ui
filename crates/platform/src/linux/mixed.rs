//! Check boxes that are partly on, in GTK's inconsistent state, which also
//! reports the mixed state to assistive technology.
use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_toggle_button_set_inconsistent(button: Ptr, setting: i32);
    fn gtk_toggle_button_get_inconsistent(button: Ptr) -> i32;
}

/// Also after reuse, since a widget keeps the state of an earlier render.
pub(super) unsafe fn sync(ui: &Ui, widgets: &[Ptr]) {
    for (index, (item, &widget)) in ui.items.iter().zip(widgets).enumerate() {
        if matches!(item.kind, Kind::Check(_)) {
            let mixed = i32::from(ui.is_mixed(index));
            if gtk_toggle_button_get_inconsistent(widget) != mixed {
                gtk_toggle_button_set_inconsistent(widget, mixed);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_check_button_new() -> Ptr;
        fn gtk_widget_get_accessible(widget: Ptr) -> Ptr;
        fn gtk_widget_destroy(widget: Ptr);
    }
    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_ref_state_set(accessible: Ptr) -> Ptr;
        fn atk_state_set_contains_state(set: Ptr, state: i32) -> i32;
        fn atk_state_type_for_name(name: *const std::ffi::c_char) -> i32;
    }
    #[link(name = "gobject-2.0")]
    unsafe extern "C" {
        fn g_object_ref_sink(object: Ptr) -> Ptr;
    }

    #[test]
    fn a_mixed_box_is_inconsistent_and_says_so() {
        gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            let widget = g_object_ref_sink(gtk_check_button_new());
            let mixed = |ui: &Ui| {
                sync(ui, &[widget]);
                let set = atk_object_ref_state_set(gtk_widget_get_accessible(widget));
                let state = atk_state_type_for_name(c"indeterminate".as_ptr());
                let said = atk_state_set_contains_state(set, state) != 0;
                g_object_unref(set);
                assert_eq!(said, gtk_toggle_button_get_inconsistent(widget) != 0);
                said
            };
            let mut ui = Ui::default();
            ui.check([0, 0, 80, 30], "All", Action::none(), false);
            // The accessible object has to exist before the state changes.
            assert!(!mixed(&ui));
            ui.mixed.insert(0);
            assert!(mixed(&ui));
            ui.mixed.clear();
            assert!(!mixed(&ui));
            gtk_widget_destroy(widget);
            g_object_unref(widget);
        });
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_offscreen_window_new() -> Ptr;
        fn gtk_container_add(container: Ptr, widget: Ptr);
        fn gtk_check_button_new_with_label(label: *const std::ffi::c_char) -> Ptr;
        fn gtk_widget_show_all(widget: Ptr);
        fn gtk_widget_destroy(widget: Ptr);
        fn gtk_widget_get_preferred_width(widget: Ptr, least: *mut i32, natural: *mut i32);
    }

    #[test]
    fn a_check_box_without_a_label_fits_a_box_of_16() {
        gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            let window = gtk_offscreen_window_new();
            let provider = css_provider(
                "checkbutton.onbit-bare { padding: 0; } checkbutton.onbit-bare check { margin: 0 -2px -1px 0; padding: 0; min-width: 12px; min-height: 12px; }",
            );
            let check = gtk_check_button_new_with_label(c"".as_ptr());
            choices::bare(check, "");
            let context = gtk_widget_get_style_context(check);
            gtk_style_context_add_provider(context, provider, 800);
            gtk_container_add(window, check);
            gtk_widget_show_all(window);
            let (mut least, mut natural) = (0, 0);
            gtk_widget_get_preferred_width(check, &mut least, &mut natural);
            assert!(least <= 16, "{least}");
            gtk_widget_destroy(window);
            g_object_unref(provider);
        });
    }
}
