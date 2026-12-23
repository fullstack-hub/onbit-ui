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
    pub fn open_files() -> Self {
        Self::new(FileDialogKind::OpenFiles)
    }
    pub fn folder() -> Self {
        Self::new(FileDialogKind::Folder)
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
