mod accessibility;
mod action;
mod animation;
mod drawn;
mod raise;
mod read_only;
mod select_keys;
#[doc(hidden)]
pub use select_keys::{SelectKey, SelectStep};
mod states;
pub use accessibility::{LiveRegion, Politeness, SurfaceAccessibility, SurfaceRole};
pub use action::{Action, Input};
pub use animation::AnimationFrame;
use std::collections::BTreeMap;

mod icons;
mod look;
mod picker_list;
#[doc(hidden)]
pub use look::{Held, Paint, Painted};
pub use look::{Look, SegmentLook, Shade, Shadow};
pub use picker_list::PickerLook;
#[doc(hidden)]
pub use picker_list::{PendingList, PlacedList};
mod menu;
pub use menu::{
    Menu, MenuBar, MenuItem, MenuItemKind, MenuLabels, Shortcut, ShortcutKey, StandardItem,
};
mod month;
mod opacity;
mod tray;
pub use tray::{TrayConfig, TrayMenuItem};
mod variant;
mod vector;
pub use icons::{ICON_NAMES, Icon};
pub use variant::Variant;
pub use vector::{IconSource, LineCap, LineJoin, VectorError, VectorIcon, VectorPaint, VectorPath};
mod cursor;
pub use cursor::{Cursor, CursorImage, CursorRegion};
mod files;
pub use files::{FileDialog, FileDialogKind, FileDragEvent};
mod surface;
pub use surface::{NativeHandle, SurfaceEvent};
mod font;
pub use font::{Family, Font, Weight, family_names};
mod gradient;
pub use gradient::{ColorStop, Gradient, MAX_STOPS};
mod row_list;
#[doc(hidden)]
pub use row_list::RowAction;
pub use row_list::{DropMode, DropTarget, Response, Row, RowEvent, RowList};
mod focus;
pub use focus::FocusRequest;
mod limits;
pub use limits::{WindowAspect, WindowLimits};
mod field_events;
mod scroll;
mod tooltip;
mod typing;
pub use field_events::{FieldKey, FieldKeyPress};
pub use scroll::{ScrollArea, ScrollAxes, ScrollPosition, ScrollRequest, ScrollTarget};
mod window;
pub use window::{Modifiers, Monitor, PointerKind, RedrawHandle, WindowEvent, WindowMode};
mod chrome;
pub use chrome::{BlendedTitleBar, DragRegion, Popup, TitleBar, TitleBarInsets};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    NightTitle,
    NightHeading,
    NightMuted,
    NightAccent,
    NightRed,
    NightGreen,
    Ink(u32),
    Color(u32),
    Tinted(u32, (i32, bool, bool)),
    Title,
    Heading,
    Body,
    Muted,
    Accent,
    Secondary,
    Green,
    Red,
    Mono,
    White,
    OnSecondary,
    Tertiary,
    OnTertiary,
    OnError,
    OnPrimaryContainer,
    OnSecondaryContainer,
    OnTertiaryContainer,
    OnPrimary,
    OnAvatar,
    OnSelected,
    Code,
    Small,
    /// Any size, weight and family.
    Custom(Font),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Rgb(u32),
    Tertiary,
    Error,
    PrimaryContainer,
    SecondaryContainer,
    TertiaryContainer,
    SurfaceContainer,
    Avatar,
    Canvas,
    Sidebar,
    Card,
    Selected,
    Line,
    Outline,
    Tint,
    Secondary,
    Dark,
    Black,
    Blue,
    Plot,
    Green,
    Amber,
    Red,
    /// Explicit colors, which themes do not change. [`Fill::rgb`] and
    /// [`Theme::fill`] report its first color.
    Gradient(Gradient),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Normal,
    Primary,
    Plain,
    Selected,
    Danger,
    Row,
    ActiveRow,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Text(Style),
    Box(Fill, i32),
    Icon(String, Style),
    Btn(Button),
    Field(bool),
    TextArea,
    Range(forms::SliderRange),
    Calendar(forms::Date),
    Check(bool),
    Radio {
        group: String,
        on: bool,
    },
    Switch(bool),
    Progress(f64),
    /// Progress without a known fraction.
    IndeterminateProgress,
    Image(media::Raster),
    Tree(data::Tree),
    NativeSurface(String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Syntax colors indexed by UTF-8 byte range. The label remains one native element.
    #[doc(hidden)]
    pub syntax: Option<std::sync::Arc<[(std::ops::Range<usize>, Style)]>>,
    pub rect: [i32; 4],
    pub text: String,
    pub action: String,
    pub handler: Action,
    pub centered: bool,
    pub kind: Kind,
}
/// Pointer bindings live with the rendered UI, so switching scenes discards them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gesture {
    /// Extend an existing accessible action over a preview without obscuring child windows.
    ClickRegion {
        rect: [i32; 4],
        action: Action,
    },
    Reorder {
        targets: Vec<String>,
        drop: Action,
    },
    Resize {
        handle: String,
        delta: Action,
    },
    Slider(Vec<String>),
    Hover {
        enter: String,
        leave: Action,
    },
    Wheel(Action),
    /// Wheel deltas over a specific rectangle, in logical UI coordinates.
    WheelIn {
        rect: [i32; 4],
        prefix: Action,
    },
    /// Vertical scrollbar. Sends an absolute row offset for clicks and drags.
    ScrollBar {
        track: [i32; 4],
        thumb: [i32; 2],
        max: i32,
        prefix: Action,
    },
    /// Presses and drags of a [`RowList`], declared by [`RowList::show`].
    Rows {
        key: String,
        label: String,
        rect: [i32; 4],
        /// The action keys of the rows that were created.
        rows: Vec<String>,
        draggable: bool,
    },
    Choice {
        trigger: String,
        open: bool,
        editor: Option<String>,
        options: Vec<String>,
    },
}
#[derive(Default, Clone, Debug)]
pub struct Ui {
    #[doc(hidden)]
    pub slides: Vec<carousel::Slide>,
    #[doc(hidden)]
    pub playback: Vec<Playback>,
    pub variant: Variant,
    pub viewport: Option<[i32; 4]>,
    pub dark: bool,
    pub theme: Theme,
    pub original_kinds: Vec<(usize, Kind)>,
    pub gestures: Vec<Gesture>,
    /// Optional names for icon-only actions, independent of display text.
    pub action_labels: Vec<(String, String)>,
    /// Pointer shapes declared with [`Ui::cursor`].
    pub cursors: Vec<CursorRegion>,
    /// Custom pointers, indexed by region. See [Ui::image_cursor].
    pub cursor_images: BTreeMap<usize, CursorImage>,
    /// Areas that move the window, declared with [`Ui::drag_region`].
    pub drag_regions: Vec<DragRegion>,
    /// Areas declared with [`Ui::scroll_area`].
    pub scrolls: Vec<ScrollArea>,
    /// Tooltips by item index, set with [`Ui::tooltip`].
    pub tooltips: BTreeMap<usize, String>,
    /// Item opacity below 1 by item index, set with [`Ui::opacity`].
    pub opacities: BTreeMap<usize, f64>,
    /// Disabled items by item index, set with [`Ui::enabled`].
    pub disabled: std::collections::BTreeSet<usize>,
    /// Set while the content of a disabled [`Ui::enabled`] is added.
    #[doc(hidden)]
    pub disabling: bool,
    /// Read-only fields and text areas by item index, set with
    /// [`Ui::read_only`].
    pub read_only: std::collections::BTreeSet<usize>,
    /// Descriptions by item index, set with [`Ui::description`].
    pub descriptions: BTreeMap<usize, String>,
    /// Colors and corners by item index, set with [`Ui::look`].
    pub looks: BTreeMap<usize, Look>,
    /// Shadows of boxes by item index, set with [`Ui::shadow`].
    pub shadows: BTreeMap<usize, Shadow>,
    /// Boxes that hide what lies under them from the pointer, set with
    /// [`Ui::blocking_panel`].
    pub blockers: std::collections::BTreeSet<usize>,
    /// Whether a button is the chosen one, set with [`Ui::selected`].
    pub selections: BTreeMap<usize, bool>,
    /// Check boxes that are partly on, set with [`Ui::mixed`].
    pub mixed: std::collections::BTreeSet<usize>,
    /// Radio buttons drawn as segments, set with [`Ui::segments`].
    pub segments: std::collections::BTreeSet<usize>,
    /// Hints of empty text areas by item index, set with [`Ui::placeholder`].
    pub placeholders: BTreeMap<usize, String>,
    /// Set while the content of [`Ui::picker_look`] is added.
    #[doc(hidden)]
    pub picker: Option<PickerLook>,
    #[doc(hidden)]
    pub lists: Vec<PendingList>,
    /// Visible item slots and the first logical row of each data list.
    #[doc(hidden)]
    #[cfg(target_os = "linux")]
    pub data_rows: Vec<(std::ops::Range<usize>, usize)>,
    #[doc(hidden)]
    pub placed: Vec<PlacedList>,
    /// Group titles by picker prefix, set with [`Ui::choice_groups`].
    pub choice_groups: BTreeMap<String, Vec<(String, String)>>,
    /// The items of each open picker list.
    #[doc(hidden)]
    pub popups: Vec<std::ops::Range<usize>>,
    /// Data of the [`VectorIcon`]s named by the icon items.
    pub vectors: Vec<VectorIcon>,
    /// Set with [`Ui::surface_accessibility`].
    pub surface_accessibility: Vec<SurfaceAccessibility>,
    /// Set with [`Ui::live_region`].
    pub live_regions: Vec<LiveRegion>,
    /// Button action keys set with [`Ui::window_press`].
    pub window_presses: std::collections::BTreeSet<String>,
    /// Keys set with [`Ui::edit_while_typing`].
    pub typing_edits: std::collections::BTreeSet<String>,
    /// Keys set with [`Ui::field_events`].
    pub event_fields: std::collections::BTreeSet<String>,
    /// Surface names set with [`Ui::focusable_surface`].
    pub focusable_surfaces: std::collections::BTreeSet<String>,
    /// Set with [`Ui::raw_keyboard`].
    pub raw_keyboard: bool,
    pub items: Vec<Item>,
}
impl Ui {
    fn add(&mut self, r: [i32; 4], t: impl Into<String>, mut a: Action, k: Kind) {
        if a.key().is_empty() && a.is_bound() {
            a = a.id(format!(
                "control-{}",
                self.items.iter().filter(|it| !it.action.is_empty()).count()
            ));
        }
        self.items.push(Item {
            syntax: None,
            rect: r,
            text: t.into(),
            action: a.key().into(),
            handler: a,
            centered: false,
            kind: k,
        })
    }
    pub fn text(&mut self, r: [i32; 4], t: impl Into<String>, s: Style) {
        self.add(r, t, Action::none(), Kind::Text(s))
    }
    pub fn centered_text(&mut self, r: [i32; 4], t: impl Into<String>, s: Style) {
        self.text(r, t, s);
        self.items.last_mut().unwrap().centered = true;
    }
    /// A box of one color. It is drawing only: a click on it reaches the
    /// control under it.
    pub fn panel(&mut self, r: [i32; 4], c: Fill, radius: i32) {
        self.add(r, "", Action::none(), Kind::Box(c, radius))
    }
    /// A panel that also keeps the pointer from what lies under it, such as
    /// the backdrop of a dialog drawn over a page. Controls added after it
    /// still take their clicks.
    ///
    /// On Windows a control always lies over every panel, and on Linux a panel
    /// never takes the pointer. Disable what a backdrop covers with
    /// [`Ui::enabled`] to keep it from answering there.
    pub fn blocking_panel(&mut self, r: [i32; 4], c: Fill, radius: i32) {
        self.blockers.insert(self.items.len());
        self.panel(r, c, radius)
    }
    /// An icon by name, [`Icon`] or application [`VectorIcon`], in the color
    /// of the style.
    pub fn icon(&mut self, r: [i32; 4], symbol: impl IconSource, s: Style) {
        symbol.add_icon(self, r, s)
    }
    /// Send the primary pointer press, drag and release on this button to
    /// [`Application::window_event`] in window coordinates. The window owns
    /// the sequence even if it redraws without the button. Returning false
    /// from the event handler never turns such a press into a button click.
    /// Focus, keyboard activation and accessibility actions stay native.
    ///
    /// Supply the button's [`Action::id`] on each render and enable
    /// [`Application::observes_window_events`]. Only enabled buttons match.
    pub fn window_press(&mut self, key: impl Into<String>) {
        let key = key.into();
        if !key.is_empty() {
            self.window_presses.insert(key);
        }
    }

