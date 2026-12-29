//! Files dragged from other applications and system file dialogs.
use std::{path::PathBuf, sync::Arc};

/// A file drag over the window, in delivery order: `Enter`, any number of
/// `Move`, then `Leave` or `Drop`. Positions are logical UI coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum FileDragEvent {
    Enter {
        x: f64,
        y: f64,
        paths: Arc<[PathBuf]>,
    },
    Move {
        x: f64,
        y: f64,
        paths: Arc<[PathBuf]>,
    },
    /// The drag left the window, was cancelled or was released while refused.
    Leave,
    /// Delivered only when the last `Enter` or `Move` was accepted.
    Drop {
        x: f64,
        y: f64,
        paths: Arc<[PathBuf]>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileDialogKind {
    #[default]
    OpenFile,
    OpenFiles,
    Folder,
    Save,
    /// Several folders at once.
    Folders,
    /// Files and folders in one dialog. Only macOS has such a dialog; Windows
    /// and Linux open the [`FileDialogKind::OpenFiles`] dialog instead.
    FilesAndFolders,
}

impl FileDialogKind {
    /// Whether an open dialog takes files, folders and more than one of them.
    #[doc(hidden)]
    pub fn selects(self) -> (bool, bool, bool) {
        match self {
            Self::OpenFile | Self::Save => (true, false, false),
            Self::OpenFiles => (true, false, true),
            Self::Folder => (false, true, false),
            Self::Folders => (false, true, true),
            Self::FilesAndFolders => (true, true, true),
        }
    }
}

/// A request for a system file dialog. See
/// `Application::take_file_dialog_request`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDialog {
    pub kind: FileDialogKind,
    /// Empty keeps the system title.
    pub title: String,
    /// Folder shown first. The system may choose another one.
    pub directory: Option<PathBuf>,
    /// Allowed file extensions, without dots. Empty allows all files.
    pub extensions: Vec<String>,
    /// Suggested name in a save dialog.
    pub file_name: String,
}

impl FileDialog {
    pub fn new(kind: FileDialogKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
    pub fn open_file() -> Self {
        Self::new(FileDialogKind::OpenFile)
    }
    /// Restrict the system chooser to these extensions. Folder pickers ignore this.
    pub fn extensions(mut self, extensions: &[&str]) -> Self {
        self.extensions = extensions
            .iter()
            .map(|extension| {
                let extension = extension.trim();
                extension
                    .strip_prefix('.')
                    .unwrap_or(extension)
                    .to_ascii_lowercase()
            })
            .collect();
        self
    }

    /// Choose a local application bundle, executable, shortcut or desktop entry.
    pub fn application() -> Self {
        #[cfg(target_os = "macos")]
        let dialog = Self::open_file()
            .extensions(&["app"])
            .directory("/Applications");
        #[cfg(windows)]
        let dialog = {
            let mut dialog = Self::open_file().extensions(&["exe", "lnk"]);
            if let Some(root) = std::env::var_os("ProgramData") {
                dialog.directory =
                    Some(PathBuf::from(root).join("Microsoft/Windows/Start Menu/Programs"));
            }
            dialog
        };
        #[cfg(not(any(windows, target_os = "macos")))]
        let dialog = Self::open_file()
            .extensions(&["desktop"])
            .directory("/usr/share/applications");
        dialog
    }

    /// Extensions safe to use as literal suffixes in native filter patterns.
    #[doc(hidden)]
    pub fn file_types(&self) -> &[String] {
        if self.kind.selects().0 {
            &self.extensions
        } else {
            &[]
        }
    }

    pub fn open_files() -> Self {
        Self::new(FileDialogKind::OpenFiles)
    }
    pub fn folder() -> Self {
        Self::new(FileDialogKind::Folder)
    }
    /// See [`FileDialogKind::Folders`].
    pub fn folders() -> Self {
        Self::new(FileDialogKind::Folders)
    }
    /// See [`FileDialogKind::FilesAndFolders`].
    pub fn files_and_folders() -> Self {
        Self::new(FileDialogKind::FilesAndFolders)
    }
    pub fn save() -> Self {
        Self::new(FileDialogKind::Save)
    }
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }
    pub fn directory(mut self, directory: impl Into<PathBuf>) -> Self {
        self.directory = Some(directory.into());
        self
    }
    pub fn file_name(mut self, file_name: impl Into<String>) -> Self {
        self.file_name = file_name.into();
        self
    }
}

#[test]
fn folder_kinds_choose_what_they_name() {
    assert_eq!(FileDialog::folders().kind.selects(), (false, true, true));
    let both = FileDialog::files_and_folders().kind.selects();
    assert_eq!(both, (true, true, true));
    assert_eq!(FileDialog::folder().kind.selects(), (false, true, false));
}

#[test]
fn file_extensions_and_platform_applications() {
    let files = FileDialog::open_files().extensions(&[".PNG", "jpg"]);
    assert_eq!(files.file_types(), ["png", "jpg"]);
    assert!(
        FileDialog::folder()
            .extensions(&["png"])
            .file_types()
            .is_empty()
    );
    let app = FileDialog::application();
    assert_eq!(app.kind, FileDialogKind::OpenFile);
    #[cfg(target_os = "macos")]
    assert_eq!(app.file_types(), ["app"]);
    #[cfg(windows)]
    assert_eq!(app.file_types(), ["exe", "lnk"]);
    #[cfg(target_os = "linux")]
    assert_eq!(app.file_types(), ["desktop"]);
}
