//! Read-only text, picker keys, minimizing and the dialog role.
use super::*;
use onbit_core::{SelectKey, SelectStep};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_editable_set_editable(editable: Ptr, editable_now: i32);
    fn gtk_editable_get_editable(editable: Ptr) -> i32;
    fn gtk_text_view_set_editable(view: Ptr, editable: i32);
    fn gtk_text_view_get_editable(view: Ptr) -> i32;
    fn gtk_text_view_get_buffer(view: Ptr) -> Ptr;
    fn gtk_text_buffer_get_char_count(buffer: Ptr) -> i32;
    fn gtk_entry_get_text(entry: Ptr) -> *const std::ffi::c_char;
    fn gtk_bin_get_child(bin: Ptr) -> Ptr;
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_window_set_focus_visible(window: Ptr, visible: i32);
    fn gtk_window_iconify(window: Ptr);
    fn gtk_widget_get_window(widget: Ptr) -> Ptr;
    fn gtk_widget_get_visible(widget: Ptr) -> i32;
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
    fn gdk_event_get_window(event: Ptr) -> Ptr;
    fn gdk_window_get_toplevel(window: Ptr) -> Ptr;
}

#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_role_for_name(name: *const std::ffi::c_char) -> i32;
    fn atk_object_get_role(object: Ptr) -> i32;
    fn atk_object_set_role(object: Ptr, role: i32);
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_text_view_get_type() -> usize;
}

pub(super) unsafe fn sync_read_only(ui: &Ui, old: &Ui, widgets: &[Ptr]) {
    if ui.read_only.is_empty() && old.read_only.is_empty() {
        return;
    }
    for (index, (item, &widget)) in ui.items.iter().zip(widgets).enumerate() {
        let wanted = i32::from(!ui.is_read_only(index));
        match item.kind {
            Kind::Field(_) if gtk_editable_get_editable(widget) != wanted => {
                gtk_editable_set_editable(widget, wanted);
            }
            Kind::TextArea => {
                let view = gtk_bin_get_child(widget);
                if gtk_text_view_get_editable(view) != wanted {
                    gtk_text_view_set_editable(view, wanted);
                }
            }
            _ => {}
        }
    }
}

/// Whether an entry or text view holds no text.
pub(super) unsafe fn is_empty(widget: Ptr) -> bool {
    if g_type_check_instance_is_a(widget, gtk_text_view_get_type()) != 0 {
        gtk_text_buffer_get_char_count(gtk_text_view_get_buffer(widget)) == 0
    } else {
        CStr::from_ptr(gtk_entry_get_text(widget)).is_empty()
    }
}

/// Alt+Down opens a closed list, as on a GTK combo box, and Home and End reach
/// the ends of an open one.
fn mapped(keyval: u32, state: u32) -> Option<SelectKey> {
    // Shift, Control and Alt.
    let modifiers = state & (1 | 4 | 8);
    match keyval {
        0xff54 | 0xff99 if modifiers == 8 => Some(SelectKey::Open),
        0xff50 | 0xff95 if modifiers == 0 => Some(SelectKey::First),
        0xff57 | 0xff9c if modifiers == 0 => Some(SelectKey::Last),
        _ => None,
    }
}

pub(super) unsafe fn select_key(event: Ptr, keyval: u32) -> bool {
    let mut state = 0;
    gdk_event_get_state(event, &mut state);
    let Some(key) = mapped(keyval, state) else {
        return false;
    };
    let step = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let source = gdk_event_get_window(event);
        if source.is_null() || gdk_window_get_toplevel(source) != gtk_widget_get_window(host.window)
        {
            return None;
        }
        let focus = gtk_window_get_focus(host.window);
        let from = host.widgets.iter().position(|&widget| widget == focus)?;
        let step = host.ui.select_key(key, from)?;
        let (SelectStep::Press(at) | SelectStep::Focus(at)) = step;
        Some((step, host.widgets[at], host.window))
    });
    match step {
        Some((SelectStep::Press(_), widget, _)) => clicked(widget, null_mut()),
        Some((SelectStep::Focus(_), widget, window)) => {
            pointer::gtk_widget_grab_focus(widget);
            // The press stays here, so GTK does not reveal the focus after a
            // pointer opened the list.
            gtk_window_set_focus_visible(window, 1);
        }
        None => return false,
    }
    true
}