    #[doc(hidden)]
    pub fn uses_window_press(&self, index: usize) -> bool {
        !self.window_presses.is_empty()
            && self.items.get(index).is_some_and(|item| {
                matches!(item.kind, Kind::Btn(_))
                    && !self.disabled.contains(&index)
                    && self.window_presses.contains(&item.action)
            })
    }

    pub fn button(&mut self, r: [i32; 4], t: impl Into<String>, action: Action, s: Button) {
        self.add(r, t, action, Kind::Btn(s))
    }
    pub fn field(
        &mut self,
        r: [i32; 4],
        placeholder: &str,
        key: &str,
        secret: bool,
    ) -> layout::Control<'_> {
        self.add(r, placeholder, Action::none().id(key), Kind::Field(secret));
        layout::Control::last(self)
    }
    pub fn check(&mut self, r: [i32; 4], t: impl Into<String>, action: Action, on: bool) {
        self.add(r, t, action, Kind::Check(on))
    }
    pub fn progress(&mut self, r: [i32; 4], fraction: f64) {
        self.add(r, "", Action::none(), Kind::Progress(fraction))
    }
    /// A progress bar that shows activity without a fraction, using the
    /// system's animation. It stands still under reduced motion and in a
    /// hidden window, and the application needs no timer of its own.
    pub fn indeterminate_progress(&mut self, r: [i32; 4]) {
        self.add(r, "", Action::none(), Kind::IndeterminateProgress)
    }
}
#[derive(Clone, Debug, Default)]
pub struct State {
    pub interactive: bool,
    pub page: String,
    pub values: BTreeMap<String, String>,
    pub status: String,
}
impl State {
    pub fn get(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }
    pub fn set(&mut self, key: &str, val: impl Into<String>) {
        self.values.insert(key.to_owned(), val.into());
    }
    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }
    pub fn toggle(&mut self, key: &str) {
        self.set(key, if self.on(key) { "0" } else { "1" })
    }
    pub fn go(&mut self, page: &str) {
        self.page = page.into();
        self.status.clear()
    }
}

