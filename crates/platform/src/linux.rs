//! GTK 3, linked to the system runtime. All signals run on the GTK main loop.
#![allow(unsafe_op_in_unsafe_fn)]
use naru_core::*;
use std::{
    cell::RefCell,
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
    fn gtk_fixed_put(f: Ptr, widget: Ptr, x: i32, y: i32);
    fn gtk_container_add(container: Ptr, widget: Ptr);
    fn gtk_widget_destroy(w: Ptr);
    fn gtk_widget_show_all(w: Ptr);
    fn gtk_widget_set_size_request(w: Ptr, width: i32, height: i32);
    fn gtk_widget_get_style_context(w: Ptr) -> Ptr;
    fn gtk_style_context_add_provider(ctx: Ptr, provider: Ptr, priority: u32);
    fn gtk_css_provider_new() -> Ptr;
    fn gtk_css_provider_load_from_data(provider: Ptr, data: Str, n: isize, err: Ptr) -> i32;
    fn gtk_label_new(text: Str) -> Ptr;
    fn gtk_label_set_xalign(widget: Ptr, x: f32);
    fn gtk_label_set_ellipsize(widget: Ptr, mode: i32);
    fn gtk_button_new_with_label(text: Str) -> Ptr;
    fn gtk_check_button_new_with_label(text: Str) -> Ptr;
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
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_unref(p: Ptr);
    fn g_signal_connect_data(
        obj: Ptr,
        signal: Str,
        callback: unsafe extern "C" fn(Ptr, usize),
        data: usize,
        destroy: Ptr,
        flags: u32,
    ) -> usize;
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
struct Host {
    model: Box<dyn Application>,
    window: Ptr,
    scroller: Ptr,
    items: Vec<Item>,
    fields: Vec<(String, Ptr)>,
}
thread_local! {static HOST:RefCell<Option<Host>>=const{RefCell::new(None)};}
unsafe extern "C" fn quit(_: Ptr, _: usize) {
    gtk_main_quit()
}
unsafe extern "C" fn clicked(_: Ptr, index: usize) {
    HOST.with(|host| {
        let Ok(mut borrow) = host.try_borrow_mut() else {
            return;
        };
        let Some(h) = borrow.as_mut() else { return };
        for (key, field) in &h.fields {
            h.model.edit(
                key,
                CStr::from_ptr(gtk_entry_get_text(*field))
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        let a = h.items[index].event();
        h.model.dispatch(&a);
        h.render();
    });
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
    unsafe fn render(&mut self) {
        if !self.scroller.is_null() {
            gtk_widget_destroy(self.scroller)
        }
        self.items = self.model.render().items;
        self.fields.clear();
        let (width, height) = self.model.size();
        let sc = gtk_scrolled_window_new(null_mut(), null_mut());
        self.scroller = sc;
        gtk_widget_set_size_request(sc, width.min(1120), height.min(790));
        gtk_container_add(self.window, sc);
        let fixed = gtk_fixed_new();
        gtk_widget_set_size_request(fixed, width, height);
        gtk_container_add(sc, fixed);
        for (i, item) in self.items.iter().enumerate() {
            let [x, y, w, h] = item.rect;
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
                    g_signal_connect_data(v, c"clicked".as_ptr(), clicked, i, null_mut(), 0);
                    v
                }
                Kind::Check(on) => {
                    let v = gtk_check_button_new_with_label(text.as_ptr());
                    gtk_toggle_button_set_active(v, *on as i32);
                    g_signal_connect_data(v, c"clicked".as_ptr(), clicked, i, null_mut(), 0);
                    v
                }
                Kind::Field(secret) => {
                    let v = gtk_entry_new();
                    gtk_entry_set_width_chars(v, 1);
                    gtk_entry_set_visibility(v, (!*secret) as i32);
                    gtk_entry_set_text(v, c(self.model.value(&item.action)).as_ptr());
                    gtk_entry_set_placeholder_text(v, text.as_ptr());
                    self.fields.push((item.action.clone(), v));
                    g_signal_connect_data(v, c"activate".as_ptr(), clicked, i, null_mut(), 0);
                    v
                }
                Kind::Progress(p) => {
                    let v = gtk_progress_bar_new();
                    gtk_progress_bar_set_fraction(v, p.clamp(0., 1.));
                    v
                }
            };
            gtk_widget_set_size_request(widget, w, h);
            gtk_fixed_put(fixed, widget, x, y);
        }
        gtk_widget_show_all(self.window);
    }
}
pub fn run(model: impl Application + 'static) {
    unsafe {
        gtk_init(null_mut(), null_mut());
        let window = gtk_window_new(0);
        gtk_window_set_title(window, c(model.title()).as_ptr());
        gtk_window_set_resizable(window, 1);
        gtk_window_set_position(window, 1);
        g_signal_connect_data(window, c"destroy".as_ptr(), quit, 0, null_mut(), 0);
        let mut h = Host {
            model: Box::new(model),
            window,
            scroller: null_mut(),
            items: vec![],
            fields: vec![],
        };
        h.render();
        HOST.with(|host| *host.borrow_mut() = Some(h));
        gtk_main();
    }
}
