use super::*;
use std::collections::VecDeque;

// GtkTextIter is an opaque value type with a public C layout.
#[derive(Default)]
#[repr(C)]
pub(super) struct Iter {
    pointer_prefix: [Ptr; 2],
    int_prefix: [i32; 6],
    pointer_middle: [Ptr; 2],
    int_suffix: [i32; 3],
    pointer_suffix: Ptr,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_editable_select_region(editable: Ptr, start: i32, end: i32);
    fn gtk_editable_get_editable(editable: Ptr) -> i32;
    fn gtk_entry_get_visibility(entry: Ptr) -> i32;
    fn gtk_text_view_new() -> Ptr;
    fn gtk_text_view_set_left_margin(view: Ptr, margin: i32);
    fn gtk_text_view_set_right_margin(view: Ptr, margin: i32);
    fn gtk_text_view_set_top_margin(view: Ptr, margin: i32);
    fn gtk_text_view_set_wrap_mode(view: Ptr, wrap_mode: i32);
    fn gtk_text_view_get_buffer(view: Ptr) -> Ptr;
    fn gtk_text_buffer_set_text(buffer: Ptr, text: Str, len: i32);
    #[cfg(feature = "diagnostics")]
    fn gtk_text_buffer_insert_at_cursor(buffer: Ptr, text: Str, len: i32);
    #[cfg(feature = "diagnostics")]
    fn gtk_text_buffer_begin_user_action(buffer: Ptr);
    #[cfg(feature = "diagnostics")]
    fn gtk_text_buffer_end_user_action(buffer: Ptr);
    fn gtk_text_buffer_get_iter_at_mark(buffer: Ptr, iter: *mut Iter, mark: Ptr);
    fn gtk_text_buffer_get_iter_at_offset(buffer: Ptr, iter: *mut Iter, offset: i32);
    fn gtk_text_buffer_get_char_count(buffer: Ptr) -> i32;
    fn gtk_text_buffer_get_insert(buffer: Ptr) -> Ptr;
    fn gtk_text_buffer_get_selection_bound(buffer: Ptr) -> Ptr;
    fn gtk_text_iter_get_offset(iter: *const Iter) -> i32;
    fn gtk_text_buffer_select_range(buffer: Ptr, insert: *const Iter, bound: *const Iter);
    fn gtk_bin_get_child(bin: Ptr) -> Ptr;
    fn gtk_text_buffer_get_start_iter(buffer: Ptr, iter: *mut Iter);
    fn gtk_text_buffer_get_end_iter(buffer: Ptr, iter: *mut Iter);
    fn gtk_scrolled_window_set_policy(view: Ptr, h: i32, v: i32);
    fn gtk_scale_new_with_range(orientation: i32, min: f64, max: f64, step: f64) -> Ptr;
    fn gtk_scale_set_draw_value(scale: Ptr, draw: i32);
    pub(super) fn gtk_range_set_value(range: Ptr, value: f64);
    fn gtk_range_get_value(range: Ptr) -> f64;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_get(object: Ptr, property: Str, ...);
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_free(value: Ptr);
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_keyval(event: Ptr, key: *mut u32) -> i32;
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
}

const HISTORY: &CStr = c"onbit-text-history";

#[derive(Default)]
struct History {
    previous: VecDeque<Snapshot>,
    next: Vec<Snapshot>,
    pending: Option<Snapshot>,
    restoring: bool,
    composing: bool,
}

struct Snapshot {
    text: String,
    cursor: i32,
    selection: i32,
}

/// Select all of a text view, or put the caret after its last character.
pub(super) unsafe fn select(text_view: Ptr, all: bool) {
    let buffer = gtk_text_view_get_buffer(text_view);
    let (mut start, mut end) = (Iter::default(), Iter::default());
    gtk_text_buffer_get_start_iter(buffer, &mut start);
    gtk_text_buffer_get_end_iter(buffer, &mut end);
    let from = if all { &start } else { &end };
    gtk_text_buffer_select_range(buffer, &end, from);
}