/// 화면의 좌표는 왼쪽 위가 원점인 논리 포인트입니다.
pub trait Application {
    /// Opt in to window event notifications and input interception. Read it
    /// as constant for the window's lifetime: a window that starts to observe
    /// after it opened receives its keys, but no pointer, text or size events.
    fn observes_window_events(&self) -> bool {
        false
    }
    /// Offer physical keys from a focused native button to `window_event`
    /// on Windows and Linux. An application can opt in while capturing a key.
    /// Requires `observes_window_events`; text editors keep their native input.
    fn observes_focused_button_keys(&self) -> bool {
        false
    }
    /// Leave a physical key with a focused native button. For example, a
    /// viewer can forward F11 while keeping Enter for the button. Filters
    /// both key presses and releases, before key_value or window_event.
    /// This does not enable button observation or change text field input.
    fn keeps_button_key_native(&self, _code: &'static str) -> bool {
        false
    }
    /// macOS gives a shortcut to the menu bar before the window. While this is
    /// true, `window_event` hears of the key first, and the menus only get what
    /// it does not use. For a view that sends its keys elsewhere, such as a
    /// remote screen. Asked for every key, so it can follow the pointer without
    /// a render. macOS does not report a key released while Command is down;
    /// a key pressed during this is then released with Command.
    /// Needs `observes_window_events`. Text editors keep their native input,
    /// and picking a menu item with the pointer is unchanged. Not called on
    /// Windows and Linux.
    fn takes_keys_before_menus(&self) -> bool {
        false
    }
    /// Content coordinates match window_content_bounds_changed. The position
    /// is advisory on compositors without a global coordinate space.
    fn initial_window_bounds(&self) -> Option<[i32; 4]> {
        None
    }
    /// Start the window hidden and show it from a future redraw.
    fn initially_visible(&self) -> bool {
        true
    }
    /// Keep the application running after its native window is closed.
    /// Requires window event observation. Queried once at startup.
    fn hide_on_close(&self) -> bool {
        false
    }
    /// Deliver a user close request while leaving this window on screen.
    /// The model can later request hiding or closing, or stay open. Takes
    /// precedence over [`Self::hide_on_close`]. Requires window events, is
    /// queried once at startup, and does not apply to popups.
    fn defer_window_close(&self) -> bool {
        false
    }
    /// Delivered once per pending batch of user requests, before the next
    /// redraw. A deferred close does not cause a visibility notification.
    fn window_close_requested(&mut self) {}
    /// macOS asks the application to quit: the Quit menu item, a log out or a
    /// shutdown. Return the longest time to hold it, so that work such as
    /// saving a recording can finish. The application then quits when the model
    /// closes the root window through [`Self::take_window_close_request`], or
    /// when the time is up. Asked once, on the window thread of the root
    /// window; a second request to quit during that time ends it at once.
    /// `None` quits at once. Not called on Windows and Linux.
    fn defer_quit(&mut self) -> Option<std::time::Duration> {
        None
    }
    /// Called when the system requests reopening the application (currently macOS Dock).
    /// Return true when handled to suppress the default window reopening behavior.
    fn reopen(&mut self) -> bool {
        false
    }
    /// Open this window as a borderless popup. Queried once, before the window
    /// is created. A popup returned from `take_new_window` belongs to the
    /// window that returned it and closes with that window.
    fn popup(&self) -> Option<Popup> {
        None
    }
    /// Extend the content into the title bar. Return `Some` before the window
    /// is created to opt in, and keep returning `Some`. The values are read
    /// again after each render. Ignored for popups.
    fn title_bar(&self) -> Option<TitleBar> {
        None
    }
    /// The space taken by the window buttons over an extended title bar. Sent
    /// on the window thread before the first render and when it changes, for
    /// example in fullscreen. A render follows.
    fn title_bar_insets_changed(&mut self, _insets: TitleBarInsets) {}
    /// Give the system title bar the color of the window. Return `Some` before
    /// the window is created to opt in, and keep returning `Some`. The value
    /// is read again after each render, so it follows theme changes. Ignored
    /// for popups and for windows with [`title_bar`](Self::title_bar).
    ///
    /// AppKit, Windows 11 and GTK client decorations take the color. Older
    /// Windows versions and title bars drawn by an X11 window manager keep
    /// their own color. Windows paints a hidden title in the bar color.
    fn blended_title_bar(&self) -> Option<BlendedTitleBar> {
        None
    }
    /// Available displays before window_ready and when the topology changes.
    fn monitors_changed(&mut self, _monitors: &[Monitor]) {}
    /// Updated by the native window manager. Fullscreen is a separate mode.
    fn window_maximized_changed(&mut self, _maximized: bool) {}
    /// Requests are consumed on the window thread after WindowEvent::Redraw.
    fn take_window_bounds_request(&mut self) -> Option<[i32; 4]> {
        None
    }
    fn take_window_visibility_request(&mut self) -> Option<bool> {
        None
    }
    fn take_window_maximized_request(&mut self) -> Option<bool> {
        None
    }
    /// Create a separate native window on this application's event loop.
    /// Polled after a redraw until it returns `None`. The new model receives
    /// its own `window_ready` handle and does not need to implement `Send`.
    fn take_new_window(&mut self) -> Option<Box<dyn Application>> {
        None
    }
    /// Close this window after a redraw, even when user closes normally hide it.
    /// Closing a secondary window releases its model. Closing the root exits.
    fn take_window_close_request(&mut self) -> bool {
        false
    }
    /// Opt in to files dragged from other applications. Queried once, before
    /// each window is shown. Native text editors keep their own drop handling.
    fn accepts_file_drops(&self) -> bool {
        false
    }
    /// A file drag over the window, including native surfaces. Delivered on the
    /// window thread and followed by a render. Return true from `Enter` and
    /// `Move` to accept a drop at that position, and from `Drop` when taken.
    fn file_drag(&mut self, _event: FileDragEvent) -> bool {
        false
    }
    /// Asked on the window thread after each render while this window has no
    /// file dialog open. Record the request in `dispatch`, or record it and call
    /// `RedrawHandle::request` from another thread. The dialog does not block
    /// the event loop.
    fn take_file_dialog_request(&mut self) -> Option<FileDialog> {
        None
    }
    /// The result of the request, on the window thread. `Ok(None)` means the
    /// user cancelled. Closing the window closes its dialog without a result.
    fn file_dialog_finished(
        &mut self,
        _dialog: &FileDialog,
        _result: Result<Option<Vec<std::path::PathBuf>>, String>,
    ) {
    }
    /// Receive the top-level window's handle before `window_ready`, then `None`
    /// before the window is destroyed. Delivered on the window thread.
    fn native_window(&mut self, _window: Option<NativeHandle>) {}
    /// Follow the views created for `Ui::native_surface`. Delivered on the window
    /// thread, also without window event observation. Drawing needs no
    /// render of the view model. Do not run a nested event loop or
    /// destroy the window from this method.
    fn native_surface(&mut self, _name: &str, _surface: NativeHandle, _event: SurfaceEvent) {}
    /// The position of a [`Ui::scroll_area`] changed, or the area is new. Return
    /// true to render, for example when other rows must be created. Scrolling
    /// itself needs no render. Delivered on the window thread.
    fn scrolled(&mut self, _area: &str, _position: ScrollPosition) -> bool {
        false
    }
    /// Move a scroll area. Polled after each render until it returns `None`.
    /// Record the request in `dispatch`, or record it and call
    /// `RedrawHandle::request`. A request for an area that is not in the view
    /// is dropped.
    fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
        None
    }
    /// Move the keyboard focus to a control. Polled after each render until it
    /// returns `None`; the last request wins. Record the request in `dispatch`,
    /// or record it and call `RedrawHandle::request`, so that the render which
    /// follows contains the control. A request for a control that is not in
    /// that view, or that cannot have the focus, is dropped. A scroll area is
    /// moved to show the control. The window is not activated; an inactive
    /// window gives the control the focus when it is next activated. Text that
    /// an input method is composing is committed first.
    fn take_focus_request(&mut self) -> Option<FocusRequest> {
        None
    }
    /// A key pressed in a field declared with [`Ui::field_events`], on the
    /// window thread. The model holds the field's text before the call. Return
    /// true to consume the key, which renders; return false to leave it to the
    /// field. An input method that is composing gets the key first, and a key
    /// that it consumes is not offered.
    fn field_key(&mut self, _field: &str, _press: FieldKeyPress) -> bool {
        false
    }
    /// A field declared with [`Ui::field_events`] gained or lost the keyboard
    /// focus within its window, on the window thread. The model holds the
    /// field's text before the call, and a render follows. Deactivating the
    /// window changes nothing. A field that leaves the view or is no longer
    /// declared reports no loss.
    fn field_focus_changed(&mut self, _field: &str, _focused: bool) {}
    /// The smallest content size and whether the user can resize the window.
    /// Read before the window is created and after each render. A window that
    /// is smaller than a new minimum grows to it and keeps its top left corner;
    /// a maximized or fullscreen window takes the limits when it is restored.
    /// Requires `observes_window_events`, which is how a view learns its size.
    /// Ignored for popups.
    fn window_limits(&self) -> WindowLimits {
        WindowLimits::default()
    }
    /// Keep part of the content in proportion when the user drags a border.
    /// Read with [`Self::window_limits`]. Affects neither programmatic bounds
    /// requests nor fullscreen. On Linux this is a window manager hint and
    /// compositors can ignore it. Return `None` to allow free resizing.
    fn window_aspect(&self) -> Option<WindowAspect> {
        None
    }
    /// Receive this window’s cloneable redraw handle before the first window events.
    fn window_ready(&mut self, _redraw: RedrawHandle) {}
    /// Called for event observers when the content moves or the window is
    /// shown, hidden, minimized or restored. The rectangle is [x, y, w, h],
    /// with top-left screen origin, in AppKit points on macOS and physical
    /// pixels on Windows and X11. Wayland does not expose global coordinates.
    /// A visible window can therefore have no rectangle. Focus is independent.
    fn window_content_bounds_changed(&mut self, _bounds: Option<[i32; 4]>, _visible: bool) {}
    /// Where the app is taking text, as `[x, y, w, h]` in logical points of
    /// the content, usually the caret or the composed text. Input methods open
    /// their candidate window next to it. It is read after each window event
    /// and redraw request, without calling `render`, and by macOS whenever it
    /// places the candidate window. `None` keeps the system default. Requires
    /// `observes_window_events`; native editors place their own.
    fn ime_cursor_area(&self) -> Option<[i32; 4]> {
        None
    }
    /// The caret or selected clause inside the composition, as byte offsets on
    /// character boundaries of the string in the `WindowEvent::ImePreedit`
    /// that follows. An empty range is a caret. Not called for an empty
    /// composition.
    fn ime_selection(&mut self, _selection: std::ops::Range<usize>) {}
    /// The text that the keyboard layout gives the physical key in the
    /// `WindowEvent::Key` that follows. Shift, Caps Lock and AltGr apply;
    /// Control, Alt, Command and Windows do not. `None` for keys without text.
    fn key_value(&mut self, _value: Option<&str>) {}
    /// How many consecutive presses the `PointerKind::Down` that follows makes,
    /// starting at 1, using the system's double-click time and distance.
    fn click_count(&mut self, _count: u32) {}
    /// A trackpad pinch at a point in the window, in the same coordinates as
    /// pointer events. A positive change zooms in, a negative one zooms out.
    /// Return true to consume the gesture before native controls receive it.
    fn magnify(&mut self, _x: f64, _y: f64, _change: f64) -> bool {
        false
    }
    /// Return true to consume a key or pointer event before native control handling.
    fn window_event(&mut self, _event: WindowEvent) -> bool {
        false
    }
    /// Start on the primary display when set to fullscreen. The usual size
    /// still supplies the normal window size used when leaving fullscreen.
    fn initial_window_mode(&self) -> WindowMode {
        WindowMode::Windowed
    }
    /// Take the desired mode after WindowEvent::Redraw. Record the request
    /// and call RedrawHandle::request to schedule it on the window thread.
    /// The native transition is reported by WindowEvent::ModeChanged.
    fn take_window_mode_request(&mut self) -> Option<WindowMode> {
        None
    }
    /// Consume a pending request to restore and focus the existing window.
    /// Polled on the window thread after `WindowEvent::Redraw`. Use the redraw
    /// handle to wake the window after recording a request from another thread.
    fn take_activation_request(&mut self) -> bool {
        false
    }
    /// The token that lets the window of [`Self::take_activation_request`] come
    /// to the front on Linux. A process that the desktop launched finds it in
    /// `XDG_ACTIVATION_TOKEN`, or in `DESKTOP_STARTUP_ID` on X11, and can pass it
    /// to the running application. Read once after an activation request.
    /// Without one the compositor may only announce the window. Ignored on
    /// macOS and Windows.
    fn take_activation_token(&mut self) -> Option<String> {
        None
    }
    /// Consume a pending request to minimize the window. Polled like
    /// [`Self::take_activation_request`]; record it and call
    /// `RedrawHandle::request`. Ignored for popups and hidden windows.
    fn take_window_minimize_request(&mut self) -> bool {
        false
    }
    /// Report this window to screen readers as a dialog. It changes nothing
    /// else. Queried once, before the window is shown. Ignored for popups.
    fn dialog_window(&self) -> bool {
        false
    }
    /// Opt in to a native tray icon and hide-on-close when the tray is available.
    /// Queried once for the root before its window is shown.
    fn tray_config(&self) -> Option<TrayConfig> {
        None
    }
    /// Replaces the tray icon while `Some`, to show an application state. Use a
    /// square picture with a transparent background. Read on the window thread
    /// after each render of the root window; `None` restores the icon of the
    /// platform or the Linux panel variant below.
    fn tray_icon(&self) -> Option<media::Raster> {
        None
    }
    /// Linux panel variant used when tray_icon() returns None. A dark panel
    /// normally needs light artwork. None means the panel color is unknown.
    fn tray_icon_for_bar(&self, _dark: Option<bool>) -> Option<media::Raster> {
        None
    }
    /// Override the Open and Quit labels, in that order, when the tray menu opens (after each render on Linux).
    /// Return `None` to use the labels from the initial [TrayConfig]. Changing
    /// the labels has no effect on the icon or the visibility of the window.
    fn tray_menu_labels(&self) -> Option<(&str, &str)> {
        None
    }
    /// Current application entries, queried on the window thread when the tray menu opens (after each render on Linux).
    fn tray_menu(&self) -> Vec<TrayMenuItem> {
        Vec::new()
    }
    /// Handle an enabled application command chosen from the tray menu.
    fn tray_command(&mut self, _id: &str) {}
    /// The menu bar, read from the root window after each render and applied
    /// when it changes. macOS shows it at the top of the screen and keeps its
    /// standard menu while this is `None`. Windows and Linux show it inside
    /// the root window, except over an extended title bar, in fullscreen and
    /// in popups, where its shortcuts still work.
    fn menu_bar(&self) -> Option<MenuBar> {
        None
    }
    /// Whether Windows and Linux show the bar of [`Application::menu_bar`].
    /// Without it the shortcuts still work. macOS always shows its menu.
    fn menu_bar_visible(&self) -> bool {
        true
    }
    /// The color of the scroll bar thumbs in `0xRRGGBB` format, read after
    /// each render. Onbit draws it translucent. `None` uses the text color of
    /// the theme. High contrast settings keep the colors of the system.
    fn scroll_bar_color(&self) -> Option<u32> {
        None
    }
    /// A command chosen from the menu bar or its shortcut. A render follows.
    fn menu_command(&mut self, _id: &str) {}
    /// Receive a URL opened by macOS on the window thread.
    fn open_url(&mut self, _url: &str) {}
    fn title(&self) -> &str;
    fn size(&self) -> (i32, i32);
    fn render(&self) -> Ui;
    /// Optional stable identity for a frequently revisited, non-sensitive view.
    /// Backends may discard cached views at any time. State belongs to the model.
    fn scene_key(&self) -> Option<&str> {
        None
    }
    /// Keep window chrome in the system appearance while previewing a
    /// different content theme. Honored by AppKit. Defaults to matching content.
    fn system_window_appearance(&self) -> bool {
        false
    }
    /// Optionally supply a pure alternate preview of the same public content.
    /// Backends may request it during idle time, without dispatching actions.
    fn alternate_preview(&self) -> Option<Ui> {
        None
    }
    /// Allow AppKit to keep the changing portion of two non-sensitive
    /// theme previews briefly, sharing identical decorations above them.
    fn share_theme_decorations(&self) -> bool {
        false
    }
    /// Permit a limited set of stable native buttons to be prepared while
    /// idle. Intended for interactive theme previews on non-sensitive screens.
    fn prepare_theme_buttons(&self) -> bool {
        false
    }
    /// Opt in to retaining a native hierarchy for each appearance of a
    /// non-sensitive screen. Return None for private content and editors.
    /// The key must change when navigating to a different screen.
    fn appearance_cache_key(&self) -> Option<&str> {
        None
    }
    fn value(&self, key: &str) -> &str;
    fn edit(&mut self, key: &str, value: String);
    fn dispatch(&mut self, action: &Action);
    #[cfg(feature = "diagnostics")]
    fn scenario(&mut self, _case: &str) {}
    /// Called before the initial render with the system motion preference,
    /// and again when it changes while the window is open.
    fn set_reduced_motion(&mut self, _reduced: bool) {}
    /// Request a 100 ms animation step. Idle views schedule no timer, and a
    /// hidden or minimized window pauses it.
    fn animating(&self) -> bool {
        false
    }
    /// Run queued work after `RedrawHandle::wake`, on the window thread and
    /// without `render`. Wakes are combined, so take everything that is
    /// waiting. Return true to redraw as `RedrawHandle::request` does. Window
    /// requests such as `take_window_close_request` are only read then.
    fn woken(&mut self) -> bool {
        false
    }
    /// Ask for `animation_frame` at the display's refresh rate while the
    /// window is shown. Read after every render, wake and window event.
    fn wants_animation_frames(&self) -> bool {
        false
    }
    /// One frame of an application animation, on the window thread. Return
    /// true to render. Under reduced motion one frame follows a change, so
    /// move to the final state and stop asking.
    fn animation_frame(&mut self, _frame: AnimationFrame) -> bool {
        false
    }
    fn tick(&mut self) {}
}

