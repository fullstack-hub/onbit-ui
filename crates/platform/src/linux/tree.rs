use super::*;
use onbit_core::data::{Tree, TreeNode};
use std::ffi::c_uint;

#[repr(C)]
#[derive(Default)]
struct Iter {
    stamp: i32,
    data: [Ptr; 3],
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_tree_store_newv(columns: i32, types: *mut usize) -> Ptr;
    fn gtk_tree_store_append(store: Ptr, result: *mut Iter, parent: *const Iter);
    fn gtk_tree_store_set(store: Ptr, iter: *mut Iter, ...);
    fn gtk_tree_model_get_path(model: Ptr, iter: *mut Iter) -> Ptr;
    fn gtk_tree_model_get(model: Ptr, iter: *mut Iter, ...);
    fn gtk_tree_path_free(path: Ptr);
    fn gtk_tree_view_new_with_model(model: Ptr) -> Ptr;
    fn gtk_tree_view_set_headers_visible(view: Ptr, visible: i32);
    fn gtk_tree_view_column_new() -> Ptr;
    fn gtk_tree_view_append_column(view: Ptr, col: Ptr) -> i32;
    fn gtk_tree_view_column_pack_start(col: Ptr, renderer: Ptr, expand: i32);
    fn gtk_tree_view_column_add_attribute(col: Ptr, renderer: Ptr, key: Str, index: i32);
    fn gtk_tree_view_get_selection(view: Ptr) -> Ptr;
    fn gtk_tree_selection_get_selected(selection: Ptr, model: *mut Ptr, iter: *mut Iter) -> i32;
    fn gtk_tree_view_expand_row(view: Ptr, path: Ptr, open_all: i32) -> i32;
    fn gtk_cell_renderer_text_new() -> Ptr;
    fn gtk_cell_renderer_pixbuf_new() -> Ptr;
    fn gtk_scrolled_window_set_shadow_type(window: Ptr, shadow: c_uint);
    #[cfg(feature = "diagnostics")]
    fn gtk_tree_path_new_from_string(path: Str) -> Ptr;
    #[cfg(feature = "diagnostics")]
    fn gtk_tree_view_row_expanded(view: Ptr, path: Ptr) -> i32;
    #[cfg(feature = "diagnostics")]
    fn gtk_tree_selection_select_path(selection: Ptr, path: Ptr);
    #[cfg(feature = "diagnostics")]
    fn gtk_bin_get_child(widget: Ptr) -> Ptr;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_free(data: Ptr);
}

unsafe fn append(
    store: Ptr,
    parent: *const Iter,
    nodes: &[TreeNode<String>],
    model: &Tree,
    expanded: &mut Vec<Ptr>,
) {
    for node in nodes {
        let mut iter = Iter::default();
        gtk_tree_store_append(store, &mut iter, parent);
        let label = c(&node.label);
        let key = c(&node.key);
        let icon = if node.children.is_empty() {
            c"text-x-generic-symbolic"
        } else {
            c"folder-symbolic"
        };
        gtk_tree_store_set(
            store,
            &mut iter,
            0,
            label.as_ptr(),
            1,
            key.as_ptr(),
            2,
            icon.as_ptr(),
            -1_i32,
        );
        if model.expanded.contains(&node.key) {
            expanded.push(gtk_tree_model_get_path(store, &mut iter));
        }
        append(store, &iter, &node.children, model, expanded);
    }
}

