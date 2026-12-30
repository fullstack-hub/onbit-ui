use super::*;

use crate::gtk_shared::names;
#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_icon_theme_get_default() -> Ptr;
    fn gtk_icon_theme_has_icon(theme: Ptr, name: Str) -> i32;
    #[cfg(feature = "diagnostics")]
    fn gtk_icon_theme_load_icon(
        theme: Ptr,
        name: Str,
        size: i32,
        flags: u32,
        error: *mut Ptr,
    ) -> Ptr;
}

pub(super) const MISSING: &str = "image-missing";

/// Requires an initialized GTK application and executes on its main thread.
pub(super) unsafe fn resolve(name: &str) -> &str {
    let theme = gtk_icon_theme_get_default();
    if theme.is_null() {
        return MISSING;
    }

    if let Some(icon) = Icon::from_name(name) {
        return names(icon)
            .iter()
            .copied()
            .find(|name| gtk_icon_theme_has_icon(theme, c(name).as_ptr()) != 0)
            .unwrap_or(MISSING);
    }

    // Preserve the open name API for a caller with its own GTK theme icons.
    if gtk_icon_theme_has_icon(theme, c(name).as_ptr()) != 0 {
        name
    } else {
        MISSING
    }
}

#[cfg(feature = "diagnostics")]
pub(super) unsafe fn verify() {
    let theme = gtk_icon_theme_get_default();
    assert!(!theme.is_null(), "no current GTK icon theme");
    for &name in ICON_NAMES {
        let resolved = resolve(name);
        assert_ne!(resolved, MISSING, "missing GTK icon {name}");
        let pixbuf = gtk_icon_theme_load_icon(theme, c(resolved).as_ptr(), 24, 0, null_mut());
        assert!(
            !pixbuf.is_null(),
            "could not load GTK icon {name} as {resolved}"
        );
        g_object_unref(pixbuf);
    }
    println!("native_icons={}/{}", ICON_NAMES.len(), ICON_NAMES.len());
}

// Render symbolic icons once per theme, scale, size, and foreground color.
mod surfaces;
#[cfg(feature = "diagnostics")]
pub(super) use surfaces::verifies_surface;
pub(super) use surfaces::{Cache, forget};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_common_icon_has_themed_candidates() {
        for &icon in Icon::ALL {
            assert!(!names(icon).is_empty(), "{}", icon.as_str());
            assert!(!names(icon).contains(&MISSING));
        }
    }
}