impl Style {
    /// Set the foreground without changing the type scale, weight or face.
    pub fn colored(self, rgb: u32) -> Self {
        if let Self::Custom(font) = self {
            return Self::Custom(font.color(rgb));
        }
        match self.font() {
            (14, false, false) => Self::Color(rgb),
            (14, false, true) => Self::Ink(rgb),
            font => Self::Tinted(rgb, font),
        }
    }
    /// This style's color in another font. Semantic colors keep following
    /// the theme.
    pub fn with_font(self, font: Font) -> Self {
        Self::Custom(font.follow(self))
    }
    /// The font of [`Style::Custom`]. The other styles use fixed faces.
    pub fn custom_font(self) -> Option<Font> {
        match self {
            Self::Custom(font) => Some(font),
            _ => None,
        }
    }
    /// Size, bold and monospace. A custom size is rounded to a whole unit.
    pub fn font(self) -> (i32, bool, bool) {
        match self {
            Self::Custom(font) => (
                font.size().round() as i32,
                font.face_weight() >= Weight::SEMIBOLD,
                font.face_family() == Family::Monospace,
            ),
            Self::Tinted(_, font) => font,
            Self::Title | Self::NightTitle => (24, true, false),
            Self::OnAvatar | Self::Heading | Self::NightHeading => (16, true, false),
            Self::NightMuted | Self::Muted | Self::Small => (12, false, false),
            Self::Code => (13, false, true),
            Self::Mono | Self::Ink(_) => (14, false, true),
            _ => (14, false, false),
        }
    }
    pub fn rgb(self) -> u32 {
        Theme::Light.ink(self)
    }
}
impl Fill {
    pub fn rgb(self) -> u32 {
        Theme::Light.fill(self)
    }
}
impl Item {
    pub fn event(&self) -> Action {
        self.handler.clone().id(&self.action)
    }
}

