//! `Application::edit` while the user types. GTK's `changed` signals carry only
//! committed text. They arrive in the middle of an edit, before the caret has
//! moved and twice when a selection is replaced, so the text is read once the
//! event loop is idle again.
use super::editing::Iter;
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
    fn gtk_bin_get_child(bin: Ptr) -> Ptr;
    fn gtk_editable_get_selection_bounds(editable: Ptr, start: *mut i32, end: *mut i32) -> i32;
    fn gtk_editable_select_region(editable: Ptr, start: i32, end: i32);
    fn gtk_text_view_get_buffer(view: Ptr) -> Ptr;
    fn gtk_text_buffer_get_insert(buffer: Ptr) -> Ptr;
    fn gtk_text_buffer_get_selection_bound(buffer: Ptr) -> Ptr;
    fn gtk_text_buffer_get_iter_at_mark(buffer: Ptr, iter: *mut Iter, mark: Ptr);
    fn gtk_text_buffer_get_iter_at_offset(buffer: Ptr, iter: *mut Iter, offset: i32);
    fn gtk_text_iter_get_offset(iter: *const Iter) -> i32;
    fn gtk_text_buffer_select_range(buffer: Ptr, insert: *const Iter, bound: *const Iter);
}

pub(super) unsafe fn schedule() {
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    g_idle_add_full(100, report, id, None);
}

/// Report the changes of a text area.
pub(super) unsafe fn watch(widget: Ptr) {
    let view = gtk_bin_get_child(widget);
    g_signal_connect_data(
        gtk_text_view_get_buffer(view),
        c"changed".as_ptr(),
        area_changed as *const c_void,
        view,
        null_mut(),
        0,
    );
}

unsafe extern "C" fn area_changed(_: Ptr, view: Ptr) {
    in_widget(view, || {
        HOST.with(|slot| {
            // A render that replaces the text holds the host.
            let Ok(borrow) = slot.try_borrow_mut() else {
                return;
            };
            let Some(host) = borrow.as_ref() else { return };
            let chosen = host.fields.iter().any(|&i| {
                let item = &host.ui.items[i];
                matches!(item.kind, Kind::TextArea)
                    && gtk_bin_get_child(host.widgets[i]) == view
                    && host.ui.edits_while_typing(&item.action)
            });
            if chosen {
                schedule();
            }
        })
    });
}

unsafe extern "C" fn report(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            let Ok(mut borrow) = slot.try_borrow_mut() else {
                g_timeout_add(16, report, data);
                return;
            };
            let Some(host) = borrow.as_mut() else { return };
            let mut edits = Vec::new();
            for &i in &host.fields {
                let item = &host.ui.items[i];
                if !host.ui.edits_while_typing(&item.action) {
                    continue;
                }
                let widget = host.widgets[i];
                let text = if matches!(item.kind, Kind::TextArea) {
                    editing::text(widget)
                } else {
                    CStr::from_ptr(gtk_entry_get_text(widget))
                        .to_string_lossy()
                        .into_owned()
                };
                if fields::replaced(widget, &text) && text != host.model.value(&item.action) {
                    edits.push((item.action.clone(), text));
                }
            }
            if edits.is_empty() {
                return;
            }
            for (key, text) in edits {
                host.model.edit(&key, text);
            }
            host.render();
        })
    });
    0
}

/// The caret and selection bound in `new`, counted in characters.
fn carets(old: &str, new: &str, selection: (i32, i32)) -> (i32, i32) {
    let old: Vec<char> = old.chars().collect();
    let new: Vec<char> = new.chars().collect();
    let map = |at: i32| crate::typing::caret(&old, &new, at.max(0) as usize) as i32;
    (map(selection.0), map(selection.1))
}

pub(super) unsafe fn replace_entry(widget: Ptr, value: &str) {
    let old = CStr::from_ptr(gtk_entry_get_text(widget))
        .to_string_lossy()
        .into_owned();
    let (mut start, mut end) = (0, 0);
    gtk_editable_get_selection_bounds(widget, &mut start, &mut end);
    gtk_entry_set_text(widget, c(value).as_ptr());
    let (start, end) = carets(&old, value, (start, end));
    gtk_editable_select_region(widget, start, end);
}

