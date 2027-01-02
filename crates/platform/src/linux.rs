//! GTK 3, linked to the system runtime. All signals run on the GTK main loop.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{
    surface,
    windows_state::{Field, WindowId, Windows},
};
use onbit_core::*;
mod accessibility;
mod chrome;
mod cursor;
#[cfg(feature = "diagnostics")]
mod diagnostics;
mod dialogs;
mod dropping;
mod events;
mod fields;
mod focus;
mod frames;
mod fullscreen;
mod images;
mod indicators;
mod items;
mod limits;
mod menu;
pub(crate) use menu::context_menu;
pub(crate) use pointer::trigger_event;
mod screen_gaps;
mod states;
mod tooltips;
mod tray;
#[cfg(feature = "diagnostics")]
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
    fn gtk_main_level() -> u32;
    fn gtk_widget_get_toplevel(widget: Ptr) -> Ptr;
    fn gtk_widget_get_settings(w: Ptr) -> Ptr;
    fn gtk_window_new(kind: i32) -> Ptr;
    fn gtk_window_set_title(win: Ptr, t: Str);
    fn gtk_window_set_resizable(win: Ptr, flag: i32);
    fn gtk_window_set_position(win: Ptr, position: i32);
    fn gtk_window_set_focus(win: Ptr, focus: Ptr);
    fn gtk_scrolled_window_new(x: Ptr, y: Ptr) -> Ptr;
    fn gtk_stack_new() -> Ptr;
    fn gtk_stack_set_homogeneous(stack: Ptr, homogeneous: i32);
    fn gtk_stack_set_visible_child(stack: Ptr, child: Ptr);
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
    fn gtk_style_context_remove_provider(ctx: Ptr, provider: Ptr);
    fn gtk_css_provider_new() -> Ptr;
    fn gtk_css_provider_load_from_data(provider: Ptr, data: Str, n: isize, err: Ptr) -> i32;
    fn gtk_label_new(text: Str) -> Ptr;
    fn gtk_widget_set_margin_start(widget: Ptr, margin: i32);
    fn gtk_label_set_xalign(widget: Ptr, x: f32);
    fn gtk_label_set_ellipsize(widget: Ptr, mode: i32);
    fn gtk_button_new() -> Ptr;
    fn gtk_button_new_with_label(text: Str) -> Ptr;
    fn gtk_bin_get_child(bin: Ptr) -> Ptr;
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
    fn gtk_image_set_pixel_size(w: Ptr, n: i32);
    fn gtk_drawing_area_new() -> Ptr;
    fn gtk_box_new(orientation: i32, spacing: i32) -> Ptr;
    fn gtk_box_pack_start(container: Ptr, child: Ptr, expand: i32, fill: i32, padding: u32);
    fn gtk_widget_set_no_show_all(w: Ptr, flag: i32);
    fn gtk_widget_set_visible(w: Ptr, flag: i32);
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
    fn g_object_set_data(obj: Ptr, key: Str, data: Ptr);
    fn g_object_get(obj: Ptr, property: Str, ...);

    fn g_signal_connect_data(
        obj: Ptr,
        signal: Str,
        callback: *const c_void,
        data: Ptr,
        destroy: Ptr,
        flags: u32,
    ) -> std::ffi::c_ulong;
}
/// Whether a widget needs an accessible name of its own. Controls have one even
/// when they do nothing.
fn takes_name(item: &Item) -> bool {
    !item.action.is_empty()
        || (matches!(item.kind, Kind::Image(_)) && !item.text.is_empty())
        || matches!(
            item.kind,
            Kind::Btn(_)
                | Kind::Check(_)
                | Kind::Radio { .. }
                | Kind::Switch(_)
                | Kind::Range(_)
                | Kind::Field(_)
        )
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
fn handle(object: Ptr) -> NativeHandle {
    NativeHandle::Gtk(std::ptr::NonNull::new(object).expect("GTK object"))
}
unsafe fn show_surface(widget: Ptr, [_, _, w, h]: [i32; 4]) {
    gtk_widget_set_visible(widget, i32::from(w > 0 && h > 0));
}
// GtkStack owns both the visible overlay and up to two inactive overlays.
struct Scene {
    key: String,
    overlay: Ptr,
    surface: Ptr,
    ui: Ui,
    widgets: Vec<Ptr>,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_get_screen(widget: Ptr) -> Ptr;
    fn gtk_style_context_add_provider_for_screen(screen: Ptr, provider: Ptr, priority: u32);
    fn gtk_style_context_remove_provider_for_screen(screen: Ptr, provider: Ptr);
    fn gtk_style_context_add_class(ctx: Ptr, name: Str);
    fn gtk_style_context_remove_class(ctx: Ptr, name: Str);
    fn gtk_css_provider_get_named(name: Str, variant: Str) -> Ptr;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_free(ptr: Ptr);
}

// Keep GtkSettings unchanged. Changing gtk-application-prefer-dark-theme
// invalidates every style context, including hidden scenes and other windows.
struct Theme {
    current: Option<(onbit_core::Theme, u32, Option<crate::frame::Blend>)>,
    contrast: bool,
    screen: Ptr,
    descendants: Ptr,
    variants: [Ptr; 2],
}
const NATIVE_THEME: &CStr = c"onbit-native-theme";
/// The base rules. High contrast keeps the selection colors of the desktop.
fn native_css(contrast: bool) -> String {
    let base = include_str!("linux/native.css");
    if contrast {
        return base.to_string();
    }
    format!(
        "{base}.onbit-night textview text selection, .onbit-day textview text selection {{ background: @ACCENT@; color: @ON_ACCENT@; }}\n"
    )
}

impl Theme {
    unsafe fn new(window: Ptr) -> Self {
        let mut name: Ptr = null_mut();
        g_object_get(
            gtk_widget_get_settings(window),
            c"gtk-theme-name".as_ptr(),
            &mut name,
            null_mut::<c_void>(),
        );
        let family = if name.is_null() {
            c"Adwaita".as_ptr()
        } else {
            name.cast_const().cast()
        };
        // get_named returns GTK-owned providers, cached by family and variant.
        let variants = [std::ptr::null(), c"dark".as_ptr()].map(|variant| {
            let provider = gtk_css_provider_get_named(family, variant);
            assert!(!provider.is_null());
            provider
        });
        let contrast = CStr::from_ptr(family)
            .to_string_lossy()
            .contains("HighContrast");
        g_free(name);
        chrome_theme::watch(window);
        cues::watch(window);
        // A provider attached to one GtkStyleContext does not cascade into
        // the text node of a GtkTextView or children created by GtkTreeView.
        // Install the scoped rules once. Only the owning window toggles class.
        let screen = g_object_ref(gtk_widget_get_screen(window));
        let descendants = css_provider("");
        gtk_style_context_add_provider_for_screen(screen, descendants, 601);
        Self {
            variants,
            screen,
            descendants,
            contrast,
            current: None,
        }
    }

    unsafe fn window(
        &mut self,
        window: Ptr,
        theme: onbit_core::Theme,
        bar: u32,
        blend: Option<crate::frame::Blend>,
    ) {
        if self.current == Some((theme, bar, blend)) {
            return;
        }
        self.current = Some((theme, bar, blend));
        // GTK installs descendant rules on the screen. Namespace them per window.
        let window_class = format!("onbit-window-{:x}", window as usize);
        let dark = theme.is_dark();
        let surface = format!("#{:06x}", theme.fill(Fill::Card));
        let ink = format!("#{:06x}", theme.ink(Style::Body));
        let border = format!("#{:06x}", theme.fill(Fill::Outline));
        let muted = format!("#{:06x}", theme.ink(Style::Muted));
        let accent = format!("#{:06x}", theme.fill(Fill::Blue));
        let on_accent = format!("#{:06x}", theme.pair(Fill::Blue).1);
        let container = format!("#{:06x}", theme.fill(Fill::SurfaceContainer));
        let mut css = native_css(self.contrast)
            .replace(".onbit-day", &format!(".{window_class}.onbit-day"))
            .replace(".onbit-night", &format!(".{window_class}.onbit-night"));
        for (token, value) in [
            ("@SURFACE@", &surface),
            ("@INK@", &ink),
            ("@BORDER@", &border),
            ("@MUTED@", &muted),
            ("@ACCENT@", &accent),
            ("@ON_ACCENT@", &on_accent),
            ("@CONTAINER@", &container),
        ] {
            css = css.replace(token, value);
        }
        css.push_str(&chrome_theme::css(&window_class, theme, bar, self.contrast));
        // High contrast themes keep their own title bar.
        if let Some(blend) = blend.filter(|_| !self.contrast) {
            css.push_str(&chrome_theme::blended(&window_class, blend));
        }
        let data = c(&css);
        gtk_css_provider_load_from_data(self.descendants, data.as_ptr(), -1, null_mut());
        let ctx = gtk_widget_get_style_context(window);
        gtk_style_context_add_class(ctx, c(&window_class).as_ptr());
        let (add, remove) = if dark {
            (c"onbit-night", c"onbit-day")
        } else {
            (c"onbit-day", c"onbit-night")
        };
        gtk_style_context_remove_class(ctx, remove.as_ptr());
        gtk_style_context_add_class(ctx, add.as_ptr());
        self.apply(window, dark);
        chrome_theme::frame(window, dark);
    }

    unsafe fn apply(&self, widget: Ptr, dark: bool) {
        let provider = self.variants[usize::from(dark)];
        let previous = g_object_get_data(widget, NATIVE_THEME.as_ptr());
        if previous == provider {
            return;
        }
        let context = gtk_widget_get_style_context(widget);
        if !previous.is_null() {
            gtk_style_context_remove_provider(context, previous);
        }
        // Above the system theme (200), below user preferences and Onbit colors.
        gtk_style_context_add_provider(context, provider, 201);
        g_object_set_data(widget, NATIVE_THEME.as_ptr(), provider);
    }

    unsafe fn style(&self, widget: Ptr, kind: &Kind, dark: bool) {
        // Flat, fully styled primitives already carry their final palette.
        if matches!(
            kind,
            Kind::Box(..)
                | Kind::Text(_)
                | Kind::Image(_)
                | Kind::Icon(..)
                | Kind::NativeSurface(_)
        ) {
            return;
        }
        self.apply(widget, dark);
        if matches!(kind, Kind::Tree(_) | Kind::TextArea) {
            self.apply(gtk_bin_get_child(widget), dark);
        }
    }
}

impl Drop for Theme {
    fn drop(&mut self) {
        unsafe {
            gtk_style_context_remove_provider_for_screen(self.screen, self.descendants);
            g_object_unref(self.descendants);
            g_object_unref(self.screen);
        }
    }
}

struct Host {
    clock: crate::playback::Clock,
    model: Box<dyn Application>,
    window: Ptr,
    scroller: Ptr,
    stack: Ptr,
    scene: Option<String>,
    cache: Vec<Scene>,
    overlay: Ptr,
    surface: Ptr,
    size: (i32, i32),
    ui: Ui,
    widgets: Vec<Ptr>,
    areas: Vec<scroll::Area>, // in the order of ui.scrolls
    scroll: crate::scroll::Tracker,
    /// The application wants a render for the new position.
    wants_rows: bool,
    actions: HashMap<Ptr, usize>,
    fields: Vec<usize>,
    /// Source of the step timer, 0 when none.
    scheduled: u32,
    /// The timer of the indeterminate bars, 0 without one.
    pulse: u32,
    dispatched: usize,
    created: usize,
    full_rebuild: bool,
    legacy_reuse: bool,
    trace_render: bool,
    render_stats: RenderStats,
    styles: HashMap<String, Ptr>,
    icons: icons::Cache,
    theme: Theme,
    tip: tooltips::Tip,
    /// Where the pointer is in the view.
    pointer: Option<(i32, i32)>,
    /// Widgets with a look under the pointer.
    hovered: Vec<Ptr>,
}

#[derive(Clone, Copy, Default)]
struct RenderStats {
    ms: f64,
    mounted: usize,
    removed: usize,
    updated: usize,
    reordered: usize,
    icon_hits: usize,
    icon_misses: usize,
}

impl Drop for Host {
    fn drop(&mut self) {
        // Style contexts hold their own references while the widgets live.
        for &provider in self.styles.values() {
            unsafe { g_object_unref(provider) };
        }
    }
}
#[derive(Default)]
pub(crate) struct WindowState {
    host: RefCell<Option<Host>>,
    fullscreen_restore: RefCell<Option<fullscreen::Restore>>,
    fullscreen_monitor: std::cell::Cell<Option<i32>>,
    input: RefCell<Option<events::Input>>,
    pointer: RefCell<crate::pointer::Pointer>,
    pub(crate) observer: RefCell<Option<crate::content::Observer>>,
    pub(crate) surfaces: RefCell<surface::Registry>,
    pub(crate) announced: RefCell<crate::accessibility::Tracker>,
    pub(crate) drag: RefCell<crate::drag::Tracker>,
    pub(crate) dialog: RefCell<crate::dialog::Slot>,
    dropping: std::cell::Cell<dropping::State>,
    chooser: std::cell::Cell<usize>,
    scrolled: std::cell::Cell<bool>,
    pub(crate) wake: crate::wake::WakeQueue,
    frames: RefCell<frames::Frames>,
    pub(crate) frame: crate::frame::Frame,
    pub(crate) focus: crate::focus::Pending,
    pub(crate) button_ids: crate::focus::buttons::Ids,
    pub(crate) field_focus: crate::field_events::Focused,
    pub(crate) raw_keyboard: std::cell::Cell<bool>,
    pub(crate) limits: crate::limits::Stored,
}

thread_local! {
    pub(crate) static WINDOWS: Windows = Windows::default();
}
const HOST: Field<RefCell<Option<Host>>> = Field::new(|state| &state.host);

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_timeout_add(interval: u32, callback: unsafe extern "C" fn(Ptr) -> i32, data: Ptr) -> u32;
}
fn in_window<T>(id: WindowId, f: impl FnOnce() -> T) -> Option<T> {
    WINDOWS.with(|windows| windows.scope(id, f))
}