impl Ui {
    /// Set a spoken name for every control with this action, without changing
    /// its visible label.
    pub fn label_action(&mut self, action: impl Into<String>, label: impl Into<String>) {
        self.action_labels.push((action.into(), label.into()));
    }
    /// The name set with [`Ui::label_action`] for an action, if it says anything.
    #[doc(hidden)]
    pub fn action_name(&self, action: &str) -> Option<&str> {
        self.action_label(action).filter(|label| !label.is_empty())
    }

    fn action_label(&self, action: &str) -> Option<&str> {
        if action.is_empty() {
            return None;
        }
        self.action_labels
            .iter()
            .rev()
            .find(|(key, _)| key == action)
            .map(|(_, label)| label.trim())
    }
    /// 인접한 아이콘과 라벨은 빈 행 버튼의 접근성 이름도 제공합니다.
    pub fn accessible_name(&self, index: usize) -> &str {
        let item = &self.items[index];
        if let Some(label) = self.action_label(&item.action) {
            return label;
        }
        if !item.text.trim().is_empty() {
            return item.text.trim();
        }
        let [x, y, w, h] = item.rect;
        let mut symbol = None;
        // Rectangles are comparable only within one scroll area.
        let end = match self.scroll_of(index) {
            Some(area) => self.scrolls[area].items.end,
            None => self.items.len(),
        };
        for (at, overlay) in self.items[..end].iter().enumerate().skip(index + 1) {
            let [a, b, c, d] = overlay.rect;
            if a < x || b < y || a + c > x + w + 2 || b + d > y + h + 2 {
                continue;
            }
            if self.scroll_of(at) != self.scroll_of(index) {
                continue;
            }
            match &overlay.kind {
                Kind::Text(_) if !overlay.text.is_empty() => return overlay.text.trim(),
                Kind::Icon(name, _) if !vector::is_vector_name(name) => {
                    symbol = Some(name.as_str())
                }
                _ => {}
            }
        }
        symbol.unwrap_or(&item.action)
    }
}

