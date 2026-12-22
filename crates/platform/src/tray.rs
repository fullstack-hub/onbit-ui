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
    entries(config, model.tray_menu())
}

fn entries(config: &TrayConfig, custom: Vec<TrayMenuItem>) -> Vec<Entry> {
    let mut entries = vec![Entry::Item {
        label: config.open_label.clone(),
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
        label: config.quit_label.clone(),
        command: Some(Command::Quit),
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_system_commands_and_only_enables_interactive_entries() {
        let config = TrayConfig::new("창 열기", "종료");
        assert!(!config.start_hidden);
        let menu = entries(
            &config,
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
