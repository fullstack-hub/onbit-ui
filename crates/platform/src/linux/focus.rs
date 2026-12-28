use super::*;

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_idle_add_full(
        priority: i32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_editable_select_region(editable: Ptr, start: i32, end: i32);
    fn gtk_editable_set_position(editable: Ptr, position: i32);
}

/// Show a window. GTK focuses the first control of a window that has no focus,
/// where a surface or the application would otherwise get the keys. Only a
/// dialog keeps that.
pub(super) unsafe fn show(window: Ptr, show: unsafe extern "C" fn(Ptr)) {
    let focused = !gtk_window_get_focus(window).is_null();
    show(window);
    if !focused && !screen_gaps::is_dialog(window) {
        gtk_window_set_focus(window, null_mut());
    }
}

pub(super) unsafe fn schedule() {
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    g_idle_add_full(100, apply_later, id, None);
}

unsafe extern "C" fn apply_later(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        if !apply() {
            g_timeout_add(16, apply_later, data);
        }
    });
    0
}

/// The widget that takes the keyboard for an item.
unsafe fn target(host: &Host, item: usize) -> Ptr {
    // No widget holds the keyboard while a surface does.
    if host.ui.takes_keyboard(item) {
        return null_mut();
    }
    let widget = host.widgets[item];
    if matches!(host.ui.items[item].kind, Kind::Tree(_) | Kind::TextArea) {
        gtk_bin_get_child(widget)
    } else {
        widget
    }
}

/// Apply the pending request. False while the host is busy.
pub(super) unsafe fn apply() -> bool {
    let found = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let Some(host) = slot.as_ref() else {
            return Some(None);
        };
        let Some(request) = crate::focus::take() else {
            return Some(None);
        };
        if request.targets_window() {
            return Some(Some((request, host.window, null_mut(), None, None)));
        }
        let Some((item, scroll)) = crate::focus::resolve(&host.ui, &request) else {
            return Some(None);
        };
        let area = scroll.map(|(area, offset)| (host.areas[area], offset));
        let kind = host.ui.items[item].kind.clone();
        Some(Some((
            request,
            host.window,
            target(host, item),
            Some(kind),
            area,
        )))
    });
    let Some(found) = found else {
        return false;
    };
    let Some((request, window, widget, kind, area)) = found else {
        return true;
    };
    let already = gtk_window_get_focus(window) == widget;
    // Keep the composition and the selection of the control that has both.
    if already && !request.select_all {
        return true;
    }
    events::commit_marked();
    if let Some((area, offset)) = area {
        area.move_to(offset);
    }
    if widget.is_null() {
        gtk_window_set_focus(window, null_mut());
    } else {
        // Leaving a native editor commits what it composes.
        g_object_ref(widget);
        pointer::gtk_widget_grab_focus(widget);
        match kind.as_ref() {
            Some(Kind::Field(_)) if request.select_all => gtk_editable_select_region(widget, 0, -1),
            Some(Kind::Field(_)) => gtk_editable_set_position(widget, -1),
            Some(Kind::TextArea) => editing::select(widget, request.select_all),
            _ => {}
        }
        g_object_unref(widget);
    }
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            host.commit_fields();
            host.render();
        }
    });
    true
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_events_pending() -> i32;
        fn gtk_main_iteration() -> i32;
        fn gtk_widget_hide(widget: Ptr);
        fn gtk_window_get_resizable(window: Ptr) -> i32;
        fn gtk_editable_get_selection_bounds(e: Ptr, start: *mut i32, end: *mut i32) -> i32;
        fn gtk_widget_get_tooltip_text(widget: Ptr) -> *mut std::ffi::c_char;
    }

    #[derive(Default)]
    struct Data {
        requests: RefCell<Vec<FocusRequest>>,
        fixed: std::cell::Cell<bool>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn window_limits(&self) -> WindowLimits {
            WindowLimits::new()
                .min_size(400, 300)
                .resizable(!self.0.fixed.get())
        }
        fn take_focus_request(&mut self) -> Option<FocusRequest> {
            self.0.requests.borrow_mut().pop()
        }
        fn title(&self) -> &str {
            "Focus"
        }
        fn size(&self) -> (i32, i32) {
            (420, 320)
        }
        fn value(&self, _: &str) -> &str {
            "1234"
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.tooltip("License key", |ui| {
                ui.field([0, 0, 200, 34], "Key", "key", false);
            });
            ui.button(
                [0, 40, 200, 32],
                "Save",
                Action::none().id("save"),
                Button::Normal,
            );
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

    unsafe fn render(window: Ptr) {
        let id = WINDOWS
            .with(|windows| windows.id_for_native(window as usize))
            .expect("window");
        in_window(id, || {
            HOST.with(|slot| slot.borrow_mut().as_mut().expect("host").render())
        });
        pump();
    }

    /// Run by the test that owns the GTK thread.
    pub(crate) fn focus_tooltips_and_limits_reach_the_widgets() {
        unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
            let data = Rc::new(Data::default());
            let window = insert_window(Box::new(Model(data.clone())), false);
            let id = WINDOWS
                .with(|windows| windows.id_for_native(window as usize))
                .expect("window");
            let (entry, button) = in_window(id, || {
                HOST.with(|slot| {
                    let slot = slot.borrow();
                    let host = slot.as_ref().expect("host");
                    (host.widgets[0], host.widgets[1])
                })
            })
            .expect("scope");
            let tip = gtk_widget_get_tooltip_text(entry);
            assert_eq!(CStr::from_ptr(tip).to_str(), Ok("License key"));
            g_free(tip.cast());
            let selection = || {
                let (mut start, mut end) = (0, 0);
                gtk_editable_get_selection_bounds(entry, &mut start, &mut end);
                (start, end)
            };
            data.requests.borrow_mut().push(FocusRequest::new("key"));
            render(window);
            assert_eq!(gtk_window_get_focus(window), entry);
            assert_eq!(selection(), (4, 4));
            let all = FocusRequest::new("key").select_all();
            data.requests.borrow_mut().push(all);
            render(window);
            assert_eq!(selection(), (0, 4));
            data.requests.borrow_mut().push(FocusRequest::new("save"));
            data.requests.borrow_mut().reverse();
            render(window);
            assert_eq!(gtk_window_get_focus(window), button);
            assert_eq!(gtk_window_get_resizable(window), 1);
            data.fixed.set(true);
            render(window);
            assert_eq!(gtk_window_get_resizable(window), 0);
            data.fixed.set(false);
            render(window);
            assert_eq!(gtk_window_get_resizable(window), 1);
            // The requested focus stays. Without one no control gets the keys.
            data.requests.borrow_mut().push(FocusRequest::new("save"));
            render(window);
            show(window, gtk_widget_show_all);
            assert_eq!(gtk_window_get_focus(window), button);
            gtk_widget_hide(window);
            gtk_window_set_focus(window, null_mut());
            show(window, gtk_widget_show_all);
            assert!(gtk_window_get_focus(window).is_null());
            pump();
            assert!(gtk_window_get_focus(window).is_null());
            gtk_widget_hide(window);
            screen_gaps::dialog_role(window);
            show(window, gtk_widget_show_all);
            assert!(!gtk_window_get_focus(window).is_null());
            gtk_widget_destroy(window);
        }
    }
}
