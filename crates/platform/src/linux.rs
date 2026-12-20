//! GTK 3, linked to the system runtime. All signals run on the GTK main loop.
#![allow(unsafe_op_in_unsafe_fn)]
use naru_core::*;
mod diagnostics;
pub use diagnostics::{benchmark, verify};
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_void},
    ptr::null_mut,
};
type Ptr = *mut c_void;
type Str = *const c_char;
#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init(argc: Ptr, argv: Ptr);
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_window_new(kind: i32) -> Ptr;
    fn gtk_window_set_title(win: Ptr, t: Str);
    fn gtk_window_set_resizable(win: Ptr, flag: i32);
    fn gtk_window_set_position(win: Ptr, position: i32);
    fn gtk_scrolled_window_new(x: Ptr, y: Ptr) -> Ptr;
    fn gtk_fixed_new() -> Ptr;
    fn gtk_overlay_new() -> Ptr;
    fn gtk_overlay_add_overlay(overlay: Ptr, widget: Ptr);
    fn gtk_overlay_reorder_overlay(overlay: Ptr, widget: Ptr, index: i32);
    fn gtk_overlay_set_overlay_pass_through(overlay: Ptr, widget: Ptr, pass_through: i32);
    fn gtk_widget_get_parent_window(w: Ptr) -> Ptr;
    fn gtk_widget_show(w: Ptr);
    fn gtk_container_add(container: Ptr, widget: Ptr);
    fn gtk_widget_destroy(w: Ptr);
    fn gtk_widget_show_all(w: Ptr);
    fn gtk_widget_set_size_request(w: Ptr, width: i32, height: i32);
    fn gtk_widget_get_accessible(w: Ptr) -> Ptr;
    fn gtk_widget_get_style_context(w: Ptr) -> Ptr;
    fn gtk_style_context_add_provider(ctx: Ptr, provider: Ptr, priority: u32);
    fn gtk_css_provider_new() -> Ptr;
    fn gtk_css_provider_load_from_data(provider: Ptr, data: Str, n: isize, err: Ptr) -> i32;
    fn gtk_label_new(text: Str) -> Ptr;
    fn gtk_label_set_xalign(widget: Ptr, x: f32);
    fn gtk_label_set_ellipsize(widget: Ptr, mode: i32);
    fn gtk_button_new_with_label(text: Str) -> Ptr;
    fn gtk_check_button_new_with_label(text: Str) -> Ptr;
    fn gtk_toggle_button_get_active(widget: Ptr) -> i32;
    fn gtk_toggle_button_set_active(widget: Ptr, flag: i32);
    fn gtk_entry_new() -> Ptr;
    fn gtk_entry_set_text(w: Ptr, t: Str);
    fn gtk_entry_get_text(w: Ptr) -> Str;
    fn gtk_entry_set_placeholder_text(w: Ptr, t: Str);
    fn gtk_entry_set_visibility(w: Ptr, v: i32);
    fn gtk_entry_set_width_chars(w: Ptr, n: i32);
    fn gtk_progress_bar_new() -> Ptr;
    fn gtk_progress_bar_set_fraction(w: Ptr, n: f64);
    fn gtk_image_new_from_icon_name(t: Str, size: i32) -> Ptr;
    fn gtk_image_set_pixel_size(w: Ptr, n: i32);
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_window_raise(window: Ptr);
}
#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_object_set_name(object: Ptr, name: Str);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_ref(p: Ptr) -> Ptr;
    fn g_object_unref(p: Ptr);
    fn g_object_set_data_full(obj: Ptr, key: Str, data: Ptr, destroy: unsafe extern "C" fn(Ptr));
    fn g_object_get_data(obj: Ptr, key: Str) -> Ptr;
    fn g_signal_connect_data(
        obj: Ptr,
        signal: Str,
        callback: *const c_void,
        data: Ptr,
        destroy: Ptr,
        flags: u32,
    ) -> std::ffi::c_ulong;
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
struct Host {
    model: Box<dyn Application>,
    scroller: Ptr,
    overlay: Ptr,
    surface: Ptr,
    size: (i32, i32),
    ui: Ui,
    widgets: Vec<Ptr>,
    actions: HashMap<Ptr, usize>,
    fields: Vec<usize>,
    dispatched: usize,
    created: usize,
    full_rebuild: bool,
}
thread_local! {static HOST:RefCell<Option<Host>>=const{RefCell::new(None)};}
unsafe extern "C" fn quit(_: Ptr, _: Ptr) {
    gtk_main_quit();
}
unsafe extern "C" fn clicked(widget: Ptr, _: Ptr) {
    HOST.with(|host| {
        let Ok(mut borrow) = host.try_borrow_mut() else {
            return;
        };
        let Some(h) = borrow.as_mut() else { return };
        let Some(&index) = h.actions.get(&widget) else {
            return;
        };
        for &i in &h.fields {
            let key = &h.ui.items[i].action;
            let value = CStr::from_ptr(gtk_entry_get_text(h.widgets[i])).to_string_lossy();
            if value != h.model.value(key) {
                h.model.edit(key, value.into_owned());
            }
        }
        let action = h.ui.items[index].event();
        h.model.dispatch(&action);
        h.dispatched += 1;
        // The dispatched action may remove the GTK object emitting this signal.
        g_object_ref(widget);
        h.render();
        g_object_unref(widget);
    });
}

