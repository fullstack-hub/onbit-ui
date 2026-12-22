use std::sync::Arc;

/// A thread-safe handle. Multiple wakeups can be combined into one redraw.
#[derive(Clone)]
pub struct RedrawHandle(Arc<dyn Fn() + Send + Sync>);

impl RedrawHandle {
    #[doc(hidden)]
    pub fn from_scheduler(schedule: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(schedule))
    }

    /// Request a redraw on the window thread. After close this does nothing.
    pub fn request(&self) {
        (self.0)();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerKind {
    Move,
    Leave,
    /// Button indices follow the browser MouseEvent.button convention.
    Down(u8),
    Up(u8),
    /// Scroll deltas are positive going right or down. Pixel values are logical points.
    Scroll {
        dx: f64,
        dy: f64,
        lines: bool,
    },
}

/// Native monitor identity and top-left screen coordinates [x, y, w, h].
/// AppKit uses points, Windows and X11 use pixels. Wayland reports logical
/// monitor geometry without a guarantee of global placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub id: i64,
    pub bounds: [i32; 4],
    pub work_area: [i32; 4],
    pub scale: f32,
    pub primary: bool,
}

/// Presentation of the native window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowMode {
    #[default]
    Windowed,
    /// Fill the display with the window's content.
    Fullscreen,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WindowEvent {
    /// Bounds of the drawable client area in logical points.
    Resized {
        width: i32,
        height: i32,
        scale: f64,
    },
    /// The native window entered or left fullscreen.
    ModeChanged(WindowMode),
    Focused(bool),
    Pointer {
        x: f64,
        y: f64,
        kind: PointerKind,
        modifiers: Modifiers,
    },
    /// The physical key uses the UI Events KeyboardEvent.code naming convention.
    Key {
        code: &'static str,
        pressed: bool,
        repeat: bool,
        modifiers: Modifiers,
    },
    ImePreedit(String),
    ImeCommit(String),
    /// Native capture was lost. Release any held remote input.
    CancelInput,
    Redraw,
    Closed,
}
