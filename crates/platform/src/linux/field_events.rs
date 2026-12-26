//! Keys and focus of declared fields, and presses on focusable surfaces.
use super::*;
use onbit_core::{FieldKey, FieldKeyPress, FocusRequest, Modifiers};

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_idle_add_full(
        priority: i32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_event_type(event: Ptr) -> i32;
    fn gdk_event_get_window(event: Ptr) -> Ptr;
    fn gdk_event_get_keyval(event: Ptr, key: *mut u32) -> i32;
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
    fn gdk_event_get_root_coords(event: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_window_get_toplevel(window: Ptr) -> Ptr;
    fn gdk_window_get_origin(window: Ptr, x: *mut i32, y: *mut i32) -> i32;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_bin_get_child(bin: Ptr) -> Ptr;
    fn gtk_widget_get_toplevel(widget: Ptr) -> Ptr;
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_entry_im_context_filter_keypress(entry: Ptr, event: Ptr) -> i32;
    fn gtk_text_view_im_context_filter_keypress(view: Ptr, event: Ptr) -> i32;
}

pub(super) unsafe fn schedule() {
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    g_idle_add_full(100, check_later, id, None);
}

/// Look at the focus whenever the window moves it.
pub(super) unsafe fn watch_window(window: Ptr, id: WindowId) {
    g_signal_connect_data(
        window,
        c"set-focus".as_ptr(),
        focus_set as *const c_void,
        id.0 as Ptr,
        null_mut(),
        0,
    );
}

unsafe extern "C" fn focus_set(_: Ptr, _: Ptr, data: Ptr) {
    g_idle_add_full(100, check_later, data, None);
}

/// Offer the keys of an entry or text view, before its own handler.
pub(super) unsafe fn watch(widget: Ptr, multiline: bool) {
    let (target, callback) = if multiline {
        let view = gtk_bin_get_child(widget);
        (view, area_key as *const c_void)
    } else {
        (widget, entry_key as *const c_void)
    };
    g_signal_connect_data(
        target,
        c"key-press-event".as_ptr(),
        callback,
        null_mut(),
        null_mut(),
        0,
    );
}

/// The item of the entry or text view that is, or is in, a field.
unsafe fn item_of(host: &Host, widget: Ptr) -> Option<usize> {
    host.fields.iter().copied().find(|&i| {
        host.widgets[i] == widget
            || (matches!(host.ui.items[i].kind, Kind::TextArea)
                && gtk_bin_get_child(host.widgets[i]) == widget)
    })
}

/// The declared field that a widget belongs to.
unsafe fn field_of(host: &Host, widget: Ptr) -> Option<String> {
    let key = &host.ui.items[item_of(host, widget)?].action;
    host.ui.reports_field_events(key).then(|| key.clone())
}

unsafe extern "C" fn check_later(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            let Ok(mut borrow) = slot.try_borrow_mut() else {
                g_timeout_add(16, check_later, data);
                return;
            };
            let Some(host) = borrow.as_mut() else { return };
            let now = field_of(host, gtk_window_get_focus(host.window));
            let changes = crate::field_events::moved(now.as_deref());
            if changes.is_empty() {
                return;
            }
            host.commit_fields();
            crate::field_events::report(&mut *host.model, &changes);
            host.render();
        })
    });
    0
}

unsafe extern "C" fn entry_key(widget: Ptr, event: Ptr, _: Ptr) -> i32 {
    offer(widget, event, gtk_entry_im_context_filter_keypress)
}

unsafe extern "C" fn area_key(widget: Ptr, event: Ptr, _: Ptr) -> i32 {
    offer(widget, event, gtk_text_view_im_context_filter_keypress)
}