// GtkAllocation uses the same layout as GdkRectangle. The coordinates are owned
// by the child widget so GTK can query them synchronously while parenting it.
const RECT_KEY: &CStr = c"naru-widget-rect";
unsafe extern "C" fn free_rect(data: Ptr) {
    drop(Box::from_raw(data.cast::<[i32; 4]>()));
}
unsafe extern "C" fn child_position(_: Ptr, child: Ptr, out: *mut [i32; 4], _: Ptr) -> i32 {
    let rect = g_object_get_data(child, RECT_KEY.as_ptr()).cast::<[i32; 4]>();
    if rect.is_null() {
        return 0;
    }
    *out = *rect;
    1
}
unsafe fn css(w: Ptr, style: &str) {
    let p = gtk_css_provider_new();
    let data = c(&format!(
        "* {{ min-height: 0; min-width: 0; padding: 0; margin: 0; {style} }}"
    ));
    gtk_css_provider_load_from_data(p, data.as_ptr(), -1, null_mut());
    gtk_style_context_add_provider(gtk_widget_get_style_context(w), p, 800);
    g_object_unref(p);
}
fn icon(name: &str) -> &'static str {
    let n = name.trim_end_matches(".fill");
    match n {
        "folder" | "folder.open" => "folder",
        "gearshape" | "gear" => "preferences-system",
        "magnifyingglass" => "edit-find",
        "trash" => "user-trash",
        "star" => "starred",
        "person" | "person.crop.circle" => "avatar-default",
        "clock" => "document-open-recent",
        "network" | "globe" => "network-workgroup",
        "display" | "desktopcomputer" | "macmini" | "laptopcomputer" => "computer",
        "terminal" => "utilities-terminal",
        "photo" => "image-x-generic",
        "film" => "video-x-generic",
        "arrow.down.circle" => "folder-download",
        "arrow.up" => "go-up-symbolic",
        "sidebar.left" => "sidebar-show-symbolic",
        "rectangle.split.2x1" => "view-dual-symbolic",
        "info.circle" => "dialog-information-symbolic",
        "ellipsis.circle" => "view-more-symbolic",
        "plus" => "list-add",
        "lock" => "changes-prevent",
        "chevron.left" => "go-previous",
        "chevron.right" => "go-next",
        "cloud" => "folder-remote",
        "house" => "user-home",
        "xmark" => "window-close",
        _ => "text-x-generic",
    }
}
impl Host {
    unsafe fn create(&self, ui: &Ui, i: usize) -> Ptr {
        let item = &ui.items[i];
        let [_, _, w, h] = item.rect;
        let text = c(&item.text);
        let widget = match &item.kind {
            Kind::Box(fill, r) => {
                let v = gtk_label_new(c"".as_ptr());
                css(
                    v,
                    &format!("background: #{:06x}; border-radius: {r}px;", fill.rgb()),
                );
                v
            }
            Kind::Text(s) => {
                let v = gtk_label_new(text.as_ptr());
                gtk_label_set_xalign(v, 0.);
                gtk_label_set_ellipsize(v, 3);
                let (px, b, m) = s.font();
                css(
                    v,
                    &format!(
                        "font-size:{px}px; font-weight:{};font-family:{};color:#{:06x};",
                        if b { 700 } else { 400 },
                        if m { "monospace" } else { "sans-serif" },
                        s.rgb()
                    ),
                );
                v
            }
            Kind::Icon(name, _) => {
                let v = gtk_image_new_from_icon_name(c(icon(name)).as_ptr(), 1);
                gtk_image_set_pixel_size(v, w.min(h));
                v
            }
            Kind::Btn(style) => {
                let v = gtk_button_new_with_label(text.as_ptr());
                css(
                    v,
                    match style {
                        Button::Primary => "background:#2066d6;color:white;border-radius:6px;",
                        Button::Row | Button::Plain => {
                            "background:transparent;box-shadow:none;border:none;color:#202938;"
                        }
                        Button::Selected | Button::ActiveRow => {
                            "background:#d9e9ff;color:#165dca;border-radius:7px;border:none;"
                        }
                        Button::Danger => "color:#ba3442;",
                        _ => "",
                    },
                );
                g_signal_connect_data(
                    v,
                    c"clicked".as_ptr(),
                    clicked as *const c_void,
                    null_mut(),
                    null_mut(),
                    0,
                );
                v
            }
            Kind::Check(on) => {
                let v = gtk_check_button_new_with_label(text.as_ptr());
                gtk_toggle_button_set_active(v, *on as i32);
                g_signal_connect_data(
                    v,
                    c"clicked".as_ptr(),
                    clicked as *const c_void,
                    null_mut(),
                    null_mut(),
                    0,
                );
                v
            }
            Kind::Field(secret) => {
                let v = gtk_entry_new();
                gtk_entry_set_width_chars(v, 1);
                gtk_entry_set_visibility(v, (!*secret) as i32);
                gtk_entry_set_text(v, c(self.model.value(&item.action)).as_ptr());
                gtk_entry_set_placeholder_text(v, text.as_ptr());
                g_signal_connect_data(
                    v,
                    c"activate".as_ptr(),
                    clicked as *const c_void,
                    null_mut(),
                    null_mut(),
                    0,
                );
                v
            }
            Kind::Progress(p) => {
                let v = gtk_progress_bar_new();
                gtk_progress_bar_set_fraction(v, p.clamp(0., 1.));
                v
            }
        };
        if !item.action.is_empty() {
            let accessible = gtk_widget_get_accessible(widget);
            if !accessible.is_null() {
                atk_object_set_name(accessible, c(ui.accessible_name(i)).as_ptr());
            }
        }
        widget
    }

