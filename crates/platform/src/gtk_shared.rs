//! Shared GTK window activation, control identity and icon names.
use onbit_core::{Icon, Item, Kind, Ui};

/// Wayland cannot distinguish a minimized window from an inactive one.
/// Without a token, map it again so the compositor can give it focus.
pub(crate) fn remap_for_activation(
    wayland: bool,
    mapped: bool,
    active: bool,
    remap: impl FnOnce(),
) {
    if wayland && mapped && !active {
        crate::frame::FRAME.with(|frame| {
            if frame.popup.get().is_none() && !frame.remapping.replace(true) {
                remap();
                frame.remapping.set(false);
            }
        });
    }
}

pub(crate) fn remapping() -> bool {
    crate::frame::FRAME.with(|frame| frame.remapping.get())
}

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
        && !in_rows(ui, i)
}

pub(crate) fn in_rows(ui: &Ui, i: usize) -> bool {
    ui.scroll_of(i).is_some_and(|area| {
        ui.gestures[ui.scrolls[area].gestures.clone()]
            .iter()
            .any(|g| matches!(g, onbit_core::Gesture::Rows { .. }))
    })
}

// An insertion can shift both the index and position of a control while
// updating its label. Reserve exact and same-slot matches before trying
// the unused widgets, in document order, within the same native parent.
#[cfg(feature = "gtk4")]
fn fill_shifted(next: &Ui, old: &Ui, mapping: &mut [Option<usize>], used: &[bool]) {
    use std::collections::HashMap;
    #[derive(Hash, PartialEq, Eq)]
    enum Control<'a> {
        Label,
        Icon,
        Panel,
        Button,
        Check,
        Radio(&'a str),
        Switch,
        Range(i32, i32),
    }
    #[derive(Hash, PartialEq, Eq)]
    struct Key<'a> {
        parent: Option<&'a str>,
        control: Control<'a>,
        action: &'a str,
        has_look: bool,
        segment: bool,
        placeholder: bool,
    }
    fn key(ui: &Ui, i: usize) -> Option<Key<'_>> {
        let item = &ui.items[i];
        let control = match &item.kind {
            Kind::Text(_) if item.action.is_empty() => Control::Label,
            Kind::Icon(..) if item.action.is_empty() => Control::Icon,
            Kind::Box(..) if item.action.is_empty() => Control::Panel,
            _ if item.action.is_empty() => return None,
            Kind::Btn(_) => Control::Button,
            Kind::Check(_) => Control::Check,
            Kind::Radio { group, .. } => Control::Radio(group),
            Kind::Switch(_) => Control::Switch,
            Kind::Range(range) => Control::Range(range.min(), range.max()),
            _ => return None,
        };
        if in_rows(ui, i) {
            return None;
        }
        Some(Key {
            parent: ui.place(i).0,
            control,
            action: &item.action,
            has_look: ui.looks.contains_key(&i),
            segment: ui.is_segment(i),
            placeholder: ui.placeholders.contains_key(&i),
        })
    }
    let mut available = HashMap::<_, Vec<usize>>::new();
    for (j, &taken) in used.iter().enumerate().rev() {
        if !taken && let Some(k) = key(old, j) {
            available.entry(k).or_default().push(j);
        }
    }
    if available.is_empty() {
        return;
    }
    for (i, slot) in mapping.iter_mut().enumerate() {
        if slot.is_none()
            && let Some(k) = key(next, i)
            && let Some(j) = available.get_mut(&k).and_then(Vec::pop)
        {
            debug_assert!(compatible(
                &next.items[i],
                &old.items[j],
                !next.items[i].action.is_empty()
            ));
            *slot = Some(j);
        }
    }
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
            used[i] = true;
        }
    }
    #[cfg(feature = "gtk4")]
    if mapping.iter().any(Option::is_none) && used.contains(&false) {
        fill_shifted(next, old, &mut mapping, &used);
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
    fn only_inactive_mapped_wayland_toplevels_are_remapped() {
        crate::backend::WINDOWS.with(|windows| {
            let id = windows.insert();
            windows.scope(id, || {
                let unexpected = || panic!("unexpected remap");
                remap_for_activation(false, true, false, unexpected); // X11
                remap_for_activation(true, false, false, unexpected); // hidden
                remap_for_activation(true, true, true, unexpected); // active
                let mut called = false;
                remap_for_activation(true, true, false, || {
                    called = true;
                    assert!(remapping());
                    remap_for_activation(true, true, false, unexpected);
                });
                assert!(called && !remapping());
                crate::frame::FRAME.with(|f| f.popup.set(Some(onbit_core::Popup::new())));
                remap_for_activation(true, true, false, unexpected);
            });
            windows.remove(id);
        });
    }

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

    #[cfg(feature = "gtk4")]
    #[test]
    fn shifted_controls_stay_in_their_area_and_use_each_widget_once() {
        fn scene(key: &str, banner: bool, button: &str) -> Ui {
            let mut ui = Ui::default();
            ui.scroll_area(
                [0, 0, 200, 100],
                key,
                ScrollAxes::Vertical,
                [200, 400],
                |ui, _| {
                    let offset = if banner { 30 } else { 0 };
                    if banner {
                        ui.panel([0, 0, 200, 24], Fill::Card, 0);
                    }
                    ui.text([0, offset, 200, 24], "First", Style::Body);
                    ui.check(
                        [0, offset + 24, 200, 24],
                        "Check",
                        Action::none().id("check"),
                        banner,
                    );
                    ui.text([0, offset + 48, 200, 24], "Last", Style::Body);
                    ui.button(
                        [0, offset + 72, 200, 24],
                        "Open",
                        Action::none().id(button),
                        Button::Normal,
                    );
                    if banner {
                        ui.text([0, offset + 96, 200, 24], "Extra", Style::Body);
                    }
                },
            );
            ui
        }
        let old = scene("left", false, "open");
        let next = scene("left", true, "open");
        assert_eq!(
            plan(&next, &old),
            [None, Some(0), Some(1), Some(2), Some(3), None]
        );
        assert_eq!(plan(&old, &next), [Some(1), Some(2), Some(3), Some(4)]);
        assert_eq!(plan(&scene("left", true, "edit"), &old)[4], None);
        assert!(
            plan(&scene("right", true, "open"), &old)
                .iter()
                .all(Option::is_none)
        );
    }

    #[cfg(feature = "gtk4")]
    #[test]
    fn shifted_sliders_keep_their_native_limits() {
        fn page(y: i32, max: i32) -> Ui {
            let mut ui = Ui::default();
            if y != 0 {
                ui.text([0, 0, 120, 24], "Volume", Style::Body);
            }
            ui.range_slider(
                [0, y, 120, 24],
                "Level",
                "level",
                onbit_core::forms::SliderRange::new(0, max, 5).unwrap(),
            );
            ui
        }
        let old = page(0, 10);
        assert_eq!(plan(&page(24, 10), &old), [None, Some(0)]);
        assert_eq!(plan(&page(24, 100), &old), [None, None]);
    }
}