/// 1 stops GTK from handling the key.
unsafe fn offer(widget: Ptr, event: Ptr, filter: unsafe extern "C" fn(Ptr, Ptr) -> i32) -> i32 {
    let mut keyval = 0;
    if gdk_event_get_keyval(event, &mut keyval) == 0 {
        return 0;
    }
    let key = match keyval {
        0xff1b => FieldKey::Escape,
        0xff0d | 0xff8d | 0xfe34 => FieldKey::Enter,
        0xff52 | 0xff97 => FieldKey::ArrowUp,
        0xff54 | 0xff99 => FieldKey::ArrowDown,
        0xff08 => FieldKey::Backspace,
        _ => return 0,
    };
    let mut state = 0;
    gdk_event_get_state(event, &mut state);
    let press = FieldKeyPress {
        key,
        modifiers: Modifiers {
            shift: state & 1 != 0,
            control: state & 4 != 0,
            alt: state & 8 != 0,
            meta: state & ((1 << 26) | (1 << 28) | (1 << 6)) != 0,
        },
    };
    let window = gtk_widget_get_toplevel(widget);
    WINDOWS
        .with(|windows| {
            let id = windows.id_for_native(window as usize)?;
            windows.scope(id, || {
                HOST.with(|slot| {
                    let Ok(mut borrow) = slot.try_borrow_mut() else {
                        return 0;
                    };
                    let Some(host) = borrow.as_mut() else {
                        return 0;
                    };
                    let Some(field) = field_of(host, widget) else {
                        return 0;
                    };
                    // The input method takes what it needs first. An
                    // asynchronous one sends the rest of its keys again.
                    if key == FieldKey::Backspace && !screen_gaps::is_empty(widget) {
                        // The input method has not seen the key yet; GTK
                        // hands it over next.
                        return 0;
                    }
                    if filter(widget, event) != 0 {
                        return 1;
                    }
                    host.commit_fields();
                    let handled = host.model.field_key(&field, press);
                    if handled {
                        host.render();
                    }
                    i32::from(handled)
                })
            })
        })
        .unwrap_or(0)
}