unsafe fn buffer(view: Ptr) -> Ptr {
    gtk_text_view_get_buffer(gtk_bin_get_child(view))
}

pub(super) unsafe fn owns_focus(view: Ptr, focus: Ptr) -> bool {
    gtk_bin_get_child(view) == focus
}

unsafe fn history(buffer: Ptr) -> *mut History {
    g_object_get_data(buffer, HISTORY.as_ptr()).cast()
}

unsafe fn read(buffer: Ptr) -> String {
    let mut value: Str = std::ptr::null();
    g_object_get(
        buffer,
        c"text".as_ptr(),
        &mut value,
        std::ptr::null::<c_char>(),
    );
    if value.is_null() {
        String::new()
    } else {
        let text = CStr::from_ptr(value).to_string_lossy().into_owned();
        g_free(value.cast_mut().cast());
        text
    }
}

unsafe fn snapshot(buffer: Ptr) -> Snapshot {
    let offset = |mark| {
        let mut iter = Iter::default();
        gtk_text_buffer_get_iter_at_mark(buffer, &mut iter, mark);
        gtk_text_iter_get_offset(&iter)
    };
    Snapshot {
        text: read(buffer),
        cursor: offset(gtk_text_buffer_get_insert(buffer)),
        selection: offset(gtk_text_buffer_get_selection_bound(buffer)),
    }
}

unsafe fn restore(buffer: Ptr, snapshot: Snapshot) {
    gtk_text_buffer_set_text(buffer, c(&snapshot.text).as_ptr(), -1);
    let (mut cursor, mut bound) = (Iter::default(), Iter::default());
    gtk_text_buffer_get_iter_at_offset(buffer, &mut cursor, snapshot.cursor);
    gtk_text_buffer_get_iter_at_offset(buffer, &mut bound, snapshot.selection);
    gtk_text_buffer_select_range(buffer, &cursor, &bound);
}

unsafe extern "C" fn begin_action(buffer: Ptr, _: Ptr) {
    let state = history(buffer);
    if !(*state).restoring {
        (*state).pending = Some(snapshot(buffer));
    }
}

unsafe extern "C" fn end_action(buffer: Ptr, _: Ptr) {
    finish_action(history(buffer), &read(buffer));
}

unsafe fn finish_action(state: *mut History, text: &str) {
    if let Some(previous) = (*state).pending.take()
        && previous.text != text
    {
        (*state).next.clear();
        (*state).previous.push_back(previous);
        let mut size = (*state)
            .previous
            .iter()
            .map(|snapshot| snapshot.text.len())
            .sum::<usize>();
        while (*state).previous.len() > 1
            && ((*state).previous.len() > 64 || size > 2 * 1024 * 1024)
        {
            size -= (*state).previous.pop_front().unwrap().text.len();
        }
    }
}

unsafe extern "C" fn free_history(state: Ptr) {
    drop(Box::from_raw(state.cast::<History>()));
}

unsafe fn entry_snapshot(entry: Ptr) -> Snapshot {
    let (mut cursor, mut selection) = (0, 0);
    g_object_get(
        entry,
        c"cursor-position".as_ptr(),
        &mut cursor,
        c"selection-bound".as_ptr(),
        &mut selection,
        std::ptr::null::<c_char>(),
    );
    Snapshot {
        text: read(entry),
        cursor,
        selection,
    }
}

unsafe fn restore_entry(entry: Ptr, value: Snapshot) {
    gtk_entry_set_text(entry, c(&value.text).as_ptr());
    gtk_editable_select_region(entry, value.selection, value.cursor);
}

// GtkEntry groups the deletion and insertion of a replacement into one
// 'changed' signal. Keep the selection from before the first mutation.
unsafe fn begin_entry(entry: Ptr) {
    let state = history(entry);
    if !(*state).restoring && (*state).pending.is_none() && gtk_entry_get_visibility(entry) != 0 {
        (*state).pending = Some(entry_snapshot(entry));
    }
}

unsafe extern "C" fn inserting(entry: Ptr, _: Str, _: i32, _: *mut i32, _: Ptr) {
    begin_entry(entry);
}