pub(super) unsafe fn create(label: &str, model: &Tree) -> Ptr {
    // G_TYPE_STRING is a fundamental GType (16 << 2).
    let store = gtk_tree_store_newv(3, [64_usize; 3].as_mut_ptr());
    let view = gtk_tree_view_new_with_model(store);
    gtk_tree_view_set_headers_visible(view, 0);
    let column = gtk_tree_view_column_new();
    let icon = gtk_cell_renderer_pixbuf_new();
    let text = gtk_cell_renderer_text_new();
    gtk_tree_view_column_pack_start(column, icon, 0);
    gtk_tree_view_column_pack_start(column, text, 1);
    gtk_tree_view_column_add_attribute(column, icon, c"icon-name".as_ptr(), 2);
    gtk_tree_view_column_add_attribute(column, text, c"text".as_ptr(), 0);
    gtk_tree_view_append_column(view, column);
    let mut expanded = Vec::new();
    append(store, std::ptr::null(), &model.roots, model, &mut expanded);
    for path in expanded {
        gtk_tree_view_expand_row(view, path, 0);
        gtk_tree_path_free(path);
    }
    g_object_unref(store);
    atk_object_set_name(gtk_widget_get_accessible(view), c(label).as_ptr());

    let scroll = gtk_scrolled_window_new(null_mut(), null_mut());
    gtk_scrolled_window_set_shadow_type(scroll, 1);
    indicators::watch(scroll);
    gtk_container_add(scroll, view);
    gtk_widget_show(view);
    g_signal_connect_data(
        gtk_tree_view_get_selection(view),
        c"changed".as_ptr(),
        selected as *const c_void,
        scroll,
        null_mut(),
        0,
    );
    scroll
}

unsafe extern "C" fn selected(selection: Ptr, scroll: Ptr) {
    let mut store = null_mut();
    let mut iter = Iter::default();
    if gtk_tree_selection_get_selected(selection, &mut store, &mut iter) == 0 {
        return;
    }
    let mut key: *mut c_char = null_mut();
    gtk_tree_model_get(store, &mut iter, 1, &mut key as *mut *mut c_char, -1_i32);
    if key.is_null() {
        return;
    }
    let text = CStr::from_ptr(key).to_string_lossy().into_owned();
    g_free(key.cast());

    in_widget(scroll, || {
        HOST.with(|host| {
            let Ok(mut holder) = host.try_borrow_mut() else {
                return;
            };
            let Some(h) = holder.as_mut() else {
                return;
            };
            let Some(i) = h.widgets.iter().position(|&widget| widget == scroll) else {
                return;
            };
            let Kind::Tree(_) = h.ui.items[i].kind else {
                return;
            };
            let event = h.ui.items[i]
                .event()
                .with(onbit_core::Input::Tree(text, None));
            h.commit_fields();
            h.model.dispatch(&event);
            h.dispatched += 1;
            g_object_ref(scroll);
            h.render();
            g_object_unref(scroll);
        })
    });
}

#[cfg(feature = "diagnostics")]
pub(super) unsafe fn is_tree(scroll: Ptr) -> bool {
    let view = gtk_bin_get_child(scroll);
    !view.is_null() && !gtk_widget_get_accessible(view).is_null()
}

#[cfg(feature = "diagnostics")]
pub(super) unsafe fn verify_selection_keeps_expansion(scroll: Ptr) {
    let view = gtk_bin_get_child(scroll);
    let folder = gtk_tree_path_new_from_string(c"1".as_ptr());
    let file = gtk_tree_path_new_from_string(c"1:0".as_ptr());
    assert_eq!(gtk_tree_view_expand_row(view, folder, 0), 1);
    g_object_ref(view);
    gtk_tree_selection_select_path(gtk_tree_view_get_selection(view), file);
    assert_eq!(
        gtk_bin_get_child(scroll),
        view,
        "tree was replaced on selection"
    );
    assert_ne!(
        gtk_tree_view_row_expanded(view, folder),
        0,
        "tree collapsed on selection"
    );
    let mut store = null_mut();
    let mut iter = Iter::default();
    assert_ne!(
        gtk_tree_selection_get_selected(gtk_tree_view_get_selection(view), &mut store, &mut iter),
        0,
        "tree lost its selection during the update",
    );
    g_object_unref(view);
    gtk_tree_path_free(file);
    gtk_tree_path_free(folder);
}
