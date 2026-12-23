//! The menu tree each backend builds natively, from the application's model.
// Each backend reads only the parts its menus use.
#![allow(dead_code)]
use onbit_core::{MenuBar, MenuItem, MenuItemKind, Shortcut, ShortcutKey};

/// A command the system or the focused editor performs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    App(String),
    System(Role),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Node {
    Item {
        label: String,
        enabled: bool,
        checked: Option<bool>,
        shortcut: Option<Shortcut>,
        command: Command,
    },
    Submenu {
        label: String,
        enabled: bool,
        children: Vec<Node>,
    },
    Separator,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Titled {
    pub title: String,
    pub children: Vec<Node>,
    /// The menu whose entries the system enables from the focused view.
    pub edit: bool,
}

/// The platform whose conventions the menu bar follows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Desktop {
    Mac,
    Windows,
    Linux,
}

fn text(label: &str) -> String {
    label.replace('\0', "")
}

/// `bound` keeps only the shortcuts a menu bar can deliver. A popup menu
/// shows every valid one, since it delivers none itself.
fn nodes(items: &[MenuItem], bound: Option<bool>) -> Vec<Node> {
    items
        .iter()
        .map(|item| match &item.kind {
            MenuItemKind::Separator => Node::Separator,
            MenuItemKind::Submenu(children) => Node::Submenu {
                label: text(&item.label),
                enabled: item.enabled,
                children: nodes(children, bound),
            },
            MenuItemKind::Command {
                id,
                checked,
                shortcut,
            } => Node::Item {
                label: text(&item.label),
                enabled: item.enabled,
                checked: *checked,
                shortcut: shortcut.filter(|s| bound.map_or(s.valid(), |mac| s.bindable(mac))),
                command: Command::App(id.clone()),
            },
        })
        .collect()
}

pub fn popup(items: &[MenuItem]) -> Vec<Node> {
    nodes(items, None)
}

fn system(label: &str, role: Role, shortcut: Option<Shortcut>) -> Node {
    Node::Item {
        label: text(label),
        enabled: true,
        checked: None,
        shortcut,
        command: Command::System(role),
    }
}

pub fn bar(bar: &MenuBar, desktop: Desktop) -> Vec<Titled> {
    let labels = &bar.labels;
    let mac = desktop == Desktop::Mac;
    let key = |c| Some(Shortcut::primary(c));
    let edit = |extra: &[MenuItem]| {
        let redo = if desktop == Desktop::Windows {
            key('y')
        } else {
            Some(Shortcut::primary('z').shift())
        };
        let mut children = vec![
            system(&labels.undo, Role::Undo, key('z')),
            system(&labels.redo, Role::Redo, redo),
            Node::Separator,
            system(&labels.cut, Role::Cut, key('x')),
            system(&labels.copy, Role::Copy, key('c')),
            system(&labels.paste, Role::Paste, key('v')),
            system(&labels.select_all, Role::SelectAll, key('a')),
        ];
        if !extra.is_empty() {
            children.push(Node::Separator);
            children.extend(nodes(extra, Some(mac)));
        }
        Titled {
            title: text(&labels.edit),
            children,
            edit: true,
        }
    };
    let mut menus: Vec<_> = bar
        .menus
        .iter()
        .map(|menu| {
            if menu.edit {
                edit(&menu.items)
            } else {
                Titled {
                    title: text(&menu.title),
                    children: nodes(&menu.items, Some(mac)),
                    edit: false,
                }
            }
        })
        .collect();
    if mac {
        if !menus.iter().any(|menu| menu.edit) {
            menus.insert(0, edit(&[]));
        }
        let mut children = nodes(&bar.app_items, Some(true));
        if !children.is_empty() {
            children.push(Node::Separator);
        }
        children.extend([
            system(&labels.hide, Role::Hide, key('h')),
            system(
                &labels.hide_others,
                Role::HideOthers,
                Some(Shortcut::primary('h').alt()),
            ),
            system(&labels.show_all, Role::ShowAll, None),
            Node::Separator,
            system(&labels.quit, Role::Quit, key('q')),
        ]);
        menus.insert(
            0,
            Titled {
                title: String::new(),
                children,
                edit: false,
            },
        );
    }
    menus
}

/// The application command bound to a pressed key. Standard commands stay
/// with the focused control.
pub fn accelerator(menus: &[Titled], pressed: Shortcut) -> Option<&str> {
    fn find(nodes: &[Node], pressed: Shortcut) -> Option<&str> {
        nodes.iter().find_map(|node| match node {
            Node::Item {
                enabled: true,
                shortcut: Some(shortcut),
                command: Command::App(id),
                ..
            } if *shortcut == pressed => Some(id.as_str()),
            Node::Submenu {
                enabled: true,
                children,
                ..
            } => find(children, pressed),
            _ => None,
        })
    }
    menus.iter().find_map(|menu| find(&menu.children, pressed))
}

