//! Menu model shared by popup menus and the application menu bar.

/// One entry of a popup menu or of a menu bar menu.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MenuItem {
    pub label: String,
    /// A disabled entry is shown but cannot be chosen.
    pub enabled: bool,
    pub kind: MenuItemKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MenuItemKind {
    Command {
        /// Returned by the popup menu, or passed to `Application::menu_command`.
        id: String,
        /// `Some` makes the command checkable and gives its current state.
        checked: Option<bool>,
        shortcut: Option<Shortcut>,
    },
    Submenu(Vec<MenuItem>),
    Separator,
    /// A command the system performs on the application or its window. Menu
    /// bars only: popup menus leave these out.
    Standard {
        item: StandardItem,
        shortcut: Option<Shortcut>,
    },
}

/// The standard entries of a desktop application. See `MenuItem::standard`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StandardItem {
    /// The system's About panel. macOS only. Use an ordinary command to show
    /// your own.
    About,
    /// The Services submenu. macOS only.
    Services,
    /// Close the window.
    Close,
    Minimize,
    /// Zoom on macOS, maximize or restore elsewhere.
    Zoom,
    /// macOS only.
    BringAllToFront,
    /// Enter or leave fullscreen.
    Fullscreen,
}

impl MenuItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::with(
            label.into(),
            MenuItemKind::Command {
                id: id.into(),
                checked: None,
                shortcut: None,
            },
        )
    }
    pub fn submenu(label: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self::with(label.into(), MenuItemKind::Submenu(items))
    }
    /// A standard entry under the application's own label. macOS gives Close,
    /// Minimize and Fullscreen their usual shortcuts unless `shortcut` names
    /// another. Windows and Linux bind only a named shortcut.
    pub fn standard(item: StandardItem, label: impl Into<String>) -> Self {
        Self::with(
            label.into(),
            MenuItemKind::Standard {
                item,
                shortcut: None,
            },
        )
    }
    pub fn separator() -> Self {
        Self::with(String::new(), MenuItemKind::Separator)
    }
    fn with(label: String, kind: MenuItemKind) -> Self {
        Self {
            label,
            enabled: true,
            kind,
        }
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    /// Ignored by submenus and separators.
    pub fn checked(mut self, on: bool) -> Self {
        if let MenuItemKind::Command { checked, .. } = &mut self.kind {
            *checked = Some(on);
        }
        self
    }
    /// Ignored by submenus and separators.
    pub fn shortcut(mut self, value: Shortcut) -> Self {
        if let MenuItemKind::Command { shortcut, .. } | MenuItemKind::Standard { shortcut, .. } =
            &mut self.kind
        {
            *shortcut = Some(value);
        }
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutKey {
    /// A printable ASCII key as it is typed without Shift: a letter, a digit
    /// or punctuation.
    Character(char),
    /// F1 to F24.
    Function(u8),
}

/// A key with its modifiers. `primary` is Command on macOS and Control on
/// Windows and Linux.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Shortcut {
    pub key: ShortcutKey,
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Shortcut {
    /// A key without modifiers.
    pub fn key(key: ShortcutKey) -> Self {
        let key = match key {
            ShortcutKey::Character(c) => ShortcutKey::Character(c.to_ascii_lowercase()),
            other => other,
        };
        Self {
            key,
            primary: false,
            shift: false,
            alt: false,
        }
    }
    /// Command or Control with a character.
    pub fn primary(character: char) -> Self {
        Self {
            primary: true,
            ..Self::key(ShortcutKey::Character(character))
        }
    }
    pub fn shift(mut self) -> Self {
        self.shift = true;
        self
    }
    pub fn alt(mut self) -> Self {
        self.alt = true;
        self
    }
    /// Whether the key is one a shortcut can name.
    pub fn valid(&self) -> bool {
        match self.key {
            ShortcutKey::Character(c) => c.is_ascii_graphic(),
            ShortcutKey::Function(n) => (1..=24).contains(&n),
        }
    }
    /// Whether a menu bar may take this key from the focused control. Keys
    /// that type text and the system's editing and application shortcuts
    /// are never taken.
    pub fn bindable(&self, mac: bool) -> bool {
        if !self.valid() {
            return false;
        }
        let ShortcutKey::Character(c) = self.key else {
            return true;
        };
        if !self.primary {
            return false;
        }
        let editing = match (self.shift, self.alt) {
            (false, false) => matches!(c, 'a' | 'c' | 'v' | 'x' | 'z') || (!mac && c == 'y'),
            (true, false) => c == 'z',
            _ => false,
        };
        let system = mac && !self.shift && (c == 'h' || (c == 'q' && !self.alt));
        !editing && !system
    }
}

/// The labels of the entries Onbit adds to a menu bar. The defaults are
/// Korean.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MenuLabels {
    pub hide: String,
    pub hide_others: String,
    pub show_all: String,
    pub quit: String,
    pub edit: String,
    pub undo: String,
    pub redo: String,
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
}

impl Default for MenuLabels {
    fn default() -> Self {
        Self {
            hide: "숨기기".into(),
            hide_others: "다른 앱 숨기기".into(),
            show_all: "모두 보기".into(),
            quit: "종료".into(),
            edit: "편집".into(),
            undo: "실행 취소".into(),
            redo: "다시 실행".into(),
            cut: "잘라내기".into(),
            copy: "복사".into(),
            paste: "붙여넣기".into(),
            select_all: "전체 선택".into(),
        }
    }
}

/// One titled menu of a menu bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Menu {
    pub title: String,
    pub items: Vec<MenuItem>,
    /// The Edit menu. Its title and standard commands come from `MenuLabels`,
    /// and `items` follow them.
    pub edit: bool,
}