unsafe fn in_widget<T>(widget: Ptr, f: impl FnOnce() -> T) -> Option<T> {
    WINDOWS.with(|windows| {
        windows.scope(
            windows.id_for_native(gtk_widget_get_toplevel(widget) as usize)?,
            f,
        )
    })
}

unsafe extern "C" fn animation_step(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        HOST.with(|s| {
            let Ok(mut b) = s.try_borrow_mut() else {
                return 1;
            };
            if let Some(h) = b.as_mut() {
                let animate = h.model.animating();
                if animate {
                    h.commit_fields();
                    h.model.tick();
                }
                if h.clock.advance(&h.ui, &mut *h.model) || animate {
                    h.scheduled = 0;
                    h.render();
                } else if h.clock.active() {
                    return 1;
                } else {
                    h.scheduled = 0;
                }
            }
            0
        })
    })
    .unwrap_or(0)
}

unsafe extern "C" fn destroyed(window: Ptr, data: Ptr) {
    // Before GTK takes the window apart.
    indicators::disarm(window);
    let id = WindowId(data as usize);
    WINDOWS.with(|windows| {
        windows.scope(id, || {
            chrome::close_owned();
            dialogs::close();
            if let Some(native) = windows.native(id) {
                cursor::close(native as Ptr);
            }
            events::stop();
            if windows.root() == Some(id) {
                tray::remove();
                for child in windows.ids().into_iter().filter(|&child| child != id) {
                    if let Some(native) = windows.native(child) {
                        gtk_widget_destroy(native as Ptr);
                    }
                }
                if gtk_main_level() != 0 {
                    gtk_main_quit();
                }
            }
        });
        windows.remove(id);
    });
}
// GtkEntry::changed exposes committed text, excluding IME preedit.
unsafe extern "C" fn filter_changed(widget: Ptr, _: Ptr) {
    in_widget(widget, || {
        HOST.with(|slot| {
            let Ok(mut borrow) = slot.try_borrow_mut() else {
                return;
            };
            let Some(host) = borrow.as_mut() else { return };
            let Some(&i) = host.actions.get(&widget) else {
                return;
            };
            let key = &host.ui.items[i].action;
            if host.ui.edits_while_typing(key) {
                typing::schedule();
                return;
            }
            if !host.ui.filtering_choice(key) {
                return;
            }
            let text = CStr::from_ptr(gtk_entry_get_text(widget)).to_string_lossy();
            if text != host.model.value(key) {
                host.model.edit(key, text.into_owned());
                host.render();
            }
        })
    });
}
unsafe extern "C" fn clicked(widget: Ptr, _: Ptr) {
    in_widget(widget, || {
        HOST.with(|host| {
            let Ok(mut borrow) = host.try_borrow_mut() else {
                return;
            };
            let Some(h) = borrow.as_mut() else { return };
            let Some(&index) = h.actions.get(&widget) else {
                return;
            };
            h.commit_fields();
            let item = &h.ui.items[index];
            if let Kind::Calendar(previous) = item.kind {
                let Some(native_date) = calendar::value(widget) else {
                    return;
                };
                let date = native_date.max(forms::Date::CALENDAR_MIN);
                if native_date != date {
                    calendar::set(widget, date);
                }
                if date == previous {
                    return;
                }
                h.model.edit(&item.action, date.to_string());
            }
            if let Kind::Range(range) = item.kind {
                let value = editing::slider_value(widget);
                if value == range.value(h.model.value(&item.action)) {
                    return;
                }
                h.model.edit(&item.action, value.to_string());
            }
            let action = item.event();
            #[cfg(feature = "diagnostics")]
            crate::timing::dispatch();
            h.clock.1.input(&h.ui, action.key());
            let trigger = h.ui.choice_trigger(action.key());
            h.model.dispatch(&action);
            h.dispatched += 1;
            // The dispatched action may remove the GTK object emitting this signal.
            g_object_ref(widget);
            h.render();
            if let Some(i) = trigger.and_then(|id| h.ui.choice_focus(&id)) {
                pointer::gtk_widget_grab_focus(h.widgets[i]);
            }
            #[cfg(feature = "diagnostics")]
            crate::timing::updated();
            g_object_unref(widget);
        })
    });
}