/// 한 줄 또는 한 열에 컨트롤을 배치합니다. 할당 크기는 남은 영역을 넘지 않습니다.
pub struct Stack {
    pub remaining: [i32; 4],
    axis: usize,
    gap: i32,
}
impl Stack {
    pub fn row(rect: [i32; 4], gap: i32) -> Self {
        Self {
            remaining: rect,
            axis: 0,
            gap: gap.max(0),
        }
    }
    pub fn column(rect: [i32; 4], gap: i32) -> Self {
        Self {
            axis: 1,
            ..Self::row(rect, gap)
        }
    }
    pub fn take(&mut self, length: i32) -> [i32; 4] {
        let mut r = self.remaining;
        let i = self.axis;
        let max = r[i + 2].max(0);
        r[i + 2] = length.clamp(0, max);
        let advance = (r[i + 2] + self.gap).min(max);
        self.remaining[i] += advance;
        self.remaining[i + 2] -= advance;
        r
    }
}
#[test]
fn layout_gaps_and_limits() {
    let mut row = Stack::row([10, 20, 80, 32], 8);
    assert_eq!(row.take(30), [10, 20, 30, 32]);
    assert_eq!(row.take(100), [48, 20, 42, 32]);
    assert_eq!(row.remaining, [90, 20, 0, 32]);
}

