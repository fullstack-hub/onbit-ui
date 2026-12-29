use onbit_core::{Application, TrayConfig, TrayMenuItem};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    Open,
    App(String),
    Quit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Entry {
    Item {
        label: String,
        command: Option<Command>,
    },
    Separator,
}

pub fn menu(config: &TrayConfig, model: &dyn Application) -> Vec<Entry> {
    let (open, quit) = model
        .tray_menu_labels()
        .unwrap_or((&config.open_label, &config.quit_label));
    entries(open, quit, model.tray_menu())
}

fn entries(open: &str, quit: &str, custom: Vec<TrayMenuItem>) -> Vec<Entry> {
    let mut entries = vec![Entry::Item {
        label: open.to_owned(),
        command: Some(Command::Open),
    }];
    let mut separate = true;
    for item in custom {
        let item = match item {
            TrayMenuItem::Command { id, label, enabled } => Entry::Item {
                label,
                command: enabled.then_some(Command::App(id)),
            },
            TrayMenuItem::Label(label) => Entry::Item {
                label,
                command: None,
            },
            TrayMenuItem::Separator => {
                separate = true;
                continue;
            }
        };
        if separate {
            entries.push(Entry::Separator);
        }
        entries.push(item);
        separate = false;
    }
    entries.push(Entry::Separator);
    entries.push(Entry::Item {
        label: quit.to_owned(),
        command: Some(Command::Quit),
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    struct LocalizedApp(Option<(&'static str, &'static str)>);

    impl Application for LocalizedApp {
        fn tray_icon(&self) -> Option<onbit_core::media::Raster> {
            self.0
                .map(|_| onbit_core::media::Raster::from_rgb(1, 1, vec![0xff0000]).unwrap())
        }
        fn tray_icon_for_bar(&self, dark: Option<bool>) -> Option<onbit_core::media::Raster> {
            let color = if dark? { 0xffffff } else { 0 };
            Some(onbit_core::media::Raster::from_rgb(1, 1, vec![color]).unwrap())
        }
        fn tray_menu_labels(&self) -> Option<(&str, &str)> {
            self.0
        }
        fn title(&self) -> &str {
            "Tray"
        }
        fn size(&self) -> (i32, i32) {
            (320, 240)
        }
        fn render(&self) -> onbit_core::Ui {
            onbit_core::Ui::default()
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &onbit_core::Action) {}
    }

    #[test]
    fn tray_icon_changes_with_state_and_panel() {
        let config = TrayConfig::new("Open", "Quit");
        let mut app = LocalizedApp(None);
        let read = |app, color| panel::Snapshot::read(&config, app, color);
        let light = read(&app, Some(false));
        assert_eq!(light.icon.unwrap().pixel(0, 0), Some(0));
        assert_eq!(
            read(&app, Some(true)).icon.unwrap().pixel(0, 0),
            Some(0xffffff)
        );
        assert!(read(&app, None).icon.is_none());
        app.0 = Some(("Show", "Exit"));
        let active = panel::Snapshot::read(&config, &app, Some(true));
        assert_eq!(active.icon.unwrap().pixel(0, 0), Some(0xff0000));
        assert_ne!(light.entries, active.entries);
    }

    #[test]
    fn system_labels_follow_the_current_language_each_time_the_menu_opens() {
        let initial = TrayConfig::new("Open", "Quit");
        let mut app = LocalizedApp(None);
        let original = menu(&initial, &app);
        app.0 = Some(("열기", "종료"));
        assert_eq!(
            menu(&initial, &app),
            [
                Entry::Item {
                    label: "열기".into(),
                    command: Some(Command::Open)
                },
                Entry::Separator,
                Entry::Item {
                    label: "종료".into(),
                    command: Some(Command::Quit)
                },
            ]
        );
        app.0 = None;
        assert_eq!(menu(&initial, &app), original);
    }

    #[test]
    fn keeps_system_commands_and_only_enables_interactive_entries() {
        let config = TrayConfig::new("창 열기", "종료");
        assert!(!config.start_hidden);
        let menu = entries(
            &config.open_label,
            &config.quit_label,
            vec![
                TrayMenuItem::Separator,
                TrayMenuItem::Label("연결됨".into()),
                TrayMenuItem::Command {
                    id: "disconnect".into(),
                    label: "연결 끊기".into(),
                    enabled: true,
                },
                TrayMenuItem::Separator,
                TrayMenuItem::Command {
                    id: "other".into(),
                    label: "사용할 수 없는 명령".into(),
                    enabled: false,
                },
                TrayMenuItem::Separator,
            ],
        );
        assert_eq!(menu.len(), 8);
        let commands: Vec<_> = menu
            .iter()
            .filter_map(|entry| match entry {
                Entry::Item { command, .. } => command.as_ref(),
                Entry::Separator => None,
            })
            .collect();
        assert_eq!(
            commands,
            [
                &Command::Open,
                &Command::App("disconnect".into()),
                &Command::Quit,
            ]
        );
    }
}

#[cfg(any(target_os = "linux", test))]
pub(crate) mod panel {
    use super::*;
    use onbit_core::media::Raster;

    #[derive(Clone, PartialEq)]
    pub(crate) struct Snapshot {
        pub title: String,
        pub entries: Vec<Entry>,
        pub icon: Option<Raster>,
    }

    impl Snapshot {
        pub fn read(config: &TrayConfig, app: &dyn Application, dark: Option<bool>) -> Self {
            Self {
                title: app.title().to_owned(),
                entries: menu(config, app),
                icon: app.tray_icon().or_else(|| app.tray_icon_for_bar(dark)),
            }
        }
    }

    pub fn bar_dark(desktop: &str, theme_dark: bool) -> Option<bool> {
        let has = |name: &str| {
            desktop
                .split(':')
                .any(|part| part.trim().eq_ignore_ascii_case(name))
        };
        if has("gnome-classic") {
            return Some(false);
        }
        if has("gnome") && !has("gnome-flashback") && !has("budgie") {
            return Some(true);
        }
        if ["", "hyprland", "sway", "niri", "river", "wayfire", "labwc"]
            .iter()
            .any(|part| has(part))
        {
            return None;
        }
        Some(theme_dark)
    }

    pub fn argb(icon: &Raster) -> Vec<u8> {
        let mut bytes = icon.rgba().to_vec();
        for pixel in bytes.chunks_exact_mut(4) {
            pixel.rotate_right(1);
        }
        bytes
    }

    #[test]
    fn tray_panel_color_and_network_byte_order() {
        assert_eq!(bar_dark("ubuntu:GNOME", false), Some(true));
        assert_eq!(bar_dark("GNOME-Classic:GNOME", true), Some(false));
        assert_eq!(bar_dark("KDE", false), Some(false));
        assert_eq!(bar_dark("KDE", true), Some(true));
        assert_eq!(bar_dark("sway", true), None);
        let icon = Raster::from_rgba(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert_eq!(argb(&icon), [4, 1, 2, 3, 8, 5, 6, 7]);
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn copy_tooltip(dest: &mut [u16; 128], title: &str) {
    dest.fill(0);
    let mut offset = 0;
    for ch in title.chars() {
        let mut encoded = [0; 2];
        let units = ch.encode_utf16(&mut encoded);
        if offset + units.len() > 127 {
            break;
        }
        dest[offset..offset + units.len()].copy_from_slice(units);
        offset += units.len();
    }
}

#[cfg(test)]
mod tooltip_tests {
    use super::copy_tooltip;
    #[test]
    fn tooltip_preserves_unicode_and_termination() {
        let mut dest = [42; 128];
        copy_tooltip(&mut dest, "Any Display Dev 한글 😀");
        let expected: Vec<u16> = "Any Display Dev 한글 😀".encode_utf16().collect();
        assert_eq!(&dest[..expected.len()], expected);
        assert!(dest[expected.len()..].iter().all(|&x| x == 0));
    }
    #[test]
    fn tooltip_does_not_split_surrogates_at_limit() {
        let mut dest = [42; 128];
        copy_tooltip(&mut dest, &format!("{}😀", "가".repeat(126)));
        assert!(dest[..126].iter().all(|&x| x == '가' as u16));
        assert_eq!(&dest[126..], &[0, 0]);
        copy_tooltip(&mut dest, &format!("{}😀", "가".repeat(125)));
        assert_eq!(&dest[125..], &[0xd83d, 0xde00, 0]);
    }
}