unsafe extern "C" fn deleting(entry: Ptr, _: i32, _: i32, _: Ptr) {
    begin_entry(entry);
}

unsafe extern "C" fn entry_changed(entry: Ptr, _: Ptr) {
    let state = history(entry);
    if (*state).pending.is_some() {
        finish_action(
            state,
            &CStr::from_ptr(gtk_entry_get_text(entry)).to_string_lossy(),
        );
    }
}

pub(super) unsafe fn watch_entry(entry: Ptr) {
    attach_history(entry);
    for (signal, callback) in [
        (c"insert-text", inserting as *const c_void),
        (c"delete-text", deleting as *const c_void),
        (c"changed", entry_changed as *const c_void),
        (c"preedit-changed", preedit_changed as *const c_void),
        (c"key-press-event", undo_key as *const c_void),
    ] {
        g_signal_connect_data(entry, signal.as_ptr(), callback, null_mut(), null_mut(), 0);
    }
}

pub(super) unsafe fn set_entry(entry: Ptr, value: &str) {
    let state = history(entry);
    if !state.is_null() {
        *state = History {
            restoring: true,
            ..History::default()
        };
    }
    gtk_entry_set_text(entry, c(value).as_ptr());
    if !state.is_null() {
        (*state).restoring = false;
    }
}

// These handlers are only connected to watched entries and text views.
unsafe fn editor(view: Ptr) -> Ptr {
    if history(view).is_null() {
        gtk_text_view_get_buffer(view)
    } else {
        view
    }
}

unsafe extern "C" fn preedit_changed(view: Ptr, text: Str, _: Ptr) {
    let buffer = editor(view);
    (*history(buffer)).composing = !text.is_null() && *text != 0;
}

/// Whether there is neither text nor a composition.
pub(super) unsafe fn blank(view: Ptr) -> bool {
    let buffer = gtk_text_view_get_buffer(view);
    gtk_text_buffer_get_char_count(buffer) == 0 && !(*history(buffer)).composing
}

unsafe extern "C" fn undo_key(view: Ptr, event: Ptr, _: Ptr) -> i32 {
    let (mut key, mut modifiers) = (0, 0);
    if gdk_event_get_keyval(event, &mut key) == 0 || gdk_event_get_state(event, &mut modifiers) == 0
    {
        return 0;
    }
    const SHIFT: u32 = 1;
    const CONTROL: u32 = 1 << 2;
    const ALT: u32 = 1 << 3;
    if modifiers & (CONTROL | ALT) != CONTROL || !matches!(key, 89 | 90 | 121 | 122) {
        return 0;
    }
    let buffer = editor(view);
    let state = history(buffer);
    if (*state).composing {
        return 0;
    }
    let redo = matches!(key, 89 | 121) || modifiers & SHIFT != 0;
    if view == buffer {
        undo_entry(view, redo);
    } else {
        undo_buffer(buffer, redo);
    }
    1
}

unsafe fn undo_buffer(buffer: Ptr, redo: bool) {
    undo(buffer, redo, snapshot, restore);
}

pub(super) unsafe fn undo_entry(entry: Ptr, redo: bool) {
    if gtk_entry_get_visibility(entry) != 0 && gtk_editable_get_editable(entry) != 0 {
        undo(entry, redo, entry_snapshot, restore_entry);
    }
}

unsafe fn undo(
    buffer: Ptr,
    redo: bool,
    snapshot: unsafe fn(Ptr) -> Snapshot,
    restore: unsafe fn(Ptr, Snapshot),
) {
    let state = history(buffer);
    if state.is_null() || (*state).restoring || (*state).composing {
        return;
    }
    let replacement = if redo {
        (*state).next.pop()
    } else {
        (*state).previous.pop_back()
    };
    if let Some(replacement) = replacement {
        let current = snapshot(buffer);
        if redo {
            (*state).previous.push_back(current);
        } else {
            (*state).next.push(current);
        }
        g_object_ref(buffer);
        (*state).restoring = true;
        restore(buffer, replacement);
        (*state).restoring = false;
        g_object_unref(buffer);
    }
}

