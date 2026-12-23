//! Rules for the parts of a window that follow the theme beside its content:
//! the scroll bars, the check boxes of an application accent, and the title and
//! menu bars of a dark window.
use super::*;
use crate::bars::{ACTIVE_ALPHA, ALPHA, MARGIN, SHORTEST, WIDE, WIDTH, app_accent};

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_x11_window_set_theme_variant(window: Ptr, variant: *const std::ffi::c_char);
    fn gdk_window_get_display(window: Ptr) -> Ptr;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_type_from_name(name: *const std::ffi::c_char) -> usize;
    fn g_type_check_instance_is_a(instance: Ptr, kind: usize) -> i32;
}

/// The rules for the window of `scope`, with scroll bar thumbs in `bar`.
pub(super) fn css(scope: &str, theme: onbit_core::Theme, bar: u32, contrast: bool) -> String {
    let [r, g, b] = [16, 8, 0].map(|shift| (bar >> shift) & 255);
    let window = format!(".{scope}");
    let mut css = String::new();
    // High contrast themes keep their own bars.
    if !contrast {
        let edge = MARGIN;
        css.push_str(&format!(
            "{window} scrollbar, {window} scrollbar trough {{ background: transparent; border: none; box-shadow: none; }}
{window} scrollbar slider, {window} scrollbar.overlay-indicator:not(.dragging):not(.hovering) slider {{ min-width: {WIDTH}px; min-height: {WIDTH}px; margin: 0; border: {edge}px solid transparent; border-radius: 8px; background-clip: padding-box; background-color: rgba({r},{g},{b},{ALPHA}); }}
{window} scrollbar.vertical slider {{ min-height: {SHORTEST}px; }}
{window} scrollbar.horizontal slider {{ min-width: {SHORTEST}px; }}
{window} scrollbar.hovering slider, {window} scrollbar.dragging slider {{ background-color: rgba({r},{g},{b},{ACTIVE_ALPHA}); }}
{window} scrollbar.vertical.hovering slider, {window} scrollbar.vertical.dragging slider {{ min-width: {WIDE}px; }}
{window} scrollbar.horizontal.hovering slider, {window} scrollbar.horizontal.dragging slider {{ min-height: {WIDE}px; }}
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
    if theme.is_dark() && !contrast {
        let bar = theme.fill(Fill::SurfaceContainer);
        let ink = theme.ink(Style::Body);
        let border = theme.fill(Fill::Outline);
        let selected = theme.fill(Fill::Selected);
        css.push_str(&format!(
            "{window} headerbar.titlebar, {window} headerbar.titlebar:backdrop, {window} menubar, {window} menubar:backdrop {{ background-image: none; background-color: #{bar:06x}; color: #{ink:06x}; border-color: #{border:06x}; box-shadow: none; text-shadow: none; }}
{window} headerbar.titlebar label, {window} headerbar.titlebar button, {window} menubar > menuitem, {window} menubar > menuitem label {{ color: #{ink:06x}; text-shadow: none; -gtk-icon-shadow: none; }}
{window} headerbar.titlebar button {{ background-image: none; background-color: transparent; border-color: transparent; box-shadow: none; }}
{window} headerbar.titlebar button:hover, {window} menubar > menuitem:hover {{ background-color: #{selected:06x}; }}
"
        ));
    }
    css
}

/// Tell an X11 window manager, which draws the title bar itself, the variant.
pub(super) unsafe fn frame(window: Ptr, dark: bool) {
    let surface = pointer::gtk_widget_get_window(window);
    let x11 = g_type_from_name(c"GdkX11Display".as_ptr());
    if surface.is_null()
        || x11 == 0
        || g_type_check_instance_is_a(gdk_window_get_display(surface), x11) == 0
    {
        return;
    }
    let variant = if dark { c"dark" } else { c"" };
    gdk_x11_window_set_theme_variant(surface, variant.as_ptr());
}

/// The frame can be told only once the window exists on the display.
pub(super) unsafe extern "C" fn realized(window: Ptr, _: Ptr) {
    let id = WINDOWS.with(Windows::current);
    let dark = in_window(id, || {
        HOST.with(|slot| {
            let slot = slot.try_borrow().ok()?;
            Some(slot.as_ref()?.ui.dark)
        })
    });
    if let Some(Some(dark)) = dark {
        frame(window, dark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::Theme;

    #[test]
    fn the_rules_follow_the_theme_and_load_in_gtk() {
        let light = css("w", Theme::Light, 0x102030, false);
        assert!(light.contains("rgba(16,32,48,0.28)"));
        assert!(!light.contains("menubar") && !light.contains("checkbutton"));
        let dark = css("w", Theme::Dark.with_colors(0x008000, 0x800080), 0, false);
        assert!(dark.contains("menubar") && dark.contains("check:checked"));
        assert!(!css("w", Theme::Dark, 0, true).contains("scrollbar"));
        gtk_test(|| {
            let dark = css("w", Theme::Dark.with_colors(0x008000, 0x800080), 0, false);
            let data = c(&dark);
            unsafe {
                #[link(name = "gtk-3")]
                unsafe extern "C" {
                    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
                    fn gtk_css_provider_load_from_data(
                        provider: Ptr,
                        data: *const std::ffi::c_char,
                        length: isize,
                        error: *mut Ptr,
                    ) -> i32;
                }
                assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
                let provider = css_provider("");
                let mut error = null_mut();
                let loaded =
                    gtk_css_provider_load_from_data(provider, data.as_ptr(), -1, &mut error);
                assert!(loaded != 0 && error.is_null());
                g_object_unref(provider);
            }
        });
    }
}
