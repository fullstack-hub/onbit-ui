//! Shared native GTK control identity and icon names.
use onbit_core::{Icon, Item, Kind, Ui};

fn compatible(next: &Item, old: &Item, moved: bool) -> bool {
    if next.action.is_empty() != old.action.is_empty() {
        return false;
    }
    if moved && (next.action.is_empty() || next.action != old.action) {
        return false;
    }
    (match (&next.kind, &old.kind) {
        (Kind::Text(_), Kind::Text(_))
        | (Kind::Icon(_, _), Kind::Icon(_, _))
        | (Kind::Box(_, _), Kind::Box(_, _))
        | (Kind::Btn(_), Kind::Btn(_)) => true,
        // The action identifies an editor document or a checkbox's value.
        // Retaining a focused editor across an action change would move its
        // GTK caret and IME preedit to a different document.
        (Kind::Field(new), Kind::Field(old)) => new == old,
        (Kind::Radio { group: new, .. }, Kind::Radio { group: old, .. }) => new == old,
        (Kind::Calendar(_), Kind::Calendar(_)) => next.action == old.action,
        (Kind::Range(a), Kind::Range(b)) => {
            next.action == old.action && a.min() == b.min() && a.max() == b.max()
        }
        (Kind::Switch(_), Kind::Switch(_)) => true,
        (Kind::Check(_), Kind::Check(_))
        | (Kind::Progress(_), Kind::Progress(_))
        | (Kind::IndeterminateProgress, Kind::IndeterminateProgress) => true,
        _ => false,
    }) && (!matches!(next.kind, Kind::Field(_) | Kind::Check(_)) || next.action == old.action)
}

/// First keep widgets that match exactly, including widgets shifted by an
/// insertion. Fill unclaimed slots with same-type controls that GTK can update.
pub(crate) fn plan(next: &Ui, old: &Ui) -> Vec<Option<usize>> {
    // With a stable, strictly ordered hierarchy every native parent and
    // rectangle identifies at most one old widget. The same-slot decisions
    // below are then identical to the general insertion/removal planner.
    if next.items.len() == old.items.len()
        && !next.items.is_empty()
        && (old.items.len() < 2 || old.place(0) < old.place(1))
        && next.items.iter().enumerate().all(|(i, item)| {
            let previous = &old.items[i];
            next.place(i) == old.place(i)
                && next.looks.contains_key(&i) == old.looks.contains_key(&i)
                && next.is_segment(i) == old.is_segment(i)
                && next.placeholders.contains_key(&i) == old.placeholders.contains_key(&i)
                && compatible(item, previous, false)
        })
        && old
            .items
            .iter()
            .enumerate()
            .map(|(i, _)| old.place(i))
            .try_fold(None, |last, place| {
                last.is_none_or(|prior| prior < place)
                    .then_some(Some(place))
            })
            .is_some()
    {
        return (0..next.items.len()).map(Some).collect();
    }
    plan_general(next, old)
}

// GTK 4 moves passive widgets inside a fixed parent. In a RowList
// each label and icon must stay available for whole-row recycling.
fn movable_decoration(ui: &Ui, i: usize) -> bool {
    cfg!(feature = "gtk4")
        && ui.items[i].action.is_empty()
        && matches!(
            ui.items[i].kind,
            Kind::Text(_) | Kind::Icon(..) | Kind::Box(..)
        )
        && ui.scroll_of(i).is_none_or(|area| {
            ui.gestures[ui.scrolls[area].gestures.clone()]
                .iter()
                .all(|g| !matches!(g, onbit_core::Gesture::Rows { .. }))
        })
}

fn plan_general(next: &Ui, old: &Ui) -> Vec<Option<usize>> {
    let mut mapping = next.reuse_from(old);
    let mut used = vec![false; old.items.len()];
    for index in mapping.iter().flatten() {
        used[*index] = true;
    }
    for (i, hit) in mapping.iter_mut().enumerate() {
        if hit.is_none()
            && i < old.items.len()
            && !used[i]
            && next.place(i).0 == old.place(i).0
            && next.looks.contains_key(&i) == old.looks.contains_key(&i)
            && next.is_segment(i) == old.is_segment(i)
            && next.placeholders.contains_key(&i) == old.placeholders.contains_key(&i)
            && compatible(
                &next.items[i],
                &old.items[i],
                next.place(i) != old.place(i) && !movable_decoration(next, i),
            )
        {
            *hit = Some(i);
        }
    }
    mapping
}

// The first name is the most specific installed icon. Alternate names cover older
// Adwaita versions and themes that provide only the standard names.
pub(crate) fn names(icon: Icon) -> &'static [&'static str] {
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

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, Button, Fill, ScrollAxes, Style};

    #[test]
    fn stable_layout_planning_matches_the_general_planner() {
        fn scene(version: usize, duplicate: bool, field_key: &str) -> Ui {
            let mut ui = Ui::default();
            ui.panel([0, 0, 240, 20], Fill::Card, 0);
            ui.text([0, 24, 240, 20], format!("Page {version}"), Style::Body);
            ui.button(
                [0, 48, 240, 20],
                format!("Row {version}"),
                Action::set("selected", version.to_string()),
                Button::Row,
            );
            ui.field(
                [0, if duplicate { 48 } else { 72 }, 240, 20],
                "Name",
                field_key,
                false,
            );
            ui
        }
        for (old, next) in [
            (scene(0, false, "field"), scene(1, false, "field")),
            (scene(0, true, "field"), scene(1, true, "field")),
            (scene(0, false, "field"), scene(1, false, "other")),
            (scene(0, false, "field"), scene(1, true, "field")),
        ] {
            assert_eq!(plan(&next, &old), plan_general(&next, &old));
        }
    }

    #[cfg(feature = "gtk4")]
    #[test]
    fn passive_moves_keep_the_parent_and_reserve_exact_matches_first() {
        fn page(key: &str, rows: &[(i32, &str)]) -> Ui {
            let mut ui = Ui::default();
            ui.scroll_area(
                [0, 0, 200, 100],
                key,
                ScrollAxes::Vertical,
                [200, 400],
                |ui, _| {
                    for &(y, title) in rows {
                        ui.text([0, y, 200, 24], title, Style::Body);
                    }
                },
            );
            ui
        }
        let old = page("left", &[(0, "one"), (24, "two")]);
        let moved = [(12, "other"), (36, "next")];
        assert_eq!(plan(&page("left", &moved), &old), [Some(0), Some(1)]);
        assert_eq!(plan(&page("right", &moved), &old), [None, None]);
        let inserted = page("left", &[(12, "other"), (0, "one"), (24, "two")]);
        assert_eq!(plan(&inserted, &old), [None, Some(0), Some(1)]);
    }

    #[test]
    fn paging_ten_thousand_rows_reuses_the_viewport_only_in_its_own_scroll_area() {
        fn page(key: &str, first: usize) -> Ui {
            let mut ui = Ui::default();
            ui.scroll_area(
                [0, 0, 800, 600],
                key,
                ScrollAxes::Vertical,
                [800, 240000],
                |ui, _| {
                    for i in 0..25 {
                        ui.text(
                            [0, i * 24, 780, 24],
                            format!("Item {:05}", first + i as usize),
                            Style::Body,
                        );
                    }
                },
            );
            ui
        }
        let mut prev = page("list", 0);
        let expected = (0..25).map(Some).collect::<Vec<_>>();
        for first in (25..10_000).step_by(25) {
            let next = page("list", first);
            assert_eq!(plan(&next, &prev), expected);
            prev = next;
        }
        assert!(plan(&page("other", 0), &prev).iter().all(Option::is_none));
    }
}