// GtkAllocation uses the same layout as GdkRectangle. The coordinates are owned
// by the child widget so GTK can query them synchronously while parenting it.
const RECT_KEY: &CStr = c"onbit-widget-rect";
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
#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_object_set_description(object: Ptr, description: Str);
    fn atk_object_set_role(object: Ptr, role: i32);
    fn atk_role_for_name(name: Str) -> i32;
}
unsafe fn picker_accessibility(widget: Ptr, part: Option<forms::PickerPart>) {
    let accessible = gtk_widget_get_accessible(widget);
    if accessible.is_null() {
        return;
    }
    let role = match part {
        Some(forms::PickerPart::Trigger(_)) => c"combo box",
        Some(forms::PickerPart::Option(_)) => c"list item",
        None => c"push button",
    };
    atk_object_set_role(accessible, atk_role_for_name(role.as_ptr()));
    atk_object_set_description(accessible, c(part.map_or("", |p| p.description())).as_ptr());
}
/// Give a menu that lies outside the view tree the colors of this window.
pub(crate) fn dress_menu(menu: *mut std::ffi::c_void) {
    if let Some(window) = WINDOWS.with(|windows| windows.native(windows.current())) {
        // SAFETY: called on the window thread with a live menu.
        unsafe { chrome_theme::dress_menu(menu, window as Ptr) };
    }
}

