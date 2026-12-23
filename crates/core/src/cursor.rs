//! Pointer shapes over parts of a view.
use crate::{Kind, Ui};

/// A system pointer shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    /// The arrow.
    #[default]
    Default,
    /// The hand shown over something that opens or activates.
    Pointer,
    /// The text insertion beam.
    Text,
    ResizeHorizontal,
    ResizeVertical,
    /// Diagonal between the top left and bottom right corners.
    ResizeNwse,
    /// Diagonal between the top right and bottom left corners.
    ResizeNesw,
    Crosshair,
    /// An open hand over something that can be dragged.
    Grab,
    /// A closed hand while dragging.
    Grabbing,
    NotAllowed,
    Hidden,
}

/// A rectangle with its own pointer shape. See [`Ui::cursor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorRegion {
    pub rect: [i32; 4],
    pub cursor: Cursor,
    /// Number of items below the region. Later items cover it.
    pub above: usize,
}

impl Ui {
    /// Show `cursor` while the pointer is inside `rect`, over an item or a
    /// native surface added before this call. Controls, boxes and surfaces
    /// added later cover the region; text, icons and images do not. A later
    /// region wins where regions overlap. Outside every region the native
    /// control under the pointer keeps its own shape.
    pub fn cursor(&mut self, rect: [i32; 4], cursor: Cursor) {
        let above = self.items.len();
        self.cursors.push(CursorRegion {
            rect,
            cursor,
            above,
        });
    }

    /// The shape requested at a point in logical UI coordinates.
    pub fn cursor_at(&self, x: i32, y: i32) -> Option<Cursor> {
        let region = (0..self.cursors.len())
            .rev()
            .find(|&region| self.cursor_contains(region, x, y))?;
        let region = &self.cursors[region];
        // A disabled control does not invite a click.
        let disabled = region
            .above
            .checked_sub(1)
            .is_some_and(|index| !self.is_enabled(index) && self.items[index].rect == region.rect);
        if disabled {
            return None;
        }
        let covered = (region.above..self.items.len()).any(|index| {
            !matches!(
                self.items[index].kind,
                Kind::Text(_)
                    | Kind::Icon(..)
                    | Kind::Image(_)
                    | Kind::Progress(_)
                    | Kind::IndeterminateProgress
            ) && self.item_contains(index, x, y)
        });
        (!covered).then_some(region.cursor)
    }
}

#[test]
fn later_controls_cover_a_region_and_decorations_do_not() {
    use crate::{Action, Button, Fill, Style};
    let mut ui = Ui::default();
    ui.native_surface([0, 0, 400, 300], "screen");
    ui.cursor([0, 0, 400, 300], Cursor::Hidden);
    assert_eq!(ui.cursor_at(10, 10), Some(Cursor::Hidden));
    assert_eq!(ui.cursor_at(400, 10), None);
    ui.panel([20, 20, 100, 40], Fill::Card, 8);
    ui.button([30, 30, 60, 20], "Go", Action::none(), Button::Normal);
    ui.text([200, 200, 60, 20], "Label", Style::Body);
    assert_eq!(ui.cursor_at(25, 25), None);
    assert_eq!(ui.cursor_at(35, 35), None);
    assert_eq!(ui.cursor_at(210, 210), Some(Cursor::Hidden));
    ui.cursor([30, 30, 60, 20], Cursor::Pointer);
    assert_eq!(ui.cursor_at(35, 35), Some(Cursor::Pointer));
    assert_eq!(ui.cursor_at(25, 25), None);
}

#[test]
fn a_layout_control_takes_its_own_shape() {
    let mut ui = Ui::default();
    ui.flow().children(|col| {
        col.button("Open").cursor(Cursor::Pointer);
    });
    let [x, y, ..] = ui.items[0].rect;
    assert_eq!(ui.cursor_at(x, y), Some(Cursor::Pointer));
}