/// The text a Windows menu shows after the label.
pub fn accelerator_text(shortcut: Shortcut) -> String {
    let mut text = String::new();
    for (on, name) in [
        (shortcut.primary, "Ctrl+"),
        (shortcut.alt, "Alt+"),
        (shortcut.shift, "Shift+"),
    ] {
        if on {
            text.push_str(name);
        }
    }
    match shortcut.key {
        ShortcutKey::Character(c) => text.push(c.to_ascii_uppercase()),
        ShortcutKey::Function(n) => text.push_str(&format!("F{n}")),
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::Menu;

    fn sample() -> MenuBar {
        MenuBar::new()
            .app_items(vec![
                MenuItem::new("settings", "설정").shortcut(Shortcut::primary(',')),
            ])
            .menu(Menu::new(
                "파일",
                vec![
                    MenuItem::new("save", "저장").shortcut(Shortcut::primary('s')),
                    MenuItem::new("copy", "경로 복사").shortcut(Shortcut::primary('c')),
                    MenuItem::new("off", "사용 안 함")
                        .enabled(false)
                        .shortcut(Shortcut::primary('o')),
                    MenuItem::submenu(
                        "내보내기",
                        vec![MenuItem::new("pdf", "PDF").shortcut(Shortcut::primary('p'))],
                    ),
                    MenuItem::submenu(
                        "잠김",
                        vec![MenuItem::new("locked", "PDF").shortcut(Shortcut::primary('l'))],
                    )
                    .enabled(false),
                ],
            ))
    }

    fn titles(menus: &[Titled]) -> Vec<&str> {
        menus.iter().map(|m| m.title.as_str()).collect()
    }

    fn roles(menu: &Titled) -> Vec<Role> {
        menu.children
            .iter()
            .filter_map(|node| match node {
                Node::Item {
                    command: Command::System(role),
                    ..
                } => Some(*role),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn macos_keeps_the_application_and_edit_commands() {
        let menus = bar(&sample(), Desktop::Mac);
        assert_eq!(titles(&menus), ["", "편집", "파일"]);
        assert_eq!(
            roles(&menus[0]),
            [Role::Hide, Role::HideOthers, Role::ShowAll, Role::Quit]
        );
        assert_eq!(
            roles(&menus[1]),
            [
                Role::Undo,
                Role::Redo,
                Role::Cut,
                Role::Copy,
                Role::Paste,
                Role::SelectAll
            ]
        );
        let empty = bar(&MenuBar::new(), Desktop::Mac);
        assert_eq!(titles(&empty), ["", "편집"]);
    }

    #[test]
    fn an_explicit_edit_menu_keeps_its_place_and_extra_entries() {
        let model = sample().menu(Menu::edit(vec![MenuItem::new("find", "찾기")]));
        let menus = bar(&model, Desktop::Mac);
        assert_eq!(titles(&menus), ["", "파일", "편집"]);
        assert_eq!(menus[2].children.len(), 9);
        let other = bar(&model, Desktop::Linux);
        assert_eq!(titles(&other), ["파일", "편집"]);
        assert_eq!(titles(&bar(&sample(), Desktop::Windows)), ["파일"]);
    }

    #[test]
    fn only_enabled_and_bindable_application_shortcuts_fire() {
        let menus = bar(&sample(), Desktop::Windows);
        let press = |c| accelerator(&menus, Shortcut::primary(c));
        assert_eq!(press('s'), Some("save"));
        assert_eq!(press('p'), Some("pdf"));
        for c in ['c', 'o', 'l', ',', 'q'] {
            assert_eq!(press(c), None, "{c}");
        }
        let mac = bar(&sample(), Desktop::Mac);
        assert_eq!(accelerator(&mac, Shortcut::primary(',')), Some("settings"));
        assert_eq!(accelerator(&mac, Shortcut::primary('c')), None);
    }

    #[test]
    fn a_popup_shows_shortcuts_it_does_not_bind() {
        let items = [MenuItem::new("copy", "복\0사").shortcut(Shortcut::primary('c'))];
        let Node::Item {
            label, shortcut, ..
        } = &popup(&items)[0]
        else {
            panic!("item");
        };
        assert_eq!(label, "복사");
        assert_eq!(*shortcut, Some(Shortcut::primary('c')));
        assert_eq!(
            accelerator_text(Shortcut::primary('z').shift()),
            "Ctrl+Shift+Z"
        );
    }
}
