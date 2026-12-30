//! Application-provided system tray configuration and menu entries.

/// The two system commands and the initial visibility of the main window.
///
/// A tray is available after macOS or Windows installs the icon, or after a
/// Linux StatusNotifierHost accepts it. Other desktop environments retain normal
/// window behavior. To hide on close there too, return true from
/// `Application::hide_on_close` or `Application::defer_window_close`, which take
/// precedence over the tray, and give the user another way back to the window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrayConfig {
    pub open_label: String,
    pub quit_label: String,
    /// Hide the initial window only while the system tray can reopen it.
    pub start_hidden: bool,
}

impl TrayConfig {
    pub fn new(open_label: impl Into<String>, quit_label: impl Into<String>) -> Self {
        Self {
            open_label: open_label.into(),
            quit_label: quit_label.into(),
            start_hidden: false,
        }
    }
}

/// An application entry displayed between the Open and Quit commands.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TrayMenuItem {
    Command {
        id: String,
        label: String,
        enabled: bool,
    },
    Label(String),
    Separator,
}