impl Ui {
    /// For each new item return its native view's old slot, if any. The view is
    /// unchanged, except that a text field or text area with the same action and
    /// kind keeps its view, and with it the caret, selection, composition and
    /// undo history, when its place or hint changes within its scroll area.
    /// AppKit and GTK also keep identical images within one native parent.
    /// Input text lives in the application and must be synchronized separately.
    pub fn reuse_from(&self, old: &Ui) -> Vec<Option<usize>> {
        use std::{collections::HashMap, mem::discriminant};
        let mut result = vec![None; self.items.len()];
        if old.items.is_empty() {
            return result;
        }
        // Use the same key for the fast path and for shifted slots. Win32
        // paints images directly and needs both rectangles for invalidation.
        fn key(ui: &Ui, i: usize) -> (Option<&str>, [i32; 4]) {
            let (parent, rect) = ui.place(i);
            if cfg!(any(target_os = "macos", target_os = "linux"))
                && matches!(ui.items[i].kind, Kind::Image(_))
            {
                (parent, [0; 4])
            } else {
                (parent, rect)
            }
        }
        // A flat view needs no per-item parent table. Cache scroll lookups
        // only for layouts where resolving the native parent involves a scan.
        fn places<'a>(ui: &'a Ui) -> impl Fn(usize) -> (Option<&'a str>, [i32; 4]) {
            let table = (!ui.scrolls.is_empty())
                .then(|| (0..ui.items.len()).map(|i| key(ui, i)).collect::<Vec<_>>());
            move |i| match &table {
                Some(keys) => keys[i],
                None => key(ui, i),
            }
        }
        let here = places(self);
        let there = places(old);
        let same = |i: usize, j: usize| {
            let (x, y) = (&self.items[i], &old.items[j]);
            here(i) == there(j)
                && x.text == y.text
                && x.syntax == y.syntax
                && x.action == y.action
                && x.handler == y.handler
                && x.centered == y.centered
                && x.kind == y.kind
                // These have native views of their own.
                && self.looks.contains_key(&i) == old.looks.contains_key(&j)
                && self.segments.contains(&i) == old.segments.contains(&j)
                && self.placeholders.contains_key(&i) == old.placeholders.contains_key(&j)
                && (!matches!(x.kind, Kind::Btn(_))
                    || !x.text.trim().is_empty()
                    || self.accessible_name(i) == old.accessible_name(j))
        };
        // Surfaces follow their name, whatever their geometry or order, but
        // not into another native parent.
        for (i, item) in self.items.iter().enumerate() {
            if matches!(item.kind, Kind::NativeSurface(_)) {
                let previous = old
                    .items
                    .iter()
                    .position(|it| it.kind == item.kind)
                    .filter(|&j| there(j).0 == here(i).0);
                result[i] = previous.filter(|_| !result[..i].contains(&previous));
            }
        }
        // The common case (a selection, progress or status change) needs
        // only a linear scan. Index unmatched slots for insertions/removals.
        let mut misses = old.items.len().abs_diff(result.len());
        for (i, slot) in result.iter_mut().enumerate().take(old.items.len()) {
            if same(i, i) {
                *slot = Some(i);
            } else {
                misses += 1;
            }
        }
        // A single changed slot cannot have traded places with a sibling.
        if misses == 0 {
            return result;
        }
        if misses > 1 {
            // A scrolled row usually has a unique place, kind and text.
            // Store one slot inline. Only overlapping duplicates need a
            // separate allocation, and keep their original match order.
            let mut unmatched: HashMap<_, (Option<usize>, Vec<usize>)> =
                HashMap::with_capacity(misses.min(old.items.len()));
            for (j, x) in old.items.iter().enumerate() {
                if result.get(j) == Some(&Some(j)) {
                    continue;
                }
                let key = (
                    there(j),
                    discriminant(&x.kind),
                    x.action.as_str(),
                    x.text.as_str(),
                );
                let (first, more) = unmatched.entry(key).or_default();
                if first.is_none() {
                    *first = Some(j);
                } else {
                    more.push(j);
                }
            }

            for (i, x) in self.items.iter().enumerate() {
                if result[i].is_some() {
                    continue;
                }
                let key = (
                    here(i),
                    discriminant(&x.kind),
                    x.action.as_str(),
                    x.text.as_str(),
                );
                if let Some((first, more)) = unmatched.get_mut(&key) {
                    if let Some(at) = more.iter().rposition(|&j| same(i, j)) {
                        result[i] = Some(more.swap_remove(at));
                    } else if first.is_some_and(|j| same(i, j)) {
                        result[i] = *first;
                        *first = more.pop();
                    }
                }
            }
        }
        self.keep_editors(old, &mut result);
        result
    }

    /// Editors that moved, were resized or got another hint.
    fn keep_editors(&self, old: &Ui, result: &mut [Option<usize>]) {
        let editor = |item: &Item| {
            matches!(item.kind, Kind::Field(_) | Kind::TextArea) && !item.action.is_empty()
        };
        for (i, item) in self.items.iter().enumerate() {
            if result[i].is_some() || !editor(item) {
                continue;
            }
            result[i] = old.items.iter().enumerate().position(|(j, was)| {
                was.kind == item.kind
                    && was.action == item.action
                    && old.place(j).0 == self.place(i).0
                    // These have native views of their own.
                    && self.looks.contains_key(&i) == old.looks.contains_key(&j)
                    && self.placeholders.contains_key(&i) == old.placeholders.contains_key(&j)
                    && !result.contains(&Some(j))
            });
        }
    }
}
#[test]
fn overlapping_captions_match_their_style_once_in_the_original_order() {
    use Style::{Body, Heading, Muted, Title};
    let labels = |styles: &[Style]| {
        let mut ui = Ui::default();
        for &style in styles {
            ui.text([10, 20, 80, 24], "File", style);
        }
        ui
    };
    let old = labels(&[Heading, Body, Muted, Body]);
    let next = labels(&[Title, Heading, Body, Muted, Body, Body]);
    // The first caption takes the first slot, which is then filled by
    // the last duplicate. The next match still searches back to front.
    assert_eq!(
        next.reuse_from(&old),
        [None, Some(0), Some(1), Some(2), Some(3), None]
    );
}