pub(super) unsafe fn minimize(window: Ptr) {
    if gtk_widget_get_visible(window) != 0 && crate::frame::popup().is_none() {
        gtk_window_iconify(window);
    }
}

pub(super) unsafe fn dialog_role(window: Ptr) {
    let accessible = gtk_widget_get_accessible(window);
    if !accessible.is_null() {
        atk_object_set_role(accessible, atk_role_for_name(c"dialog".as_ptr()));
    }
}

/// Whether the window has the role of [`dialog_role`].
pub(super) unsafe fn is_dialog(window: Ptr) -> bool {
    let accessible = gtk_widget_get_accessible(window);
    !accessible.is_null()
        && atk_object_get_role(accessible) == atk_role_for_name(c"dialog".as_ptr())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn g_object_ref_sink(object: Ptr) -> Ptr;
        fn gtk_entry_new() -> Ptr;
        fn gtk_text_view_new() -> Ptr;
        fn gtk_window_new(kind: i32) -> Ptr;
    }
    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_get_role(object: Ptr) -> i32;
    }

    /// Run by the GTK test that owns the thread.
    pub(crate) unsafe fn gaps_reach_the_widgets() {
        let r = [0, 0, 100, 30];
        let mut ui = Ui::default();
        ui.field(r, "Name", "name", true).read_only(true);
        let entry = gtk_entry_new();
        sync_read_only(&ui, &Ui::default(), &[entry]);
        assert_eq!(gtk_editable_get_editable(entry), 0);
        assert!(is_empty(entry));
        let mut plain = ui.clone();
        plain.read_only.clear();
        sync_read_only(&plain, &ui, &[entry]);
        assert_eq!(gtk_editable_get_editable(entry), 1);
        let view = gtk_text_view_new();
        assert!(is_empty(view));
        for widget in [entry, view] {
            g_object_ref_sink(widget);
            gtk_widget_destroy(widget);
            g_object_unref(widget);
        }
        let window = gtk_window_new(0);
        dialog_role(window);
        let role = atk_object_get_role(gtk_widget_get_accessible(window));
        assert_eq!(role, atk_role_for_name(c"dialog".as_ptr()));
        gtk_widget_destroy(window);
        assert_eq!(mapped(0xff54, 8), Some(SelectKey::Open));
        assert_eq!(mapped(0xff54, 0), None);
    }

    #[repr(C)]
    struct Key {
        kind: i32,
        window: Ptr,
        send_event: i8,
        time: u32,
        state: u32,
        keyval: u32,
        length: i32,
        string: Ptr,
        hardware_keycode: u16,
    }

    struct Picker;
    impl Application for Picker {
        fn title(&self) -> &str {
            "Picker"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.select([0, 0, 180, 32], "A", true, "p", &[("a", "A"), ("b", "B")]);
            ui
        }
    }

    #[test]
    fn a_key_into_a_list_opened_with_the_pointer_shows_the_focus() {
        #[link(name = "gtk-3")]
        unsafe extern "C" {
            fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
            fn gtk_window_get_focus_visible(window: Ptr) -> i32;
        }
        #[link(name = "gdk-3")]
        unsafe extern "C" {
            fn gdk_event_new(kind: i32) -> Ptr;
            fn gdk_event_free(event: Ptr);
        }
        super::super::gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
            let window = insert_window(Box::new(Picker), false);
            gtk_widget_show_all(window);
            let id = WINDOWS
                .with(|windows| windows.id_for_native(window as usize))
                .expect("window");
            in_window(id, || {
                let widget = |key: &str| {
                    HOST.with(|slot| {
                        let slot = slot.borrow();
                        let host = slot.as_ref().expect("host");
                        let at = host.ui.items.iter().position(|item| item.action == key);
                        host.widgets[at.expect("item")]
                    })
                };
                pointer::gtk_widget_grab_focus(widget("p:toggle"));
                gtk_window_set_focus_visible(window, 0);
                let event = gdk_event_new(8);
                (*event.cast::<Key>()).window = g_object_ref(gtk_widget_get_window(window));
                assert!(select_key(event, 0xff57));
                gdk_event_free(event);
                assert_eq!(gtk_window_get_focus(window), widget("p:pick:b"));
                assert_ne!(gtk_window_get_focus_visible(window), 0);
            })
            .expect("scope");
            gtk_widget_destroy(window);
        });
    }
}
