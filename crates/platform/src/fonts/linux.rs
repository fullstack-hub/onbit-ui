use onbit_core::{Family, Style};
use std::{
    ffi::{CString, c_char, c_void},
    os::unix::ffi::OsStrExt,
    path::Path,
    ptr::null_mut,
};

type Ptr = *mut c_void;
#[link(name = "fontconfig")]
unsafe extern "C" {
    fn FcConfigAppFontAddFile(config: Ptr, file: *const u8) -> i32;
}
#[link(name = "pangocairo-1.0")]
unsafe extern "C" {
    fn pango_cairo_font_map_get_default() -> Ptr;
}
#[link(name = "pangoft2-1.0")]
unsafe extern "C" {
    fn pango_fc_font_map_get_type() -> usize;
    fn pango_fc_font_map_config_changed(map: Ptr);
}
#[link(name = "pango-1.0")]
unsafe extern "C" {
    fn pango_font_map_get_serial(map: Ptr) -> u32;
    fn pango_font_map_create_context(map: Ptr) -> Ptr;
    fn pango_layout_new(context: Ptr) -> Ptr;
    fn pango_layout_set_text(layout: Ptr, text: *const c_char, length: i32);
    fn pango_layout_set_font_description(layout: Ptr, description: Ptr);
    fn pango_layout_get_pixel_size(layout: Ptr, width: *mut i32, height: *mut i32);
    fn pango_font_description_new() -> Ptr;
    fn pango_font_description_set_family(description: Ptr, family: *const c_char);
    fn pango_font_description_set_weight(description: Ptr, weight: i32);
    fn pango_font_description_set_absolute_size(description: Ptr, size: f64);
    fn pango_font_description_free(description: Ptr);
}
#[cfg(not(feature = "gtk4"))]
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_screen_get_default() -> Ptr;
    fn gdk_pango_context_get() -> Ptr;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_type_check_instance_is_a(instance: Ptr, type_: usize) -> i32;
    fn g_object_unref(object: Ptr);
}

pub(crate) fn register(path: &Path) -> Result<(), String> {
    let failed = || format!("{}: 글꼴을 등록할 수 없습니다.", path.display());
    let file = CString::new(path.as_os_str().as_bytes()).map_err(|_| failed())?;
    // SAFETY: the path is terminated, and null selects the current configuration.
    unsafe {
        if FcConfigAppFontAddFile(null_mut(), file.as_ptr().cast()) == 0 {
            return Err(failed());
        }
        let map = pango_cairo_font_map_get_default();
        if g_type_check_instance_is_a(map, pango_fc_font_map_get_type()) != 0 {
            pango_fc_font_map_config_changed(map);
        }
    }
    Ok(())
}

// Size, weight and family list, shared by the label's CSS and measurement.
fn face(style: Style) -> (f64, u16, String) {
    let (size, bold, mono) = style.font();
    let generic = if mono { "monospace" } else { "sans-serif" };
    match style.custom_font() {
        Some(font) => {
            let family = match font.face_family() {
                Family::Named(name) => format!("{name},{generic}"),
                _ => generic.to_owned(),
            };
            (font.size(), font.face_weight().value(), family)
        }
        None => (
            f64::from(size),
            if bold { 700 } else { 400 },
            generic.to_owned(),
        ),
    }
}

/// The GTK style of a label.
pub(crate) fn css(style: Style) -> String {
    let (size, weight, family) = face(style);
    let family = match style.custom_font().map(|font| font.face_family()) {
        Some(Family::Named(name)) => {
            let generic = family.rsplit(',').next().unwrap_or("sans-serif");
            format!("\"{name}\",{generic}")
        }
        _ => family,
    };
    format!(
        "font-size:{size}px; font-weight:{weight};font-family:{family};color:#{:06x};",
        style.rgb()
    )
}

pub(super) fn metrics_context() -> u64 {
    // SAFETY: Pango owns the calling thread's default map. A configuration
    // change increments the map serial, invalidating prior measurements.
    unsafe {
        let map = pango_cairo_font_map_get_default();
        u64::from(pango_font_map_get_serial(map))
    }
}

pub(crate) fn measure(text: &str, style: Style) -> (i32, i32) {
    let (size, weight, family) = face(style);
    let Ok(family) = CString::new(family) else {
        return (0, 0);
    };
    let shown = if text.is_empty() { " " } else { text };
    // SAFETY: every object created here is released, and the text outlives the call.
    unsafe {
        // The screen's context carries its font options. Without a display,
        // as in tests, measure with the default font map.
        #[cfg(feature = "gtk4")]
        let context = pango_font_map_create_context(pango_cairo_font_map_get_default());
        #[cfg(not(feature = "gtk4"))]
        let context = if gdk_screen_get_default().is_null() {
            pango_font_map_create_context(pango_cairo_font_map_get_default())
        } else {
            gdk_pango_context_get()
        };
        let layout = pango_layout_new(context);
        let description = pango_font_description_new();
        pango_font_description_set_family(description, family.as_ptr());
        pango_font_description_set_weight(description, i32::from(weight));
        pango_font_description_set_absolute_size(description, size * 1024.);
        pango_layout_set_font_description(layout, description);
        pango_layout_set_text(layout, shown.as_ptr().cast(), shown.len() as i32);
        let (mut width, mut height) = (0, 0);
        pango_layout_get_pixel_size(layout, &mut width, &mut height);
        pango_font_description_free(description);
        g_object_unref(layout);
        g_object_unref(context);
        // One pixel keeps an exact fit from being ellipsized.
        let width = if text.is_empty() { 0 } else { width + 1 };
        (width, height)
    }
}
