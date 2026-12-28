use onbit_core::{Application, TrayConfig, TrayMenuItem};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    Open,
    App(String),
    Quit,
}

#[derive(Debug, Eq, PartialEq)]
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