#[test]
fn reuse_preserves_identity_and_accessibility() {
    let mut old = Ui::default();
    let r = [0, 0, 200, 30];
    old.field(r, "검색", "query", false);
    old.button(r, "", Action::none().id("open"), Button::Row);
    old.text(r, "문서", Style::Body);
    let mut new = old.clone();
    new.items[2].text = "사진".into();
    assert_eq!(new.reuse_from(&old), [Some(0), None, None]);
    new.items.insert(0, old.items[2].clone());
    assert_eq!(new.reuse_from(&old), [Some(2), Some(0), None, None]);
    new.items[1].kind = Kind::Field(true);
    new.items.push(old.items[2].clone());
    assert_eq!(new.reuse_from(&old), [Some(2), None, None, None, None]);
}

mod carousel;
pub use carousel::{Carousel, Playback};
pub mod data;
pub mod forms;
pub mod layout;
pub mod media;
pub mod text;
pub mod widgets;

mod theme;
pub use theme::{Contrast, Theme, TonalFamily};

#[test]
fn editors_keep_their_view_when_only_their_place_changes() {
    let form = |rows: i32, width: i32| {
        let mut ui = Ui::default();
        for row in 0..rows {
            ui.text([0, row * 30, 100, 30], "Row", Style::Body);
        }
        let y = rows * 30;
        ui.field([0, y, width, 30], "Name", "name", false);
        ui.field([0, y + 40, width, 30], "Password", "password", true);
        ui.text_area([0, y + 80, width, 60], "Notes", "notes");
        ui
    };
    let old = form(1, 200);
    let editors = |ui: &Ui| ui.reuse_from(&old).split_off(ui.items.len() - 3);
    assert_eq!(editors(&form(3, 260)), [Some(1), Some(2), Some(3)]);
    assert_eq!(editors(&form(0, 200)), [Some(1), Some(2), Some(3)]);

    // Another document, another kind of editor or another parent starts over.
    let mut new = form(2, 200);
    new.items[2].action = "title".into();
    new.items[3].kind = Kind::Field(false);
    assert_eq!(editors(&new), [None, None, Some(3)]);
    let mut scrolled = Ui::default();
    scrolled.scroll_area(
        [0, 0, 200, 100],
        "list",
        ScrollAxes::Vertical,
        [0, 300],
        |ui, _| {
            ui.field([0, 0, 200, 30], "Name", "name", false);
        },
    );
    assert_eq!(scrolled.reuse_from(&old), [None]);
}

#[test]
fn only_a_name_that_says_something_is_given() {
    let mut ui = Ui::default();
    ui.field([0, 0, 200, 30], "Search", "query", false);
    ui.label_action("blank", " ");
    ui.label_action("", "No action");
    ui.text([0, 40, 200, 30], "File 12", Style::Body);
    assert_eq!(ui.accessible_name(1), "File 12");
    assert_eq!(ui.action_name("query"), None);
    assert_eq!(ui.action_name("blank"), None);
    assert_eq!(ui.action_name(""), None);
    assert_eq!(ui.accessible_name(0), "Search");
    ui.label_action("query", " Find a file ");
    assert_eq!(ui.action_name("query"), Some("Find a file"));
    assert_eq!(ui.accessible_name(0), "Find a file");
}

#[test]
fn image_reuse_respects_pixels_order_names_and_parents() {
    let red = media::Raster::from_rgb(1, 1, vec![0xff0000]).unwrap();
    let blue = media::Raster::from_rgb(1, 1, vec![0x0000ff]).unwrap();
    let scene = |key: &str, size, images: &[&media::Raster]| {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 200, 100],
            key,
            ScrollAxes::Vertical,
            [0, 300],
            |ui, _| {
                for image in images {
                    ui.raster_image([size, size, size, size], image);
                }
            },
        );
        ui
    };
    let old = scene("list", 20, &[&red, &blue]);
    let mut next = scene("list", 40, &[&blue, &red, &red]);
    if !cfg!(any(target_os = "macos", target_os = "linux")) {
        assert_eq!(next.reuse_from(&old), [None, None, None]);
    } else {
        let slots = next.reuse_from(&old);
        assert_eq!(slots[0], Some(1));
        assert_eq!(slots.iter().filter(|&&v| v == Some(0)).count(), 1);
        assert_eq!(slots.iter().flatten().count(), 2);
    }
    next.items[0].text = "Blue".into();
    assert_eq!(next.reuse_from(&old)[0], None);
    assert_eq!(scene("other", 20, &[&red]).reuse_from(&old), [None]);
    assert_eq!(
        scene("list", 20, &[&red]).reuse_from(&scene("list", 20, &[&blue])),
        [None]
    );
}

impl Item {
    /// Visit the complete label in order, including the gaps between tokens.
    #[doc(hidden)]
    pub fn styled_parts(&self, theme: Theme, base: Style, mut part: impl FnMut(&str, u32)) {
        let mut offset = 0;
        for (range, style) in self.syntax.as_deref().unwrap_or_default() {
            let Some(token) = self.text.get(range.clone()) else {
                continue;
            };
            if range.start < offset {
                continue;
            }
            if offset < range.start {
                part(&self.text[offset..range.start], theme.ink(base));
            }
            part(token, theme.ink(*style));
            offset = range.end;
        }
        if offset < self.text.len() {
            part(&self.text[offset..], theme.ink(base));
        }
    }
}