/// Undo or redo in a focused `GtkTextView`.
pub(super) unsafe fn undo_view(view: Ptr, redo: bool) {
    undo_buffer(gtk_text_view_get_buffer(view), redo);
}

pub(super) unsafe fn text(view: Ptr) -> String {
    read(buffer(view))
}

pub(super) unsafe fn set_text(view: Ptr, value: &str) {
    let buffer = buffer(view);
    let state = history(buffer);
    if read(buffer) != value {
        *state = History::default();
        gtk_text_buffer_set_text(buffer, c(value).as_ptr(), -1);
    }
}

unsafe fn attach_history(object: Ptr) {
    g_object_set_data_full(
        object,
        HISTORY.as_ptr(),
        Box::into_raw(Box::<History>::default()).cast(),
        free_history,
    );
}

pub(super) unsafe fn create(label: &str, value: &str) -> Ptr {
    let view = gtk_text_view_new();
    super::chrome_theme::watch_text_menu(view);
    gtk_text_view_set_left_margin(view, 8);
    gtk_text_view_set_right_margin(view, 8);
    gtk_text_view_set_top_margin(view, 6);
    // GTK_WRAP_WORD_CHAR, GTK_POLICY_NEVER and GTK_POLICY_AUTOMATIC.
    gtk_text_view_set_wrap_mode(view, 3);
    atk_object_set_name(gtk_widget_get_accessible(view), c(label).as_ptr());
    let buffer = gtk_text_view_get_buffer(view);
    attach_history(buffer);
    gtk_text_buffer_set_text(buffer, c(value).as_ptr(), -1);
    for (obj, signal, callback) in [
        (buffer, c"begin-user-action", begin_action as *const c_void),
        (buffer, c"end-user-action", end_action as *const c_void),
        (view, c"preedit-changed", preedit_changed as *const c_void),
        (view, c"key-press-event", undo_key as *const c_void),
    ] {
        g_signal_connect_data(obj, signal.as_ptr(), callback, null_mut(), null_mut(), 0);
    }
    let scroll = gtk_scrolled_window_new(null_mut(), null_mut());
    gtk_style_context_add_class(
        gtk_widget_get_style_context(scroll),
        c"onbit-text-area".as_ptr(),
    );
    gtk_scrolled_window_set_policy(scroll, 2, 1);
    indicators::watch(scroll);
    gtk_container_add(scroll, view);
    gtk_widget_show(view);
    scroll
}

pub(super) unsafe fn slider(range: forms::SliderRange, value: &str) -> Ptr {
    let slider = gtk_scale_new_with_range(0, f64::from(range.min()), f64::from(range.max()), 1.0);
    gtk_scale_set_draw_value(slider, 0);
    gtk_range_set_value(slider, f64::from(range.value(value)));
    g_signal_connect_data(
        slider,
        c"value-changed".as_ptr(),
        clicked as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    slider
}

pub(super) unsafe fn slider_value(widget: Ptr) -> i32 {
    gtk_range_get_value(widget).round() as i32
}

#[cfg(feature = "diagnostics")]
pub(super) unsafe fn verify_history(view: Ptr) {
    let original = text(view);
    let buffer = buffer(view);
    set_text(view, "");
    for part in ["첫 번째 줄", "\n두 번째 줄"] {
        gtk_text_buffer_begin_user_action(buffer);
        gtk_text_buffer_insert_at_cursor(buffer, c(part).as_ptr(), -1);
        gtk_text_buffer_end_user_action(buffer);
    }
    assert_eq!(text(view), "첫 번째 줄\n두 번째 줄");
    undo_buffer(buffer, false);
    assert_eq!(text(view), "첫 번째 줄");
    undo_buffer(buffer, false);
    assert!(text(view).is_empty());
    undo_buffer(buffer, true);
    undo_buffer(buffer, true);
    assert_eq!(text(view), "첫 번째 줄\n두 번째 줄");
    set_text(view, &original);
}