/// A press that lands on a focusable surface takes the focus from a native
/// widget, before the application hears of the press.
pub(super) unsafe fn press(event: Ptr) {
    // GDK_BUTTON_PRESS
    if gdk_event_get_event_type(event) != 4 {
        return;
    }
    let name = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let window = pointer::gtk_widget_get_window(host.window);
        let source = gdk_event_get_window(event);
        if source.is_null() || window.is_null() || gdk_window_get_toplevel(source) != window {
            return None;
        }
        let (mut x, mut y) = (0., 0.);
        if gdk_event_get_root_coords(event, &mut x, &mut y) == 0 {
            return None;
        }
        let (mut origin_x, mut origin_y) = (0, 0);
        gdk_window_get_origin(window, &mut origin_x, &mut origin_y);
        let (left, top) = chrome::content_offset(host.window);
        let x = (x - f64::from(origin_x + left)).floor() as i32;
        let y = (y - f64::from(origin_y + top)).floor() as i32;
        host.ui.focusable_surface_at(x, y).map(str::to_owned)
    });
    if let Some(name) = name {
        crate::focus::push(FocusRequest::new(name));
        focus::apply();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_events_pending() -> i32;
        fn gtk_main_iteration() -> i32;
        fn gtk_widget_event(widget: Ptr, event: Ptr) -> i32;
    }
    #[link(name = "gdk-3")]
    unsafe extern "C" {
        fn gdk_event_new(kind: i32) -> Ptr;
        fn gdk_display_get_default() -> Ptr;
        fn gdk_display_get_default_seat(display: Ptr) -> Ptr;
        fn gdk_seat_get_keyboard(seat: Ptr) -> Ptr;
        fn gdk_event_set_device(event: Ptr, device: Ptr);
        fn gdk_event_free(event: Ptr);
    }
    #[link(name = "gobject-2.0")]
    unsafe extern "C" {
        fn g_object_ref(object: Ptr) -> Ptr;
    }

    #[repr(C)]
    struct Key {
        kind: i32,
        window: Ptr,
        send_event: i8,
        time: u32,
        state: u32,
        keyval: u32,
    }

    #[derive(Default)]
    struct Data {
        events: RefCell<Vec<String>>,
        requests: RefCell<Vec<FocusRequest>>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn title(&self) -> &str {
            "Field events"
        }
        fn size(&self) -> (i32, i32) {
            (320, 300)
        }
        fn value(&self, _: &str) -> &str {
            "text"
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn take_focus_request(&mut self) -> Option<FocusRequest> {
            self.0.requests.borrow_mut().pop()
        }
        fn field_key(&mut self, field: &str, press: FieldKeyPress) -> bool {
            let shift = if press.modifiers.shift { "Shift+" } else { "" };
            let line = format!("{field} {shift}{:?}", press.key);
            self.0.events.borrow_mut().push(line);
            press.key != FieldKey::ArrowUp
        }
        fn field_focus_changed(&mut self, field: &str, focused: bool) {
            let line = format!("{field} {focused}");
            self.0.events.borrow_mut().push(line);
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.field([0, 0, 200, 30], "Find", "find", false);
            ui.field([0, 40, 200, 30], "Name", "name", false);
            ui.text_area([0, 80, 200, 100], "Notes", "notes");
            ui.native_surface([0, 200, 200, 90], "terminal");
            ui.field_events("find");
            ui.field_events("notes");
            ui.focusable_surface("terminal");
            ui
        }
    }

    unsafe fn pump() {
        for _ in 0..20 {
            while gtk_events_pending() != 0 {
                gtk_main_iteration();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Send a key press to a widget and report whether it was handled.
    unsafe fn down(widget: Ptr, keyval: u32, state: u32) -> bool {
        let event = gdk_event_new(8);
        let seat = gdk_display_get_default_seat(gdk_display_get_default());
        gdk_event_set_device(event, gdk_seat_get_keyboard(seat));
        let key = &mut *event.cast::<Key>();
        key.window = g_object_ref(pointer::gtk_widget_get_window(widget));
        key.keyval = keyval;
        key.state = state;
        let handled = gtk_widget_event(widget, event) != 0;
        gdk_event_free(event);
        pump();
        handled
    }

    fn keys_focus_and_surfaces_reach_the_application() {
        unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
            let data = Rc::new(Data::default());
            let window = insert_window(Box::new(Model(data.clone())), false);
            gtk_widget_show_all(window);
            pump();
            let id = WINDOWS
                .with(|windows| windows.id_for_native(window as usize))
                .expect("window");
            let (find, name, notes) = in_window(id, || {
                HOST.with(|slot| {
                    let slot = slot.borrow();
                    let widgets = &slot.as_ref().expect("host").widgets;
                    (widgets[0], widgets[1], gtk_bin_get_child(widgets[2]))
                })
            })
            .expect("scope");
            let events = || data.events.take();
            pointer::gtk_widget_grab_focus(name);
            pump();
            events();
            pointer::gtk_widget_grab_focus(find);
            pump();
            assert_eq!(events(), ["find true"]);
            let text = || CStr::from_ptr(gtk_entry_get_text(find)).to_owned();
            gtk_entry_set_text(find, c"123".as_ptr());
            const CONTROL: u32 = 1 << 2;
            const SHIFT: u32 = 1;
            assert!(down(find, 'z' as u32, CONTROL));
            assert_eq!(text().as_c_str(), c"text");
            assert!(down(find, 'y' as u32, CONTROL));
            assert_eq!(text().as_c_str(), c"123");
            assert!(down(find, 'z' as u32, CONTROL));
            assert!(down(find, 'Z' as u32, CONTROL | SHIFT));
            assert_eq!(text().as_c_str(), c"123");
            assert!(down(find, 0xff1b, 0));
            assert!(down(find, 0xff0d, 1));
            down(find, 0xff52, 0);
            assert_eq!(
                events(),
                ["find Escape", "find Shift+Enter", "find ArrowUp"]
            );
            down(name, 0xff1b, 0);
            assert!(events().is_empty());

            pointer::gtk_widget_grab_focus(notes);
            pump();
            assert_eq!(events(), ["find false", "notes true"]);
            assert!(down(notes, 0xff54, 0));
            assert_eq!(events(), ["notes ArrowDown"]);

            let request = FocusRequest::new("terminal");
            data.requests.borrow_mut().push(request);
            in_window(id, || {
                HOST.with(|slot| slot.borrow_mut().as_mut().expect("host").render())
            });
            pump();
            assert!(gtk_window_get_focus(window).is_null());
            assert_eq!(events(), ["notes false"]);
            gtk_widget_destroy(window);
        }
    }

    #[test]
    fn declared_fields_offer_keys_and_focus() {
        gtk_test(keys_focus_and_surfaces_reach_the_application);
    }
}
