//! What the user can do to the size of a window.

/// See [`Application::window_limits`](crate::Application::window_limits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowLimits {
    /// Smallest size of the content, in logical units. The title bar is part
    /// of the content only when [`TitleBar`](crate::TitleBar) extends into it,
    /// and a menu bar inside the window is not. `None` keeps the system's.
    pub min_size: Option<(i32, i32)>,
    /// Whether the user can resize and maximize the window.
    pub resizable: bool,
}

impl Default for WindowLimits {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowLimits {
    /// A resizable window without a minimum of its own.
    pub fn new() -> Self {
        Self {
            min_size: None,
            resizable: true,
        }
    }

    pub fn min_size(mut self, width: i32, height: i32) -> Self {
        self.min_size = Some((width.clamp(1, 65535), height.clamp(1, 65535)));
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::WindowLimits;

    #[test]
    fn sizes_stay_usable() {
        let limits = WindowLimits::new().min_size(0, 100_000).resizable(false);
        assert_eq!(limits.min_size, Some((1, 65535)));
        assert!(!limits.resizable);
        assert!(WindowLimits::default().resizable);
    }
}
