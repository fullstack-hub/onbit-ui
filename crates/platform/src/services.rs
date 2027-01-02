//! Desktop services shared by the three native backends.
//! Clipboard and menu functions are called on the application's UI thread.

#[cfg(all(target_os = "linux", feature = "gtk4"))]
#[path = "services/linux4.rs"]
mod os;
#[cfg(all(target_os = "linux", not(feature = "gtk4")))]
#[path = "services/linux.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "services/mac.rs"]
mod os;
#[cfg(windows)]
#[path = "services/windows.rs"]
mod os;

use onbit_core::{MenuItem, media::Raster};

pub fn copy_text(text: &str) -> Result<(), String> {
    if text.contains('\0') {
        return Err("클립보드에 NUL 문자가 있는 텍스트를 넣을 수 없습니다.".into());
    }
    os::copy_text(text)
}

pub fn paste_text() -> Result<String, String> {
    os::paste_text()
}

/// Replaces the clipboard with an image, keeping its transparency.
pub fn copy_image(image: &Raster) -> Result<(), String> {
    os::copy_image(image)
}

/// Reads the clipboard's image as straight alpha RGBA.
pub fn paste_image() -> Result<Raster, String> {
    os::paste_image()
}

/// Posts an accessibility announcement through the native UI backend.
pub fn announce(text: &str) -> Result<(), String> {
    if text.trim().is_empty() || text.contains('\0') {
        return Err("알릴 내용을 입력하십시오.".into());
    }
    os::announce(text)
}

/// Opens a native menu for the current pointer interaction and returns the
/// zero-based selection. Dismissal and an unavailable menu both return None.
pub fn popup_menu(labels: &[&str]) -> Option<usize> {
    if labels.is_empty() || labels.iter().any(|label| label.contains('\0')) {
        return None;
    }
    // A menu asked for with the keyboard opens at its control.
    #[cfg(any(windows, target_os = "linux"))]
    if crate::menu_key::anchor().is_some() {
        let items: Vec<_> = (0..labels.len())
            .map(|index| MenuItem::new(index.to_string(), labels[index]))
            .collect();
        return context_menu(&items, None)?.parse().ok();
    }
    os::popup_menu(labels)
}

/// Opens a native menu with separators, checked and disabled entries, shortcut
/// labels and submenus, and returns the id of the chosen command. `at` is in
/// the calling window's content coordinates, as in `WindowEvent::Pointer`.
/// Without it the menu opens at the pointer, or at the focused control for a
/// right click from the menu key or Shift+F10. The system keeps the menu on the
/// screen. Dismissal and an unavailable menu both return None.
///
/// Shortcuts are labels here. Bind them in `Application::menu_bar` or
/// `Application::window_event`.
pub fn context_menu(items: &[MenuItem], at: Option<[i32; 2]>) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    #[cfg(any(windows, target_os = "linux"))]
    let at = {
        crate::menu_key::shown();
        at.or_else(crate::menu_key::anchor)
    };
    crate::backend::context_menu(&crate::menu::popup(items), at)
}

/// Shows an operating system confirmation dialog on the UI thread.
pub fn confirm(title: &str, message: &str, accept: &str, cancel: &str) -> Result<bool, String> {
    if [title, message, accept, cancel]
        .iter()
        .any(|s| s.contains('\0'))
    {
        return Err("Dialog text contains NUL".into());
    }
    thread_local! { static OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            OPEN.set(false);
        }
    }
    if OPEN.replace(true) {
        return Err("A confirmation dialog is already open".into());
    }
    let _reset = Reset;
    os::confirm(title, message, accept, cancel)
}

/// Opens a system chooser. Cancellation preserves the current attachment.
pub fn pick_file() -> Result<Option<std::path::PathBuf>, String> {
    os::pick_file()
}

/// Round-trip a known string using a temporary selection where supported.
#[cfg(feature = "diagnostics")]
pub fn check_clipboard() -> Result<(), String> {
    os::check_clipboard()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_does_not_start_desktop_services() {
        assert!(copy_text("ab\0cd").is_err());
        assert!(announce("").is_err());
        assert!(announce("ab\0cd").is_err());
        assert_eq!(popup_menu(&[]), None);
        assert_eq!(popup_menu(&["ab\0cd"]), None);
        assert_eq!(context_menu(&[], None), None);
    }
}

/// Action identifier of the enabled native button holding keyboard focus
/// in the active window. Returns None outside the application's UI thread.
pub fn focused_button_id() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        os::focused_button_id()
    }
    #[cfg(any(windows, target_os = "linux"))]
    crate::backend::WINDOWS.with(|windows| {
        windows.ids().into_iter().find_map(|id| {
            let window = windows.native(id)?;
            // Only registered windows on this UI thread have native handles.
            let focus = unsafe { os::focused_control(window) }?;
            windows.scope(id, || crate::focus::buttons::id(focus))?
        })
    })
}