pub(super) unsafe fn replace_area(widget: Ptr, value: &str) {
    let old = editing::text(widget);
    if old == value {
        return;
    }
    let buffer = gtk_text_view_get_buffer(gtk_bin_get_child(widget));
    let offset = |mark| {
        let mut iter = Iter::default();
        gtk_text_buffer_get_iter_at_mark(buffer, &mut iter, mark);
        gtk_text_iter_get_offset(&iter)
    };
    let selection = (
        offset(gtk_text_buffer_get_insert(buffer)),
        offset(gtk_text_buffer_get_selection_bound(buffer)),
    );
    editing::set_text(widget, value);
    let (insert, bound) = carets(&old, value, selection);
    let (mut at, mut to) = (Iter::default(), Iter::default());
    gtk_text_buffer_get_iter_at_offset(buffer, &mut at, insert);
    gtk_text_buffer_get_iter_at_offset(buffer, &mut to, bound);
    gtk_text_buffer_select_range(buffer, &at, &to);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typing::fixture::{Data, Model};

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_events_pending() -> i32;
        fn gtk_main_iteration() -> i32;
        fn gtk_window_get_focus(window: Ptr) -> Ptr;
        fn gtk_editable_insert_text(editable: Ptr, text: Str, length: i32, at: *mut i32);
        fn gtk_editable_set_position(editable: Ptr, position: i32);
        fn gtk_editable_get_position(editable: Ptr) -> i32;
        fn gtk_text_buffer_insert_at_cursor(buffer: Ptr, text: Str, length: i32);
    }

    unsafe fn pump() {
        for _ in 0..20 {
            while gtk_events_pending() != 0 {
                gtk_main_iteration();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    unsafe fn insert(entry: Ptr, text: &str, mut at: i32) {
        gtk_editable_set_position(entry, at);
        gtk_editable_insert_text(entry, c(text).as_ptr(), -1, &mut at);
        gtk_editable_set_position(entry, at);
        pump();
    }

    unsafe fn text(entry: Ptr) -> String {
        CStr::from_ptr(gtk_entry_get_text(entry))
            .to_string_lossy()
            .into_owned()
    }

    fn typing_reaches_the_model() {
        unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
            let data = std::rc::Rc::new(Data::default());
            let model = Model {
                data: data.clone(),
                ..Default::default()
            };
            let window = insert_window(Box::new(model), false);
            let id = WINDOWS
                .with(|windows| windows.id_for_native(window as usize))
                .expect("window");
            let [upper, code, plain, notes] = in_window(id, || {
                HOST.with(|slot| {
                    let slot = slot.borrow();
                    let widgets = &slot.as_ref().expect("host").widgets;
                    [widgets[0], widgets[1], widgets[2], widgets[3]]
                })
            })
            .expect("scope");
            let edits = || data.edits.take();
            let pair = |key: &str, value: &str| (key.to_owned(), value.to_owned());

            insert(plain, "kept", 0);
            assert!(edits().is_empty());

            insert(upper, "ab", 0);
            assert_eq!(edits(), [pair("upper", "ab")]);
            assert_eq!(text(upper), "AB");
            assert_eq!(gtk_editable_get_position(upper), 2);
            insert(upper, "x", 1);
            assert_eq!(text(upper), "AXB");
            assert_eq!(gtk_editable_get_position(upper), 2);
            edits();
            assert_eq!(text(plain), "kept");

            insert(code, "123", 0);
            assert_eq!(edits(), [pair("code", "123")]);
            assert_ne!(gtk_window_get_focus(window), plain);
            insert(code, "45", 3);
            assert_eq!(edits().first(), Some(&pair("code", "12345")));
            assert_eq!(text(code), "1234");
            assert_eq!(gtk_window_get_focus(window), plain);
            edits();

            let buffer = gtk_text_view_get_buffer(gtk_bin_get_child(notes));
            gtk_text_buffer_insert_at_cursor(buffer, c("note").as_ptr(), -1);
            pump();
            assert_eq!(edits(), [pair("notes", "note")]);
            assert_eq!(editing::text(notes), "NOTE");
            let mut at = Iter::default();
            gtk_text_buffer_get_iter_at_mark(buffer, &mut at, gtk_text_buffer_get_insert(buffer));
            assert_eq!(gtk_text_iter_get_offset(&at), 4);
            gtk_widget_destroy(window);
        }
    }

    #[test]
    fn chosen_fields_report_while_typing() {
        gtk_test(typing_reaches_the_model);
    }
}
