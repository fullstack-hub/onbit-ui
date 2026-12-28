//! Borderless popups and application content in the title bar.
use crate::{Fill, Kind, Ui};

/// A window without a title bar or system frame. See
/// [`Application::popup`](crate::Application::popup).
///
/// The size comes from [`Application::size`](crate::Application::size). The
/// position comes from `initial_window_bounds` in screen coordinates, else from
/// [`Popup::anchor`], else the window system centers the popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Popup {
    /// Only the items of the view are painted. The rest of the window shows
    /// what is behind it and passes pointer input through.
    pub transparent: bool,
    pub always_on_top: bool,
    /// Accept keyboard focus. When false, clicks reach the popup's controls
    /// while text input stays with the previously focused window.
    pub focusable: bool,
    /// Close the popup when the pointer is pressed in another window of the
    /// application, or when the application or the focused popup loses focus.
    /// A model with `hide_on_close` is hidden instead.
    pub close_on_outside_click: bool,
    /// Top left corner relative to the content of the opening window, in that
    /// window's logical units. The popup is kept inside the display.
    pub anchor: Option<[i32; 2]>,
}

impl Default for Popup {
    fn default() -> Self {
        Self::new()
    }
}

impl Popup {
    /// An opaque, focusable popup that stays open until the model closes it.
    pub fn new() -> Self {
        Self {
            transparent: false,
            always_on_top: false,
            focusable: true,
            close_on_outside_click: false,
            anchor: None,
        }
    }
    pub fn transparent(mut self, value: bool) -> Self {
        self.transparent = value;
        self
    }
    pub fn always_on_top(mut self, value: bool) -> Self {
        self.always_on_top = value;
        self
    }
    pub fn focusable(mut self, value: bool) -> Self {
        self.focusable = value;
        self
    }
    pub fn close_on_outside_click(mut self, value: bool) -> Self {
        self.close_on_outside_click = value;
        self
    }
    pub fn anchor(mut self, x: i32, y: i32) -> Self {
        self.anchor = Some([x, y]);
        self
    }
}

/// Application content in place of the title bar. The window keeps its system
/// buttons. See [`Application::title_bar`](crate::Application::title_bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleBar {
    /// Height of the area the application uses as its title bar.
    pub height: i32,
    /// macOS: top left corner of the close button. `None` keeps the system
    /// position. Other platforms ignore this.
    pub traffic_lights: Option<[i32; 2]>,
}

impl TitleBar {
    pub fn new(height: i32) -> Self {
        Self {
            height,
            traffic_lights: None,
        }
    }
    pub fn traffic_lights(mut self, x: i32, y: i32) -> Self {
        self.traffic_lights = Some([x, y]);
        self
    }
}

/// The system title bar in the color of the window, without a separator. The
/// system still draws the window buttons and moves the window. See
/// [`Application::blended_title_bar`](crate::Application::blended_title_bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlendedTitleBar {
    /// The color behind the content, resolved with the theme of the view.
    pub fill: Fill,
    /// Draw no title text. The window keeps its title for window lists, menus
    /// and assistive technology.
    pub hide_title: bool,
}

impl BlendedTitleBar {
    pub fn new(fill: Fill) -> Self {
        Self {
            fill,
            hide_title: false,
        }
    }
    pub fn hide_title(mut self, value: bool) -> Self {
        self.hide_title = value;
        self
    }
}

/// Space to keep free of content in an extended title bar, in logical units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TitleBarInsets {
    /// Window buttons at the left edge. Zero in fullscreen.
    pub left: i32,
    /// Window buttons at the right edge. Zero in fullscreen.
    pub right: i32,
    /// Height of the title bar area. Zero in fullscreen.
    pub height: i32,
}

/// A rectangle that moves the window. See [`Ui::drag_region`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DragRegion {
    pub rect: [i32; 4],
    /// Number of items below the region. Later surfaces cover it.
    pub above: usize,
}

impl Ui {
    /// Move the window when the pointer drags inside `rect`, and apply the
    /// system's title bar double click there. Controls, items with an action,
    /// pointer regions and native surfaces added after this call are excluded.
    pub fn drag_region(&mut self, rect: [i32; 4]) {
        let above = self.items.len();
        self.drag_regions.push(DragRegion { rect, above });
    }

    /// Whether a press at this point in logical UI coordinates moves the window.
    pub fn drags_window(&self, x: i32, y: i32) -> bool {
        let Some(region) = (0..self.drag_regions.len())
            .rev()
            .find(|&region| self.drag_region_contains(region, x, y))
            .map(|region| &self.drag_regions[region])
        else {
            return false;
        };
        let control = self.items.iter().enumerate().any(|(index, item)| {
            self.item_contains(index, x, y)
                && (!item.action.is_empty()
                    || matches!(
                        item.kind,
                        Kind::Btn(_)
                            | Kind::Field(_)
                            | Kind::TextArea
                            | Kind::Range(_)
                            | Kind::Calendar(_)
                            | Kind::Check(_)
                            | Kind::Radio { .. }
                            | Kind::Switch(_)
                            | Kind::Tree(_)
                    )
                    || (index >= region.above && matches!(item.kind, Kind::NativeSurface(_))))
        });
        let pointer = self.gestures.iter().enumerate().any(|(index, gesture)| {
            let (crate::Gesture::ClickRegion { rect, .. }
            | crate::Gesture::ScrollBar { track: rect, .. }) = gesture
            else {
                return false;
            };
            let [a, b, w, h] = *rect;
            self.gesture_point(index, x, y).is_some_and(|(x, y)| {
                x >= a && y >= b && x < a.saturating_add(w) && y < b.saturating_add(h)
            })
        });
        !control && !pointer
    }
}

#[test]
fn controls_are_excluded_from_drag_regions() {
    use crate::{Action, Button, Fill, Style};
    let mut ui = Ui::default();
    ui.native_surface([0, 0, 100, 100], "below");
    ui.button([10, 0, 40, 30], "Before", Action::none(), Button::Normal);
    ui.drag_region([0, 0, 400, 40]);
    ui.panel([0, 0, 400, 40], Fill::Card, 0);
    ui.text([60, 5, 60, 20], "Title", Style::Heading);
    ui.button([200, 5, 40, 30], "Go", Action::none(), Button::Normal);
    ui.native_surface([300, 0, 50, 40], "video");
    assert!(ui.drags_window(70, 10));
    assert!(ui.drags_window(5, 10));
    assert!(!ui.drags_window(20, 10));
    assert!(!ui.drags_window(210, 10));
    assert!(!ui.drags_window(310, 10));
    assert!(!ui.drags_window(70, 40));
}

#[test]
fn popups_default_to_focusable_and_stay_open() {
    let popup = Popup::default();
    assert!(popup.focusable);
    assert!(!popup.close_on_outside_click && !popup.transparent && !popup.always_on_top);
    assert_eq!(popup.anchor(4, -8).anchor, Some([4, -8]));
    assert_eq!(TitleBar::new(44).traffic_lights(12, 14).height, 44);
    let blended = BlendedTitleBar::new(Fill::Canvas);
    assert!(!blended.hide_title && blended.hide_title(true).hide_title);
}