    unsafe fn render(&mut self) {
        let size = self.model.size();
        if self.size != size {
            let (width, height) = size;
            gtk_widget_set_size_request(self.scroller, width.min(1120), height.min(790));
            gtk_widget_set_size_request(self.surface, width, height);
            self.size = size;
        }

        let next = self.model.render();
        let reused = if self.full_rebuild {
            vec![None; next.items.len()]
        } else {
            next.reuse_from(&self.ui)
        };
        let mut keep = vec![false; self.widgets.len()];
        for i in reused.iter().flatten() {
            keep[*i] = true;
        }

        // Remove obsolete widgets before inserting replacements. Keep the
        // realized scroller and overlay mounted across all interactions.
        let mut stacked = Vec::with_capacity(next.items.len());
        for (&widget, retain) in self.widgets.iter().zip(keep) {
            if retain {
                stacked.push(widget);
            } else {
                gtk_widget_destroy(widget);
            }
        }

        self.fields.clear();
        self.actions.clear();
        let mut ordered = Vec::with_capacity(next.items.len());
        for (i, (item, old_index)) in next.items.iter().zip(reused).enumerate() {
            let widget = match old_index {
                Some(old) => {
                    let widget = self.widgets[old];
                    match item.kind {
                        Kind::Field(_) => {
                            let text = self.model.value(&item.action);
                            let native =
                                CStr::from_ptr(gtk_entry_get_text(widget)).to_string_lossy();
                            if text != native {
                                // Setting identical text cancels GTK's IME preedit.
                                gtk_entry_set_text(widget, c(text).as_ptr());
                            }
                        }
                        Kind::Check(on) if on != (gtk_toggle_button_get_active(widget) != 0) => {
                            gtk_toggle_button_set_active(widget, on as i32);
                        }
                        _ => {}
                    }
                    widget
                }
                None => {
                    let widget = self.create(&next, i);
                    self.created += 1;
                    g_object_set_data_full(
                        widget,
                        RECT_KEY.as_ptr(),
                        Box::into_raw(Box::new(item.rect)).cast(),
                        free_rect,
                    );
                    gtk_overlay_add_overlay(self.overlay, widget);
                    gtk_overlay_set_overlay_pass_through(
                        self.overlay,
                        widget,
                        i32::from(item.action.is_empty()),
                    );
                    gtk_widget_show(widget);
                    stacked.push(widget);
                    widget
                }
            };
            if matches!(item.kind, Kind::Field(_)) {
                self.fields.push(i);
            }
            if !item.action.is_empty() {
                self.actions.insert(widget, i);
            }
            ordered.push(widget);
        }

        if stacked != ordered {
            for (i, &widget) in ordered.iter().enumerate() {
                if stacked[i] == widget {
                    continue;
                }
                let from = i + stacked[i..].iter().position(|&w| w == widget).unwrap();
                // Moving toward the front does not unmap or reparent the child.
                gtk_overlay_reorder_overlay(self.overlay, widget, i as i32);
                stacked[i..=from].rotate_right(1);
            }
            // GTK 3 updates widget order and keyboard traversal separately
            // from the stacking order of the overlay's GDK child windows.
            for &widget in &ordered {
                let layer = gtk_widget_get_parent_window(widget);
                if !layer.is_null() {
                    gdk_window_raise(layer);
                }
            }
        }
        self.widgets = ordered;
        self.ui = next;
    }
}
unsafe fn open(model: impl Application + 'static) -> Ptr {
    gtk_init(null_mut(), null_mut());
    let window = gtk_window_new(0);
    gtk_window_set_title(window, c(model.title()).as_ptr());
    gtk_window_set_resizable(window, 1);
    gtk_window_set_position(window, 1);
    let scroller = gtk_scrolled_window_new(null_mut(), null_mut());
    let overlay = gtk_overlay_new();
    let surface = gtk_fixed_new();
    gtk_container_add(window, scroller);
    gtk_container_add(scroller, overlay);
    gtk_container_add(overlay, surface);
    g_signal_connect_data(
        overlay,
        c"get-child-position".as_ptr(),
        child_position as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    let mut h = Host {
        model: Box::new(model),
        scroller,
        overlay,
        surface,
        size: (0, 0),
        ui: Ui::default(),
        widgets: vec![],
        fields: vec![],
        actions: HashMap::new(),
        dispatched: 0,
        created: 0,
        full_rebuild: false,
    };
    h.render();
    HOST.with(|host| *host.borrow_mut() = Some(h));
    gtk_widget_show_all(window);
    window
}
pub fn run(model: impl Application + 'static) {
    unsafe {
        let window = open(model);
        g_signal_connect_data(
            window,
            c"destroy".as_ptr(),
            quit as *const c_void,
            null_mut(),
            null_mut(),
            0,
        );
        gtk_main();
        HOST.with(|host| *host.borrow_mut() = None);
    }
}
