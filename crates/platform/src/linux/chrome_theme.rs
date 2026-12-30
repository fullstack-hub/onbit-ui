//! Rules for the parts of a window that follow the theme beside its content:
//! the scroll bars, the check boxes of an application accent, and the title and
//! menu bars of a dark window.
use super::indicators::IDLE;
use super::*;
use crate::bars::{ACTIVE_ALPHA, ALPHA, FADE_MS, MARGIN, SHORTEST, WIDE, WIDTH, app_accent};

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_x11_window_set_theme_variant(window: Ptr, variant: *const std::ffi::c_char);
    fn gdk_window_get_display(window: Ptr) -> Ptr;
}
#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_menu_item_get_submenu(item: Ptr) -> Ptr;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_type_from_name(name: *const std::ffi::c_char) -> usize;
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
    fn g_object_set_data(object: Ptr, key: *const std::ffi::c_char, data: Ptr);
}

/// The rules for the window of `scope`, with scroll bar thumbs in `bar`.
pub(super) fn css(scope: &str, theme: onbit_core::Theme, bar: u32, contrast: bool) -> String {
    let [r, g, b] = [16, 8, 0].map(|shift| (bar >> shift) & 255);
    let window = format!(".{scope}");
    // GTK 3 includes the shadow in its size hints. Interpolating it on
    // restore can leave the content wider than its minimum by a few pixels.
    let mut css = format!("{window} > decoration {{ transition: none; }}\n");
    // High contrast themes keep their own bars.
    if !contrast {
        let edge = MARGIN;
        css.push_str(&format!(
            "{window} scrollbar, {window} scrollbar trough {{ background: transparent; border: none; box-shadow: none; }}
{window} scrollbar slider, {window} scrollbar.overlay-indicator:not(.dragging):not(.hovering) slider {{ min-width: {WIDTH}px; min-height: {WIDTH}px; margin: 0; border: {edge}px solid transparent; border-radius: 8px; background-clip: padding-box; background-color: rgba({r},{g},{b},{ALPHA}); }}
{window} scrollbar slider {{ transition: background-color {FADE_MS}ms; }}
{window} scrollbar.vertical slider {{ min-height: {SHORTEST}px; }}
{window} scrollbar.horizontal slider {{ min-width: {SHORTEST}px; }}
{window} scrollbar.hovering slider, {window} scrollbar.dragging slider {{ background-color: rgba({r},{g},{b},{ACTIVE_ALPHA}); }}
{window} scrollbar.vertical.hovering slider, {window} scrollbar.vertical.dragging slider {{ min-width: {WIDE}px; }}
{window} scrollbar.horizontal.hovering slider, {window} scrollbar.horizontal.dragging slider {{ min-height: {WIDE}px; }}
{window} scrollbar.{IDLE}.{IDLE}.{IDLE}.{IDLE}:not(.dragging) slider {{ background-color: transparent; }}
{window} scrolledwindow undershoot, {window} scrolledwindow overshoot {{ background: none; border: none; box-shadow: none; }}
"
        ));
    }
    if app_accent(theme) {
        let (accent, ink) = theme.pair(Fill::Blue);
        css.push_str(&format!(
            "{window} checkbutton check:checked, {window} checkbutton check:indeterminate {{ background-image: none; background-color: #{accent:06x}; border-color: #{accent:06x}; color: #{ink:06x}; }}
"
        ));
    }
    if app_accent(theme) && !contrast {
        let (fill, ink) = theme.pair(Fill::Selected);
        css.push_str(&format!(
            "{window} entry selection, {window} textview text selection {{ background-color: #{fill:06x}; color: #{ink:06x}; }}
"
        ));
    }
    if !contrast {
        css.push_str(&popups(scope, theme));
    }
    // The bars continue the window in either theme. A desktop with a dark
    // setting would otherwise keep them dark under a light application.
    // A faint line parts them from the content.
    if !contrast {
        let bar = theme.fill(Fill::Canvas);
        let ink = theme.ink(Style::Body);
        let border = theme.fill(Fill::Line);
        let selected = theme.fill(Fill::Selected);
        css.push_str(&format!(
            "{window} headerbar.titlebar, {window} headerbar.titlebar:backdrop, {window} menubar, {window} menubar:backdrop {{ background-image: none; background-color: #{bar:06x}; color: #{ink:06x}; border-color: #{border:06x}; box-shadow: none; text-shadow: none; }}
{window} headerbar.titlebar label, {window} headerbar.titlebar button, {window} menubar > menuitem, {window} menubar > menuitem label {{ color: #{ink:06x}; text-shadow: none; -gtk-icon-shadow: none; }}
{window} headerbar.titlebar button {{ background-image: none; background-color: transparent; border-color: transparent; box-shadow: none; }}
{window} headerbar.titlebar button:hover, {window} menubar > menuitem:hover {{ background-color: #{selected:06x}; }}
"
        ));
    }
    if theme.is_dark() && !contrast {
        let mark = theme.ink(Style::Muted);
        css.push_str(&format!(
            "{window} checkbutton check:not(:checked):not(:indeterminate), {window} radiobutton radio:not(:checked) {{ background-image: none; background-color: transparent; border-color: #{mark:06x}; box-shadow: none; }}
"
        ));
    }
    css
}

/// The title bar that GTK draws for a window, in the color of the window.
pub(super) fn blended(scope: &str, blend: crate::frame::Blend) -> String {
    let background = format!("#{:06x}", blend.background);
    let ink = format!("#{:06x}", blend.ink);
    let bar = format!(".{scope} headerbar.titlebar");
    let title = if blend.hide_title {
        "transparent"
    } else {
        &ink
    };
    format!(
        "{bar}, {bar}:backdrop {{ background-image: none; background-color: {background}; color: {ink}; border-color: {background}; box-shadow: none; text-shadow: none; }}
{bar} button, {bar} button image {{ color: {ink}; text-shadow: none; -gtk-icon-shadow: none; }}
{bar} label, {bar}:backdrop label {{ color: {title}; text-shadow: none; }}
"
    )
}

/// Menus, which are windows of their own, and the window buttons over content.
/// Both follow the application's theme, whatever the desktop's setting is.
fn popups(scope: &str, theme: onbit_core::Theme) -> String {
    let surface = theme.fill(Fill::Card);
    let border = theme.fill(Fill::Line);
    let selected = theme.fill(Fill::Selected);
    let ink = theme.ink(Style::Body);
    let muted = theme.ink(Style::Muted);
    let menu = format!("menu.{scope}");
    let buttons = format!(".{scope} headerbar.onbit-window-buttons button");
    format!(
        "{menu} {{ background-image: none; background-color: #{surface:06x}; color: #{ink:06x}; border: 1px solid #{border:06x}; }}
{menu} menuitem {{ background-image: none; background-color: transparent; color: #{ink:06x}; text-shadow: none; -gtk-icon-shadow: none; }}
{menu} menuitem label, {menu} menuitem arrow {{ color: inherit; text-shadow: none; }}
{menu} menuitem:hover {{ background-color: #{selected:06x}; color: #{ink:06x}; }}
{menu} menuitem accelerator {{ color: #{muted:06x}; }}
{menu} menuitem:disabled, {menu} menuitem:disabled label, {menu} menuitem:disabled accelerator {{ color: #{muted:06x}; }}
{menu} separator {{ background-color: #{border:06x}; min-height: 1px; }}
{buttons}, {buttons} image {{ color: #{ink:06x}; background-image: none; background-color: transparent; border-color: transparent; box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; opacity: 1; }}
{buttons}:hover {{ background-color: #{selected:06x}; }}
{buttons}:backdrop, {buttons}:backdrop image {{ color: #{muted:06x}; }}
"
    )
}

/// Give a menu and its submenus the colors of `window`.
pub(super) unsafe fn dress_menu(menu: Ptr, window: Ptr) {
    let scope = c(&format!("onbit-window-{:x}", window as usize));
    gtk_style_context_add_class(gtk_widget_get_style_context(menu), scope.as_ptr());
    for item in scroll::children(menu, null_mut()) {
        let submenu = gtk_menu_item_get_submenu(item);
        if !submenu.is_null() {
            dress_menu(submenu, window);
        }
    }
}

/// The menu that GTK builds for a text input on a right press.
pub(super) unsafe fn watch_text_menu(input: Ptr) {
    g_signal_connect_data(
        input,
        c"populate-popup".as_ptr(),
        text_menu as *const std::ffi::c_void,
        null_mut(),
        null_mut(),
        0,
    );
}

unsafe extern "C" fn text_menu(input: Ptr, menu: Ptr, _: Ptr) {
    dress_menu(menu, gtk_widget_get_toplevel(input));
}

const DARK: &std::ffi::CStr = c"onbit-dark-frame";

/// Tell an X11 window manager, which draws the title bar itself, the variant.
pub(super) unsafe fn frame(window: Ptr, dark: bool) {
    let mark = if dark { 2 } else { 1 };
    g_object_set_data(window, DARK.as_ptr(), mark as Ptr);
    tell(window);
}

/// The frame can be told only once the window exists on the display.
pub(super) unsafe fn watch(window: Ptr) {
    g_signal_connect_data(
        window,
        c"realize".as_ptr(),
        realized as *const std::ffi::c_void,
        null_mut(),
        null_mut(),
        0,
    );
}

unsafe extern "C" fn realized(window: Ptr, _: Ptr) {
    tell(window);
}

unsafe fn tell(window: Ptr) {
    let mark = g_object_get_data(window, DARK.as_ptr()) as usize;
    let surface = pointer::gtk_widget_get_window(window);
    let x11 = g_type_from_name(c"GdkX11Display".as_ptr());
    if mark == 0
        || surface.is_null()
        || x11 == 0
        || g_type_check_instance_is_a(gdk_window_get_display(surface), x11) == 0
    {
        return;
    }
    let variant = if mark == 2 { c"dark" } else { c"" };
    gdk_x11_window_set_theme_variant(surface, variant.as_ptr());
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::Theme;

    #[test]
    fn a_blended_title_bar_takes_the_window_color_and_hides_its_title() {
        let mut blend = crate::frame::Blend {
            background: 0x102030,
            ink: 0xf0f0f0,
            hide_title: false,
        };
        let shown = blended("w", blend);
        assert!(shown.contains("background-color: #102030"));
        assert!(!shown.contains("transparent"));
        blend.hide_title = true;
        let hidden = blended("w", blend);
        assert!(hidden.contains("color: transparent"));
        gtk_test(|| unsafe {
            #[link(name = "gtk-3")]
            unsafe extern "C" {
                fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
            }
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            let provider = css_provider("");
            let data = c(&blended(
                "w",
                crate::frame::Blend {
                    background: 0,
                    ink: 0,
                    hide_title: true,
                },
            ));
            let mut error: Ptr = null_mut();
            let loaded = gtk_css_provider_load_from_data(
                provider,
                data.as_ptr(),
                -1,
                (&raw mut error).cast(),
            );
            assert!(loaded != 0 && error.is_null());
            g_object_unref(provider);
        });
    }

    #[test]
    fn the_rules_follow_the_theme_and_load_in_gtk() {
        let light = css("w", Theme::Light, 0x102030, false);
        assert!(light.contains("rgba(16,32,48,0.28)"));
        assert!(light.contains("menubar") && !light.contains("checkbutton"));
        assert!(!css("w", Theme::Light, 0, true).contains("menubar"));
        assert!(!light.contains("entry selection"));
        assert!(!css("w", Theme::Dark, 0, true).contains("checkbutton"));
        let dark = css("w", Theme::Dark.with_colors(0x008000, 0x800080), 0, false);
        assert!(dark.contains("menubar") && dark.contains("check:checked"));
        assert!(dark.contains("check:not(:checked)") && dark.contains("entry selection"));
        assert!(!css("w", Theme::Dark, 0, true).contains("scrollbar"));
        gtk_test(|| {
            let dark = css("w", Theme::Dark.with_colors(0x008000, 0x800080), 0, false);
            let data = c(&dark);
            unsafe {
                #[link(name = "gtk-3")]
                unsafe extern "C" {
                    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
                }
                assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
                let provider = css_provider("");
                let mut error: Ptr = null_mut();
                let loaded = gtk_css_provider_load_from_data(
                    provider,
                    data.as_ptr(),
                    -1,
                    (&raw mut error).cast(),
                );
                assert!(loaded != 0 && error.is_null());
                g_object_unref(provider);
            }
        });
    }
}

#[cfg(test)]
mod popup_tests {
    use super::*;
    use onbit_core::Theme;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_menu_new() -> Ptr;
        fn gtk_menu_item_new_with_label(label: *const std::ffi::c_char) -> Ptr;
        fn gtk_menu_item_set_submenu(item: Ptr, menu: Ptr);
        fn gtk_menu_shell_append(shell: Ptr, child: Ptr);
        fn gtk_bin_get_child(bin: Ptr) -> Ptr;
        fn gtk_widget_get_screen(widget: Ptr) -> Ptr;
        fn gtk_widget_destroy(widget: Ptr);
        fn gtk_widget_set_state_flags(widget: Ptr, flags: i32, clear: i32);
        fn gtk_widget_get_state_flags(widget: Ptr) -> u32;
        fn gtk_style_context_get_color(context: Ptr, state: u32, color: *mut [f64; 4]);
        fn gtk_style_context_get_background_color(context: Ptr, state: u32, color: *mut [f64; 4]);
        fn gtk_style_context_add_provider_for_screen(screen: Ptr, provider: Ptr, priority: u32);
        fn gtk_style_context_remove_provider_for_screen(screen: Ptr, provider: Ptr);
    }
    #[link(name = "gobject-2.0")]
    unsafe extern "C" {
        fn g_object_ref_sink(object: Ptr) -> Ptr;
    }

    fn rgb(color: [f64; 4]) -> u32 {
        color[..3]
            .iter()
            .fold(0, |out, &part| out << 8 | (part * 255.).round() as u32)
    }
    unsafe fn read(widget: Ptr, background: bool) -> u32 {
        let context = gtk_widget_get_style_context(widget);
        let state = gtk_widget_get_state_flags(widget);
        let mut color = [0.; 4];
        if background {
            gtk_style_context_get_background_color(context, state, &mut color);
        } else {
            gtk_style_context_get_color(context, state, &mut color);
        }
        rgb(color)
    }

    #[test]
    fn menus_and_submenus_take_the_colors_of_their_window() {
        gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            for theme in [Theme::Dark, Theme::Light] {
                let menu = g_object_ref_sink(gtk_menu_new());
                let item = gtk_menu_item_new_with_label(c"More".as_ptr());
                let child = gtk_menu_new();
                let nested = gtk_menu_item_new_with_label(c"Paste".as_ptr());
                gtk_menu_shell_append(child, nested);
                gtk_menu_item_set_submenu(item, child);
                gtk_menu_shell_append(menu, item);
                let window = 0x222 as Ptr;
                let data = c(&css("onbit-window-222", theme, 0, false));
                let provider = css_provider("");
                gtk_css_provider_load_from_data(provider, data.as_ptr(), -1, null_mut());
                let screen = gtk_widget_get_screen(menu);
                gtk_style_context_add_provider_for_screen(screen, provider, 601);
                dress_menu(menu, window);
                for menu in [menu, child] {
                    assert_eq!(read(menu, true), theme.fill(Fill::Card));
                }
                let ink = theme.ink(Style::Body);
                for label in [item, nested].map(|item| gtk_bin_get_child(item)) {
                    assert_eq!(read(label, false), ink);
                }
                // GTK_STATE_FLAG_PRELIGHT, then GTK_STATE_FLAG_INSENSITIVE
                gtk_widget_set_state_flags(item, 1 << 1, 1);
                assert_eq!(read(item, true), theme.fill(Fill::Selected));
                gtk_widget_set_state_flags(item, 1 << 3, 1);
                assert_eq!(
                    read(gtk_bin_get_child(item), false),
                    theme.ink(Style::Muted)
                );
                gtk_style_context_remove_provider_for_screen(screen, provider);
                g_object_unref(provider);
                gtk_widget_destroy(menu);
                g_object_unref(menu);
            }
        });
    }

    /// The menu bar as it is drawn, on a desktop set to the other theme, and
    /// after the application changes its theme while the window stays.
    #[test]
    fn the_menu_bar_follows_the_application_not_the_desktop() {
        #[link(name = "gtk-3")]
        unsafe extern "C" {
            fn gtk_window_new(kind: i32) -> Ptr;
            fn gtk_menu_bar_new() -> Ptr;
            fn gtk_container_add(container: Ptr, child: Ptr);
            fn gtk_settings_get_default() -> Ptr;
        }
        #[link(name = "gobject-2.0")]
        unsafe extern "C" {
            fn g_object_set(object: Ptr, name: *const std::ffi::c_char, ...);
        }
        gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            let settings = gtk_settings_get_default();
            let prefer = c"gtk-application-prefer-dark-theme";
            let window = gtk_window_new(0);
            gtk_style_context_add_class(
                gtk_widget_get_style_context(window),
                c"onbit-window-333".as_ptr(),
            );
            let bar = gtk_menu_bar_new();
            let item = gtk_menu_item_new_with_label(c"File".as_ptr());
            gtk_menu_shell_append(bar, item);
            gtk_container_add(window, bar);
            let provider = css_provider("");
            let screen = gtk_widget_get_screen(window);
            gtk_style_context_add_provider_for_screen(screen, provider, 601);
            for desktop_dark in [1_i32, 0] {
                g_object_set(settings, prefer.as_ptr(), desktop_dark, null_mut::<()>());
                for theme in [Theme::Light, Theme::Dark, Theme::Light] {
                    let data = c(&css("onbit-window-333", theme, 0, false));
                    gtk_css_provider_load_from_data(provider, data.as_ptr(), -1, null_mut());
                    let case = format!("desktop dark {desktop_dark}, {theme:?}");
                    assert_eq!(read(bar, true), theme.fill(Fill::Canvas), "{case}");
                    assert_eq!(
                        read(gtk_bin_get_child(item), false),
                        theme.ink(Style::Body),
                        "{case}"
                    );
                }
            }
            gtk_style_context_remove_provider_for_screen(screen, provider);
            g_object_unref(provider);
            gtk_widget_destroy(window);
        });
    }

    #[test]
    fn the_window_buttons_and_scroll_edges_have_rules() {
        let dark = css("w", Theme::Dark, 0, false);
        let ink = format!("color: #{:06x}", Theme::Dark.ink(Style::Body));
        let buttons = dark
            .lines()
            .find(|line| line.starts_with(".w headerbar.onbit-window-buttons button,"))
            .expect("the buttons over the content");
        assert!(buttons.contains(&ink));
        assert!(dark.contains("button:backdrop image"));
        assert!(dark.contains(
            "scrolledwindow undershoot, .w scrolledwindow overshoot { background: none;"
        ));
        let selection = "textview text selection { background: @ACCENT@";
        assert!(crate::linux::native_css(false).contains(selection));
        assert!(!crate::linux::native_css(true).contains("selection"));
        let contrast = css("w", Theme::Dark, 0, true);
        assert!(!contrast.contains("undershoot") && !contrast.contains("menu.w"));
    }
}
