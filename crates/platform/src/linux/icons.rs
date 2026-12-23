use super::*;

// The first name is the most specific installed icon. Alternate names cover older
// Adwaita versions and themes that provide only the standard names.
fn names(icon: Icon) -> &'static [&'static str] {
    match icon {
        Icon::Download => &[
            "folder-download-symbolic",
            "folder-download",
            "go-down-symbolic",
        ],
        Icon::Swap => &["media-playlist-shuffle-symbolic", "go-jump-symbolic"],
        Icon::Refresh => &[
            "view-refresh-symbolic",
            "software-update-available-symbolic",
        ],
        Icon::Up => &["go-up-symbolic"],
        Icon::Sort => &[
            "view-sort-ascending-symbolic",
            "view-sort-descending-symbolic",
        ],
        Icon::OpenExternal => &["window-new-symbolic", "go-jump-symbolic"],
        Icon::Bolt => &[
            "thunderbolt-symbolic",
            "weather-storm-symbolic",
            "emblem-important-symbolic",
        ],
        Icon::Calculator => &[
            "accessories-calculator-symbolic",
            "applications-utilities-symbolic",
        ],
        Icon::PieChart => &[
            "chart-pie-symbolic",
            "org.gnome.baobab-symbolic",
            "view-statistics-symbolic",
            "utilities-system-monitor-symbolic",
            "x-office-spreadsheet-symbolic",
        ],
        Icon::CheckCircle => &["object-select-symbolic"],
        Icon::CheckCircleFilled => &["object-select-symbolic"],
        Icon::ChevronLeft => &["go-previous-symbolic"],
        Icon::ChevronRight => &["go-next-symbolic"],
        Icon::ChevronDown => &["pan-down-symbolic"],
        Icon::ChevronUp => &["pan-up-symbolic"],
        Icon::Checkmark => &["object-select-symbolic"],
        Icon::CircleFilled => &["media-record-symbolic"],
        Icon::Clock => &[
            "preferences-system-time-symbolic",
            "document-open-recent-symbolic",
        ],
        Icon::History => &[
            "document-open-recent-symbolic",
            "preferences-system-time-symbolic",
        ],
        Icon::Cloud => &[
            "weather-overcast-symbolic",
            "folder-remote-symbolic",
            "folder-remote",
        ],
        Icon::CreditCard => &[
            "application-certificate-symbolic",
            "application-certificate",
        ],
        Icon::Cursor => &[
            "input-mouse-symbolic",
            "input-mouse",
            "input-touchpad-symbolic",
        ],
        Icon::DesktopComputer => &[
            "computer-symbolic",
            "computer",
            "video-display-symbolic",
            "video-display",
        ],
        Icon::Display => &[
            "video-display-symbolic",
            "video-display",
            "computer-symbolic",
            "computer",
        ],
        Icon::Document => &[
            "text-x-generic-symbolic",
            "text-x-generic",
            "document-new-symbolic",
        ],
        Icon::Copy => &[
            "edit-copy-symbolic",
            "x-office-document-symbolic",
            "x-office-document",
        ],
        Icon::RichDocument => &[
            "format-text-rich-symbolic",
            "x-office-document-symbolic",
            "x-office-document",
        ],
        Icon::TextDocument => &[
            "text-x-generic-symbolic",
            "text-x-generic",
            "accessories-text-editor-symbolic",
        ],
        Icon::Archive => &[
            "package-x-generic-symbolic",
            "package-x-generic",
            "media-zip-symbolic",
        ],
        Icon::More => &["view-more-horizontal-symbolic", "view-more-symbolic"],
        Icon::ExternalDrive => &[
            "drive-removable-media-symbolic",
            "drive-removable-media",
            "drive-harddisk-usb-symbolic",
        ],
        Icon::Eye => &["view-reveal-symbolic"],
        Icon::Film => &[
            "video-x-generic-symbolic",
            "video-x-generic",
            "applications-multimedia-symbolic",
        ],
        Icon::Folder => &["folder-symbolic", "folder", "system-file-manager-symbolic"],
        Icon::FolderRemove => &["edit-delete-symbolic", "folder-symbolic", "folder"],
        Icon::FolderFilled => &["folder-symbolic", "folder", "system-file-manager-symbolic"],
        Icon::GameController => &[
            "input-gaming-symbolic",
            "input-gaming",
            "applications-games-symbolic",
        ],
        Icon::Settings => &["preferences-system-symbolic", "preferences-other-symbolic"],
        Icon::Globe => &[
            "web-browser-symbolic",
            "network-workgroup-symbolic",
            "network-workgroup",
        ],
        Icon::Home => &["user-home-symbolic", "user-home", "go-home-symbolic"],
        Icon::RemoteFolder => &[
            "folder-remote-symbolic",
            "folder-remote",
            "weather-overcast-symbolic",
        ],
        Icon::CloudDownload => &[
            "folder-download-symbolic",
            "folder-download",
            "network-receive-symbolic",
        ],
        Icon::Info => &["dialog-information-symbolic", "help-about-symbolic"],
        Icon::InternalDrive => &[
            "drive-harddisk-symbolic",
            "drive-harddisk",
            "drive-harddisk-system-symbolic",
        ],
        Icon::Key => &["dialog-password-symbolic", "changes-prevent-symbolic"],
        Icon::Keyboard => &[
            "input-keyboard-symbolic",
            "input-keyboard",
            "preferences-desktop-keyboard-symbolic",
        ],
        Icon::Laptop => &["computer-symbolic", "computer"],
        Icon::Link => &["emblem-symbolic-link", "web-browser-symbolic"],
        Icon::LockShield => &["security-high-symbolic", "changes-prevent-symbolic"],
        Icon::MiniComputer => &[
            "computer-symbolic",
            "computer",
            "video-display-symbolic",
            "video-display",
        ],
        Icon::Search => &["edit-find-symbolic", "system-search-symbolic"],
        Icon::Network => &[
            "network-workgroup-symbolic",
            "network-workgroup",
            "network-wired-symbolic",
        ],
        Icon::Edit => &["document-edit-symbolic", "accessories-text-editor-symbolic"],
        Icon::People => &["system-users-symbolic", "system-switch-user-symbolic"],
        Icon::VerifiedPerson => &["security-high-symbolic", "user-info-symbolic"],
        Icon::Person => &[
            "avatar-default-symbolic",
            "avatar-default",
            "user-info-symbolic",
        ],
        Icon::PersonFilled => &[
            "avatar-default-symbolic",
            "avatar-default",
            "user-info-symbolic",
        ],
        Icon::Photo => &[
            "image-x-generic-symbolic",
            "image-x-generic",
            "applications-graphics-symbolic",
        ],
        Icon::PhotoCollection => &[
            "image-x-generic-symbolic",
            "image-x-generic",
            "folder-pictures-symbolic",
            "folder-pictures",
        ],
        Icon::Play => &[
            "media-playback-start-symbolic",
            "applications-multimedia-symbolic",
        ],
        Icon::Plus => &["list-add-symbolic", "document-new-symbolic"],
        Icon::SplitView => &["view-dual-symbolic", "view-mirror-symbolic"],
        Icon::Server => &[
            "network-server-symbolic",
            "network-server",
            "network-workgroup-symbolic",
            "network-workgroup",
        ],
        Icon::Sidebar => &["sidebar-show-symbolic", "view-list-symbolic"],
        Icon::Sparkles => &["weather-clear-night-symbolic", "starred-symbolic"],
        Icon::Grid => &["view-grid-symbolic", "view-app-grid-symbolic"],
        Icon::Stack => &["view-restore-symbolic", "window-restore-symbolic"],
        Icon::Star => &["non-starred-symbolic"],
        Icon::StarFilled => &["starred-symbolic"],
        Icon::Table => &[
            "x-office-spreadsheet-symbolic",
            "x-office-spreadsheet",
            "view-list-symbolic",
        ],
        Icon::Terminal => &["utilities-terminal-symbolic", "system-run-symbolic"],
        Icon::TerminalFilled => &["utilities-terminal-symbolic", "system-run-symbolic"],
        Icon::FindInDocument => &["edit-find-replace-symbolic", "system-search-symbolic"],
        Icon::Trash => &["user-trash-symbolic", "user-trash", "edit-delete-symbolic"],
        Icon::Tray => &["folder-download-symbolic", "folder-download"],
        Icon::Waveform => &[
            "audio-x-generic-symbolic",
            "audio-x-generic",
            "audio-volume-high-symbolic",
        ],
        Icon::Activity => &["dialog-information-symbolic"],
        Icon::Close => &["window-close-symbolic", "process-stop-symbolic"],
        _ => &[],
    }
}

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