unsafe fn css_provider(style: &str) -> Ptr {
    let provider = gtk_css_provider_new();
    let data = c(style);
    let loaded = gtk_css_provider_load_from_data(provider, data.as_ptr(), -1, null_mut());
    debug_assert_ne!(loaded, 0, "invalid GTK style {style}");
    provider
}

unsafe fn make_overlay(stack: Ptr) -> (Ptr, Ptr) {
    let overlay = gtk_overlay_new();
    let surface = gtk_fixed_new();
    gtk_container_add(overlay, surface);
    g_signal_connect_data(
        overlay,
        c"get-child-position".as_ptr(),
        child_position as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    gtk_widget_show(surface);
    gtk_container_add(stack, overlay);
    (overlay, surface)
}

mod calendar;
mod choices;
mod chrome_theme;
mod cues;
mod editing;
mod field_events;
mod icons;
mod looks;
mod mixed;
mod pointer;
mod popup_drag;
mod reconcile;
mod rows;
mod scroll;
mod segments;
/// Run a test that uses GTK, one at a time. The windows of a thread are dropped
/// when it ends and still use GTK, so the next test waits for that as well.
#[cfg(test)]
fn gtk_test(body: fn()) {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(panic) = std::thread::spawn(body).join() {
        std::panic::resume_unwind(panic);
    }
}
#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod close_tests;
#[cfg(test)]
mod indicator_tests;
#[cfg(test)]
mod menu_press_tests;
#[cfg(test)]
mod surface_order;
mod tree;
mod typing;
#[cfg(test)]
mod window_keyboard_tests;
#[cfg(test)]
mod window_tests;

impl Host {
    unsafe fn schedule_step(&mut self) {
        if self.scheduled == 0 && frames::can_step(self.window) {
            self.scheduled = g_timeout_add(
                if self.clock.1.active() { 16 } else { 100 },
                animation_step,
                WINDOWS.with(Windows::current).0 as Ptr,
            );
        }
    }

    unsafe fn commit_fields(&mut self) {
        for &i in &self.fields {
            let item = &self.ui.items[i];
            let key = &item.action;
            let value = if matches!(item.kind, Kind::TextArea) {
                std::borrow::Cow::Owned(editing::text(self.widgets[i]))
            } else {
                CStr::from_ptr(gtk_entry_get_text(self.widgets[i])).to_string_lossy()
            };
            fields::seen(self.widgets[i], &value);
            if value != self.model.value(key) {
                self.model.edit(key, value.into_owned());
            }
        }
    }

    unsafe fn css(&mut self, widget: Ptr, style: &str) {
        self.css_with(widget, style, || {
            format!("* {{ min-height: 0; min-width: 0; padding: 0; margin: 0; transition:none; {style} }}")
        });
    }

    unsafe fn css_with(&mut self, widget: Ptr, style: &str, rules: impl FnOnce() -> String) {
        const KEY: &CStr = c"onbit-style-provider";
        let context = gtk_widget_get_style_context(widget);
        let previous = g_object_get_data(widget, KEY.as_ptr());
        let cached = self.styles.get(style).copied();
        let provider = cached.unwrap_or_else(|| css_provider(&rules()));
        if provider == previous {
            return;
        }
        if !previous.is_null() {
            gtk_style_context_remove_provider(context, previous);
        }
        gtk_style_context_add_provider(context, provider, 800);
        // The widget's style context owns a reference after insertion.
        g_object_set_data(widget, KEY.as_ptr(), provider);
        if cached.is_none() {
            // Panel radii can come from user code. Bound retained style providers.
            if self.styles.len() < 64 {
                self.styles.insert(style.to_owned(), provider);
            } else {
                g_object_unref(provider);
            }
        }
    }

    unsafe fn style_entry(&mut self, widget: Ptr, ui: &Ui, index: usize) {
        if let Some(painted) = ui.painted(index) {
            self.look_entry(widget, &painted);
            return;
        }
        let theme = ui.theme;
        let background = theme.fill(Fill::Card);
        let border = theme.fill(Fill::Outline);
        let ink = theme.ink(Style::Body);
        let muted = theme.ink(Style::Muted);
        let accent = theme.ink(Style::Accent);
        let css = format!(
            "@define-color placeholder_text_color #{muted:06x}; entry {{ min-height:0; min-width:0; padding:0 8px; margin:0; border:1px solid #{border:06x}; border-radius:5px; caret-color:#{ink:06x}; color:#{ink:06x}; background:#{background:06x}; box-shadow:none; transition:none; }} entry:focus {{ border-color:#{accent:06x}; outline:none; box-shadow:none; }}"
        );
        static KOREAN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let korean = *KOREAN.get_or_init(|| {
            ["LC_ALL", "LC_CTYPE", "LANG"]
                .into_iter()
                .filter_map(|key| std::env::var(key).ok())
                .find(|v| !v.is_empty())
                .is_some_and(|v| v.split(['_', '.', '-']).next() == Some("ko"))
        });
        self.css_with(widget, &css, || {
            let mut rules = css.clone();
            if korean {
                rules.push_str(" entry { font-family: 'Noto Sans CJK KR', sans-serif; }");
            }
            rules
        });
    }
    unsafe fn style_switch(&mut self, widget: Ptr, ui: &Ui, index: usize) {
        let theme = ui.theme;
        let (track, off_knob) = theme.switch_off();
        let (accent, ink) = ui
            .look_accent(index)
            .unwrap_or_else(|| theme.pair(Fill::Blue));
        // The ring lies inside the track, so it takes the ink of a track that is
        // on. It is a shadow, because themes cast one around the switch, of which
        // the widget shows the corners only.
        let css = format!(
            "switch {{background:#{track:06x};border-color:#{track:06x};}} switch:checked {{background:#{accent:06x};border-color:#{accent:06x};}} switch slider {{background:#{off_knob:06x};box-shadow:none;}} switch:checked slider {{background:#{ink:06x};}} switch:focus {{outline:none;box-shadow:inset 0 0 0 2px #{accent:06x};}} switch:checked:focus {{box-shadow:inset 0 0 0 2px #{ink:06x};}}"
        );
        self.css_with(widget, &css, || css.clone());
    }
    unsafe fn style_slider(&mut self, widget: Ptr, theme: onbit_core::Theme) {
        let track = theme.fill(Fill::Outline);
        let accent = theme.fill(Fill::Blue);
        let css = format!(
            "scale {{padding-top:2px;padding-bottom:2px;}} scale trough {{background-image:none;background-color:#{track:06x};}} scale highlight, scale slider {{background-image:none;background-color:#{accent:06x};border-color:#{accent:06x};}}"
        );
        self.css_with(widget, &css, || css.clone());
    }

    unsafe fn align_button(label: Ptr, style: Button) {
        let row = matches!(style, Button::Row | Button::ActiveRow);
        gtk_label_set_xalign(label, if row { 0. } else { 0.5 });
        gtk_widget_set_margin_start(label, if row { 9 } else { 0 });
        gtk_label_set_ellipsize(label, 3);
    }

    unsafe fn choice_class(widget: Ptr, ui: &Ui, item: &Item) {
        let context = gtk_widget_get_style_context(widget);
        let open = ui.gestures.iter().find_map(|g| match g {
            Gesture::Choice { trigger, open, .. } if trigger == &item.action => Some(*open),
            _ => None,
        });
        // Only the expanded picker has its own focus edge drawn by the
        // surrounding panel. A closed trigger needs the standard keyboard ring.
        let class = c"onbit-choice-open".as_ptr();
        if open == Some(true) {
            gtk_style_context_add_class(context, class);
        } else {
            gtk_style_context_remove_class(context, class);
        }
    }
    fn style_button(&mut self, widget: Ptr, style: Button, ui: &Ui, index: usize) {
        if let Some(painted) = ui.painted(index) {
            unsafe { self.look_button(widget, style, &painted) };
            return;
        }
        if let Some((background, foreground)) = ui.theme.button_colors(style) {
            let extra = if style == Button::Primary {
                ""
            } else {
                "border:none;"
            };
            let css = format!(
                "background:#{background:06x};color:#{foreground:06x};border-radius:7px;{extra}"
            );
            unsafe { self.css(widget, &css) };
        } else {
            let ink = ui.theme.ink(Style::Body);
            let background = ui.theme.fill(Fill::SurfaceContainer);
            let css = if matches!(style, Button::Row | Button::Plain) {
                format!("background:transparent;box-shadow:none;border:none;color:#{ink:06x};")
            } else {
                format!("background:#{background:06x};color:#{ink:06x};text-shadow:none;")
            };
            unsafe { self.css(widget, &css) };
        }
    }

    unsafe fn panel_css(&mut self, widget: Ptr, fill: Fill, radius: i32, shadow: Option<&Shadow>) {
        let background = match fill {
            Fill::Gradient(gradient) => format!(
                "background-color: transparent; background-image: {};",
                gradient.css()
            ),
            fill => format!("background: #{:06x};", fill.rgb()),
        };
        let shadow = shadow.map_or(String::new(), |&shadow| looks::shadow_css(shadow));
        self.css(
            widget,
            &format!("{background} border-radius: {radius}px;{shadow}"),
        );
    }

    unsafe fn text_css(&mut self, widget: Ptr, style: Style) {
        self.css(widget, &crate::fonts::css(style));
    }

    unsafe fn icon_css(&mut self, widget: Ptr, style: Style) {
        self.css(widget, &format!("color:#{:06x};", style.rgb()));
    }

    unsafe fn create(&mut self, ui: &Ui, i: usize) -> Ptr {
        let item = &ui.items[i];
        let [_, _, w, h] = item.rect;
        let text = c(&item.text);
        let widget = match &item.kind {
            Kind::NativeSurface(name) => {
                // GTK 3 draws overlay children by the depth of each child's
                // window among its siblings. The drawing area has a window
                // inside the overlay child window, where it is alone, so as a
                // direct child it ranks topmost and covers later controls. A
                // box has no window and ranks by the overlay child window.
                let holder = gtk_box_new(0, 0);
                let area = gtk_drawing_area_new();
                gtk_box_pack_start(holder, area, 1, 1, 0);
                gtk_widget_show(area);
                // Showing the whole window must not reveal an empty surface.
                gtk_widget_set_no_show_all(holder, 1);
                surface::created(name, handle(area));
                holder
            }
            Kind::Image(raster) => images::create(raster),
            Kind::Tree(model) => tree::create(&item.text, model),
            Kind::Box(fill, r) => {
                let v = gtk_label_new(c"".as_ptr());
                self.panel_css(v, *fill, *r, ui.shadows.get(&i));
                v
            }
            Kind::Text(s) => {
                let v = gtk_label_new(text.as_ptr());
                gtk_label_set_xalign(v, if item.centered { 0.5 } else { 0. });
                gtk_label_set_ellipsize(v, 3);
                self.text_css(v, *s);
                if item.syntax.is_some() {
                    reconcile::highlight(v, item, *s, ui.theme);
                }
                v
            }
            Kind::Icon(name, style) => {
                let v = self.icons.create_widget();
                if let Some(icon) = ui.vector_icon(name) {
                    items::vector_icon(v, icon, *style, item.rect);
                } else if !self.icons.set_icon(v, name, w.min(h), *style) {
                    self.icon_css(v, *style);
                }
                v
            }
            Kind::Btn(style) => {
                let v = if self.legacy_reuse {
                    gtk_button_new_with_label(text.as_ptr())
                } else {
                    let button = gtk_button_new();
                    let label = gtk_label_new(text.as_ptr());
                    Self::align_button(label, *style);
                    gtk_container_add(button, label);
                    gtk_widget_show(label);
                    button
                };
                Self::choice_class(v, ui, item);
                self.style_button(v, *style, ui, i);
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
                choices::bare(v, &item.text);
                self.look_mark(v, ui, i);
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
            Kind::Radio { .. } => {
                let widget = choices::radio(text.as_ptr());
                choices::bare(widget, &item.text);
                self.style_radio(widget, ui, i);
                widget
            }
            Kind::Switch(on) => {
                let widget = choices::toggle(*on);
                self.style_switch(widget, ui, i);
                widget
            }
            Kind::Field(secret) => {
                let v = gtk_entry_new();
                chrome_theme::watch_text_menu(v);
                self.style_entry(v, ui, i);
                gtk_entry_set_width_chars(v, 1);
                gtk_entry_set_visibility(v, (!*secret) as i32);
                gtk_entry_set_text(v, c(self.model.value(&item.action)).as_ptr());
                if !*secret {
                    editing::watch_entry(v);
                }
                fields::seen(v, self.model.value(&item.action));
                gtk_entry_set_placeholder_text(v, text.as_ptr());
                g_signal_connect_data(
                    v,
                    c"changed".as_ptr(),
                    filter_changed as *const c_void,
                    null_mut(),
                    null_mut(),
                    0,
                );
                g_signal_connect_data(
                    v,
                    c"activate".as_ptr(),
                    clicked as *const c_void,
                    null_mut(),
                    null_mut(),
                    0,
                );
                field_events::watch(v, false);
                looks::watch_entry(v);
                v
            }
            Kind::TextArea => {
                let value = self.model.value(&item.action);
                let v = editing::create(&item.text, value);
                looks::watch_area(v, ui, i);
                typing::watch(v);
                field_events::watch(v, true);
                fields::seen(v, value);
                if let Some(painted) = ui.painted(i) {
                    self.look_area(v, &painted);
                }
                v
            }
            Kind::Calendar(date) => calendar::create(*date),
            Kind::Range(range) => {
                let slider = editing::slider(*range, self.model.value(&item.action));
                self.style_slider(slider, ui.theme);
                slider
            }
            Kind::Progress(p) => {
                let v = gtk_progress_bar_new();
                gtk_progress_bar_set_fraction(v, p.clamp(0., 1.));
                v
            }
            Kind::IndeterminateProgress => {
                let v = gtk_progress_bar_new();
                // One pulse shows the block while no timer runs.
                items::gtk_progress_bar_pulse(v);
                v
            }
        };
        if let Some(part) = ui.picker_part(i) {
            picker_accessibility(widget, Some(part));
        }
        if takes_name(item) {
            let accessible = gtk_widget_get_accessible(widget);
            if !accessible.is_null() {
                atk_object_set_name(accessible, c(ui.accessible_name(i)).as_ptr());
            }
        }
        widget
    }

    unsafe fn render(&mut self) {
        self.render_view();
        self.wants_rows = false;
        for _ in 0..crate::scroll::SETTLE {
            if !self.scroll.report(&mut *self.model, &self.ui) {
                break;
            }
            self.render_view();
        }
        self.restore_closed();
        self.hover();
        frames::sync(self);
        items::animate_progress(self);
        menu::sync(self.window, &*self.model);
        cursor::refresh(self.window, self.overlay, &self.ui, self.size);
        if crate::frame::title_changed(self.model.title()) {
            gtk_window_set_title(self.window, c(self.model.title()).as_ptr());
        }
        tray::sync(self.window, &*self.model);
        chrome::sync_title(self, None);
        chrome::shape(self.window, &self.ui);
        if crate::limits::read(&*self.model) {
            limits::schedule();
        }
        if crate::focus::collect(&mut *self.model) {
            focus::schedule();
        }
        if crate::field_events::rendered(&self.ui) {
            field_events::schedule();
        }
        if self.ui.raw_keyboard != crate::raw_keyboard::applied() {
            events::schedule_raw_keyboard();
        }
        if crate::dialog::take(&mut *self.model) {
            dialogs::schedule_open(WINDOWS.with(Windows::current));
        }
    }

    /// A list closed because its place moved. Its trigger takes the keyboard
    /// back from it, without moving the area to the trigger.
    unsafe fn restore_closed(&mut self) {
        let Some(trigger) = self.scroll.take_closed(&self.ui) else {
            return;
        };
        if pointer::gtk_window_get_focus(self.window).is_null() {
            pointer::gtk_widget_grab_focus(self.widgets[trigger]);
            if let Some(area) = self.ui.scroll_of(trigger) {
                self.areas[area].move_to(self.ui.scrolls[area].offset);
            }
        }
    }

    unsafe fn render_view(&mut self) {
        let start = self.trace_render.then(std::time::Instant::now);
        let mut stats = RenderStats::default();
        let mut next =
            self.model
                .render()
                .settled(&self.ui, self.model.size(), &crate::fonts::label_width);
        #[cfg(any(feature = "svg", feature = "png"))]
        crate::content::resolve_images(&mut next, || events::surface_state(self.window).1);
        if self.full_rebuild {
            surface::release(&mut *self.model, &Ui::default());
        } else {
            surface::release(&mut *self.model, &next);
        }
        let key = self
            .model
            .scene_key()
            .filter(|_| !surface::contained(&next))
            .map(str::to_owned);
        if self.full_rebuild {
            for scene in self.cache.drain(..) {
                indicators::destroy(scene.overlay);
            }
        }
        let mut obsolete = null_mut();
        let switching = self.overlay.is_null() || (!self.full_rebuild && self.scene != key);
        if switching {
            self.tip.hide();
            gtk_window_set_focus(self.window, null_mut());
            let restore = key
                .as_ref()
                .and_then(|key| self.cache.iter().position(|scene| &scene.key == key))
                .map(|index| self.cache.remove(index));

            if let Some(key) = self.scene.take().filter(|_| {
                !self
                    .ui
                    .items
                    .iter()
                    .any(|item| matches!(item.kind, Kind::Field(true)))
            }) {
                self.cache.push(Scene {
                    key,
                    overlay: self.overlay,
                    surface: self.surface,
                    ui: std::mem::take(&mut self.ui),
                    widgets: std::mem::take(&mut self.widgets),
                });
            } else {
                obsolete = self.overlay;
                self.ui = Ui::default();
                self.widgets.clear();
                self.areas.clear();
            }
            if let Some(scene) = restore {
                self.overlay = scene.overlay;
                self.surface = scene.surface;
                self.ui = scene.ui;
                self.widgets = scene.widgets;
            } else {
                (self.overlay, self.surface) = make_overlay(self.stack);
            }
        }
        self.scene = key;

        let size = self.model.size();
        if !self.model.observes_window_events() && self.size != size {
            // A popup keeps its size, for example one that covers the display.
            let (w, h) = if crate::frame::popup().is_some() {
                size
            } else {
                (size.0.min(1120), size.1.min(790))
            };
            gtk_widget_set_size_request(self.scroller, w, h);
        }
        if !self.model.observes_window_events() && (switching || self.size != size) {
            gtk_widget_set_size_request(self.surface, size.0, size.1);
        }
        self.size = size;

        let reduced = !next.slides.is_empty() && frames::reduced_motion(self.window);
        self.clock.1.paint(&self.ui, &mut next, reduced);
        self.clock.sync(&self.ui, &next);
        if self.clock.active() || self.model.animating() {
            self.schedule_step();
        }

        let bar = crate::bars::color(self.model.scroll_bar_color(), next.theme);
        let blend = crate::frame::blend(&*self.model, next.theme);
        self.theme.window(self.window, next.theme, bar, blend);
        self.theme.apply(self.scroller, next.dark);
        self.icons.begin_render();
        let reused = if self.full_rebuild {
            vec![None; next.items.len()]
        } else if self.legacy_reuse {
            next.reuse_from(&self.ui)
        } else {
            reconcile::plan(&next, &self.ui)
        };
        let areas = self.mount_areas(&mut next);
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
                indicators::destroy(widget);
                stats.removed += 1;
            }
        }
        for old in &self.areas {
            if !areas.iter().any(|area| area.holder == old.holder) {
                indicators::destroy(old.holder);
            }
        }

        self.fields.clear();
        self.actions.clear();
        let mut ordered = Vec::with_capacity(next.items.len());
        for (i, (item, old_index)) in next.items.iter().zip(reused).enumerate() {
            let widget = match old_index {
                Some(old) => {
                    let widget = self.widgets[old];
                    if *item != self.ui.items[old] {
                        stats.updated += 1;
                    }
                    self.update_slot(widget, &next, i, old);
                    widget
                }
                None => {
                    let widget = self.create(&next, i);
                    self.created += 1;
                    stats.mounted += 1;
                    g_object_set_data_full(
                        widget,
                        RECT_KEY.as_ptr(),
                        Box::into_raw(Box::new(looks::slot(&next, i))).cast(),
                        free_rect,
                    );
                    let parent = next
                        .scroll_of(i)
                        .map_or(self.overlay, |area| areas[area].overlay);
                    gtk_overlay_add_overlay(parent, widget);
                    gtk_overlay_set_overlay_pass_through(
                        parent,
                        widget,
                        i32::from(item.action.is_empty() && !matches!(item.kind, Kind::Tree(_))),
                    );
                    if surface::name(item).is_some() {
                        show_surface(widget, item.rect);
                    } else {
                        gtk_widget_show(widget);
                    }
                    stacked.push(widget);
                    widget
                }
            };
            items::fade(widget, next.item_opacity(i));
            self.theme.style(widget, &item.kind, next.dark);
            if matches!(item.kind, Kind::Field(_) | Kind::TextArea) {
                self.fields.push(i);
            }
            if !item.action.is_empty() {
                self.actions.insert(widget, i);
            }
            ordered.push(widget);
        }

        stats.reordered = self.stack_children(&next, &areas, stacked, &ordered);
        rows::announce(&next, &areas, &ordered);
        choices::sync_radios(&next, &ordered);
        mixed::sync(&next, &ordered);
        tooltips::sync(&next, &self.ui, &ordered);
        if self.tip.visible() {
            self.tip.update(self.overlay, &next, self.pointer);
        }
        states::sync(self.window, &next, &self.ui, &ordered);
        screen_gaps::sync_read_only(&next, &self.ui, &ordered);
        looks::sync(&next, &self.ui, &ordered);
        self.widgets = ordered;
        self.areas = areas;
        self.ui = next;
        crate::focus::buttons::sync(
            &self.ui,
            self.widgets.iter().map(|w| *w as usize).enumerate(),
        );
        self.apply_scroll_requests();
        if switching {
            gtk_widget_show(self.overlay);
            gtk_stack_set_visible_child(self.stack, self.overlay);
            if !obsolete.is_null() {
                indicators::destroy(obsolete);
            }
            if self.cache.len() > 2 {
                let scene = self.cache.remove(0);
                indicators::destroy(scene.overlay);
            }
        }
        if !surface::empty() {
            let (shown, scale) = events::surface_state(self.window);
            surface::sync(&mut *self.model, &self.ui, shown, scale);
        }
        accessibility::sync(self.window, &self.ui);
        if let Some(start) = start {
            stats.icon_hits = self.icons.hits;
            stats.icon_misses = self.icons.misses;
            stats.ms = start.elapsed().as_secs_f64() * 1000.;
            self.render_stats = stats;
        }
    }
}
#[cfg(feature = "diagnostics")]
unsafe fn open(model: impl Application + 'static) -> Ptr {
    gtk_init(null_mut(), null_mut());
    pointer::install();
    insert_window(Box::new(model), false)
}