impl Menu {
    pub fn new(title: impl Into<String>, items: Vec<MenuItem>) -> Self {
        Self {
            title: title.into(),
            items,
            edit: false,
        }
    }
    pub fn edit(items: Vec<MenuItem>) -> Self {
        Self {
            title: String::new(),
            items,
            edit: true,
        }
    }
}

/// The application's menu bar. See `Application::menu_bar`.
///
/// macOS always adds the application menu (`app_items`, then Hide, Hide
/// Others, Show All and Quit) and an Edit menu, which comes first unless
/// `menus` places one with `Menu::edit`. Windows and Linux show `menus` only.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MenuBar {
    pub menus: Vec<Menu>,
    /// Entries at the top of the macOS application menu.
    pub app_items: Vec<MenuItem>,
    pub labels: MenuLabels,
}

impl MenuBar {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn menu(mut self, menu: Menu) -> Self {
        self.menus.push(menu);
        self
    }
    pub fn app_items(mut self, items: Vec<MenuItem>) -> Self {
        self.app_items = items;
        self
    }
    pub fn labels(mut self, labels: MenuLabels) -> Self {
        self.labels = labels;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_and_system_shortcuts_are_not_bound() {
        for mac in [false, true] {
            for c in ['a', 'c', 'v', 'x', 'z'] {
                assert!(!Shortcut::primary(c).bindable(mac), "{c}");
            }
            assert!(!Shortcut::primary('Z').shift().bindable(mac));
            assert!(!Shortcut::key(ShortcutKey::Character('r')).bindable(mac));
            assert!(
                !Shortcut::key(ShortcutKey::Character('r'))
                    .alt()
                    .bindable(mac)
            );
            assert!(!Shortcut::primary(' ').bindable(mac));
            assert!(!Shortcut::key(ShortcutKey::Function(25)).bindable(mac));
            assert!(Shortcut::key(ShortcutKey::Function(5)).bindable(mac));
            assert!(Shortcut::primary(',').bindable(mac));
            assert!(Shortcut::primary('c').shift().bindable(mac));
        }
        assert!(Shortcut::primary('y').bindable(true));
        assert!(!Shortcut::primary('y').bindable(false));
        assert!(!Shortcut::primary('q').bindable(true));
        assert!(!Shortcut::primary('h').alt().bindable(true));
        assert!(Shortcut::primary('h').bindable(false));
    }

    #[test]
    fn modifiers_apply_to_commands_only() {
        let item = MenuItem::separator()
            .checked(true)
            .shortcut(Shortcut::primary('s'));
        assert_eq!(item, MenuItem::separator());
        assert_eq!(Shortcut::primary('S'), Shortcut::primary('s'));
    }
}
