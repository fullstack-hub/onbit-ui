//! Semantic icon identifiers shared by the platform backends.

macro_rules! icons {
    ($( $variant:ident => $name:literal, )+) => {
        /// An icon with a native equivalent on the supported desktop platforms.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Icon { $( $variant, )+ }

        /// All icon names supported by the common icon set.
        pub const ICON_NAMES: &[&str] = &[$( $name, )+];

        impl Icon {
            pub const ALL: &[Self] = &[$( Self::$variant, )+];

            pub const fn as_str(self) -> &'static str {
                match self { $( Self::$variant => $name, )+ }
            }

            /// Resolves the stable icon name previously passed to `Ui::icon`.
            pub fn from_name(name: &str) -> Option<Self> {
                match name { $( $name => Some(Self::$variant), )+ _ => None }
            }
        }
    };
}

icons! {
    Download => "arrow.down.circle",
    Swap => "arrow.left.arrow.right",
    Refresh => "arrow.trianglehead.clockwise",
    Up => "arrow.up",
    Sort => "arrow.up.arrow.down",
    OpenExternal => "arrow.up.right.square",
    Bolt => "bolt.horizontal.fill",
    Calculator => "calculator",
    PieChart => "chart.pie",
    CheckCircle => "checkmark.circle",
    CheckCircleFilled => "checkmark.circle.fill",
    ChevronLeft => "chevron.left",
    ChevronRight => "chevron.right",
ChevronDown => "chevron.down",
ChevronUp => "chevron.up",
Checkmark => "checkmark",
    CircleFilled => "circle.fill",
    Clock => "clock",
    History => "clock.arrow.circlepath",
    Cloud => "cloud",
    CreditCard => "creditcard",
    Cursor => "cursorarrow",
    DesktopComputer => "desktopcomputer",
    Display => "display",
    Document => "doc",
    Copy => "doc.on.doc",
    RichDocument => "doc.richtext",
    TextDocument => "doc.text",
    Archive => "doc.zipper",
    More => "ellipsis.circle",
    ExternalDrive => "externaldrive.connected.to.line.below",
    Eye => "eye",
    Film => "film",
    Folder => "folder",
    FolderRemove => "folder.badge.minus",
    FolderFilled => "folder.fill",
    GameController => "gamecontroller",
    Settings => "gearshape",
    Globe => "globe",
    Home => "house",
    RemoteFolder => "icloud",
    CloudDownload => "icloud.and.arrow.down",
    Info => "info.circle",
    InternalDrive => "internaldrive",
    Key => "key",
    Keyboard => "keyboard",
    Laptop => "laptopcomputer",
    Link => "link",
    LockShield => "lock.shield",
    MiniComputer => "macmini",
    Search => "magnifyingglass",
    Network => "network",
    Edit => "pencil.tip",
    People => "person.2",
    VerifiedPerson => "person.badge.shield.checkmark",
    Person => "person.crop.circle",
    PersonFilled => "person.crop.circle.fill",
    Photo => "photo",
    PhotoCollection => "photo.on.rectangle",
    Play => "play.circle",
    Plus => "plus",
    SplitView => "rectangle.split.2x1",
    Server => "server.rack",
    Sidebar => "sidebar.left",
    Sparkles => "sparkles",
    Grid => "square.grid.2x2",
    Stack => "square.stack.3d.up.fill",
    Star => "star",
    StarFilled => "star.fill",
    Table => "tablecells",
    Terminal => "terminal",
    TerminalFilled => "terminal.fill",
    FindInDocument => "text.magnifyingglass",
    Trash => "trash",
    Tray => "tray",
    Waveform => "waveform",
    Activity => "waveform.path",
    Close => "xmark",
}

impl AsRef<str> for Icon {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_icon_names_are_unique_and_round_trip() {
        let mut unique = std::collections::BTreeSet::new();
        assert_eq!(Icon::ALL.len(), ICON_NAMES.len());
        for (&icon, &name) in Icon::ALL.iter().zip(ICON_NAMES) {
            assert!(unique.insert(name));
            assert_eq!(Icon::from_name(name), Some(icon));
            assert_eq!(icon.as_ref(), name);
        }
    }

    #[test]
    fn typed_and_legacy_names_have_identical_render_description() {
        let mut ui = crate::Ui::default();
        ui.icon([0, 0, 24, 24], Icon::Folder, crate::Style::Body);
        ui.icon([0, 0, 24, 24], "folder", crate::Style::Body);
        assert_eq!(ui.items[0], ui.items[1]);
    }
}