unsafe fn insert_window(model: Box<dyn Application>, show: bool) -> Ptr {
    WINDOWS.with(|windows| {
        // A window opened while another one runs belongs to it as a popup.
        let parent = windows.root().map(|_| windows.current());
        let id = windows.insert();
        windows
            .scope(id, || {
                let mode = model.initial_window_mode();
                let visible = model.initially_visible();
                let tray = (show && windows.root() == Some(id))
                    .then(|| model.tray_config())
                    .flatten();
                let window = open_window(model, parent);
                if show {
                    if mode == WindowMode::Fullscreen {
                        events::start_fullscreen(window);
                    }
                    if tray.is_some_and(|config| tray::install(window, config)) || !visible {
                        gtk_widget_show_all(gtk_bin_get_child(window));
                    } else {
                        focus::show(window, gtk_widget_show_all);
                    }
                }
                window
            })
            .expect("new GTK window")
    })
}

unsafe fn open_window(mut model: Box<dyn Application>, parent: Option<WindowId>) -> Ptr {
    crate::frame::open(&*model);
    let popup = crate::frame::popup();
    if let Some(popup) = popup {
        WINDOWS.with(|windows| {
            windows.set_popup(windows.current(), parent, popup.close_on_outside_click)
        });
    }
    let window = gtk_window_new(chrome::window_type());
    chrome::configure(window);
    g_signal_connect_data(
        window,
        c"focus-out-event".as_ptr(),
        chrome::focus_left as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    g_signal_connect_data(
        window,
        c"focus-in-event".as_ptr(),
        chrome::focus_returned as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    let id = WINDOWS.with(|windows| {
        let id = windows.current();
        windows.bind_native(id, window as usize);
        id
    });
    g_signal_connect_data(
        window,
        c"destroy".as_ptr(),
        destroyed as *const c_void,
        id.0 as Ptr,
        null_mut(),
        0,
    );
    field_events::watch_window(window, id);
    if popup.is_none() && model.dialog_window() {
        screen_gaps::dialog_role(window);
    }
    model.set_reduced_motion(frames::reduced_motion(window));
    pointer::watch(window);
    if model.accepts_file_drops() {
        dropping::register(window);
    }
    gtk_window_set_title(window, c(model.title()).as_ptr());
    gtk_window_set_resizable(window, 1);
    if popup.is_none() {
        gtk_window_set_position(window, 1);
    }
    let scroller = gtk_scrolled_window_new(null_mut(), null_mut());
    let stack = gtk_stack_new();
    gtk_stack_set_homogeneous(stack, 0);
    chrome::contain(window, scroller, stack);
    if crate::frame::title_bar(&*model).is_some() {
        g_signal_connect_data(
            window,
            c"window-state-event".as_ptr(),
            chrome::window_state as *const c_void,
            id.0 as Ptr,
            null_mut(),
            0,
        );
    }
    let h = Host {
        clock: Default::default(),
        model,
        window,
        scroller,
        stack,
        scene: None,
        cache: Vec::new(),
        overlay: null_mut(),
        surface: null_mut(),
        size: (0, 0),
        ui: Ui::default(),
        widgets: vec![],
        areas: vec![],
        scroll: Default::default(),
        wants_rows: false,
        fields: vec![],
        actions: HashMap::new(),
        scheduled: 0,
        pulse: 0,
        dispatched: 0,
        created: 0,
        full_rebuild: false,
        legacy_reuse: false,
        trace_render: false,
        render_stats: RenderStats::default(),
        styles: HashMap::new(),
        icons: icons::Cache::new(window),
        theme: Theme::new(window),
        tip: tooltips::Tip::default(),
        pointer: None,
        hovered: Vec::new(),
    };
    HOST.with(|slot| {
        let mut slot = slot.borrow_mut();
        let host = slot.insert(h);
        surface::open(&mut *host.model, handle(window));
        // Before the first placement, which makes room for the menu bar.
        menu::sync(window, &*host.model);
        events::start(window, scroller, &mut *host.model);
        menu::listen(window);
        crate::limits::read(&*host.model);
        host.render();
        let bounds_given =
            host.model.observes_window_events() && host.model.initial_window_bounds().is_some();
        chrome::position(window, host.model.size(), bounds_given);
    });
    limits::apply(window, scroller);
    window
}
pub fn run(model: impl Application + 'static) {
    unsafe {
        gtk_init(null_mut(), null_mut());
        pointer::install();
        insert_window(Box::new(model), true);
        gtk_main();
    }
}
