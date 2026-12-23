//! Pointer shapes over parts of a view.
use crate::{Kind, Ui, media::Raster};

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
    VerticalText,
    Move,
    Copy,
    Alias,
    ContextMenu,
    Help,
    Wait,
    Progress,
    NoDrop,
    ResizeUp,
    ResizeDown,
    ResizeLeft,
    ResizeRight,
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

/// A pointer bitmap with an explicit logical size and a click point measured
/// from its top left. A high density bitmap keeps the same logical hotspot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CursorImage {
    raster: Raster,
    size: [u32; 2],
    hotspot: [u32; 2],
}

impl CursorImage {
    /// Accept an undistorted bitmap up to 512 pixels on each side and a
    /// logical size up to 256. The hotspot must be inside the logical image.
    pub fn new(raster: Raster, size: [u32; 2], hotspot: [u32; 2]) -> Option<Self> {
        let (w, h) = raster.dimensions();
        if w > 512
            || h > 512
            || size.iter().any(|n| !(1..=256).contains(n))
            || w * size[1] as usize != h * size[0] as usize
            || hotspot[0] >= size[0]
            || hotspot[1] >= size[1]
        {
            return None;
        }
        Some(Self {
            raster,
            size,
            hotspot,
        })
    }

    pub fn raster(&self) -> &Raster {
        &self.raster
    }
    pub fn size(&self) -> [u32; 2] {
        self.size
    }
    pub fn hotspot(&self) -> [u32; 2] {
        self.hotspot
    }

    /// Physical size and hotspot for a display scale. Never round a hotspot
    /// at the bottom or right edge outside the destination image.
    pub fn scaled(&self, scale: f64) -> Option<([u32; 2], [u32; 2])> {
        if !scale.is_finite() || scale <= 0. {
            return None;
        }
        let physical = |value| (f64::from(value) * scale).round() as u32;
        let size = self.size.map(physical);
        if size.iter().any(|n| !(1..=512).contains(n)) {
            return None;
        }
        let hotspot = std::array::from_fn(|i| physical(self.hotspot[i]).min(size[i] - 1));
        Some((size, hotspot))
    }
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

    /// Use a native image cursor while the pointer is over this region. If
    /// the system cannot create it, show the named fallback instead.
    pub fn image_cursor(&mut self, rect: [i32; 4], image: CursorImage, fallback: Cursor) {
        let index = self.cursors.len();
        self.cursor(rect, fallback);
        self.cursor_images.insert(index, image);
    }

    /// The system shape or image fallback at a point in logical coordinates.
    pub fn cursor_at(&self, x: i32, y: i32) -> Option<Cursor> {
        self.cursor_with_image_at(x, y).map(|(cursor, _)| cursor)
    }

    /// The topmost cursor region, including its optional image.
    pub fn cursor_with_image_at(&self, x: i32, y: i32) -> Option<(Cursor, Option<&CursorImage>)> {
        let index = (0..self.cursors.len())
            .rev()
            .find(|&region| self.cursor_contains(region, x, y))?;
        let region = &self.cursors[index];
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
        (!covered).then(|| (region.cursor, self.cursor_images.get(&index)))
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

#[cfg(test)]
mod image_tests {
    use super::*;
    use crate::media::Raster;
    fn source() -> Raster {
        Raster::from_rgba(32, 24, vec![200; 32 * 24 * 4]).unwrap()
    }
    #[test]
    fn a_logical_hotspot_tracks_its_scaled_image_and_cannot_leave_the_bitmap() {
        let image = CursorImage::new(source(), [16, 12], [15, 11]).unwrap();
        assert_eq!(image.raster().dimensions(), (32, 24));
        assert_eq!(image.size(), [16, 12]);
        assert_eq!(image.hotspot(), [15, 11]);
        assert_eq!(image.scaled(1.5), Some(([24, 18], [23, 17])));
        assert_eq!(image.scaled(0.5), Some(([8, 6], [7, 5])));
        for scale in [0., -1., f64::NAN, f64::INFINITY, 100.] {
            assert!(image.scaled(scale).is_none());
        }
        for (size, hotspot) in [
            ([0, 0], [0, 0]),
            ([16, 12], [16, 0]),
            ([16, 12], [0, 12]),
            ([16, 11], [0, 0]),
            ([u32::MAX, 12], [0, 0]),
        ] {
            assert!(CursorImage::new(source(), size, hotspot).is_none());
        }
    }
    #[test]
    fn disabled_controls_and_scroll_clipping_apply_to_custom_images() {
        let mut ui = Ui::default();
        let image = CursorImage::new(source(), [16, 12], [7, 3]).unwrap();
        ui.enabled(false, |ui| {
            let rect = [10, 10, 80, 20];
            ui.button(
                rect,
                "Disabled",
                crate::Action::none(),
                crate::Button::Normal,
            );
            ui.image_cursor(rect, image.clone(), Cursor::Copy);
        });
        assert_eq!(ui.cursor_with_image_at(12, 12), None);
        ui.scroll_area(
            [20, 40, 200, 100],
            "list",
            crate::ScrollAxes::Vertical,
            [200, 500],
            |ui, [x, y, w, _]| {
                let rect = [x, y + 300, w, 30];
                ui.native_surface(rect, "screen");
                ui.image_cursor(rect, image.clone(), Cursor::Text);
            },
        );
        assert_eq!(ui.cursor_with_image_at(30, 345), None);
        ui.scrolls[0].offset = [0., 300.];
        assert_eq!(
            ui.cursor_with_image_at(30, 45),
            Some((Cursor::Text, Some(&image)))
        );
        assert_eq!(ui.cursor_with_image_at(30, 345), None);
    }
    #[test]
    fn image_and_named_fallback_share_hit_testing_and_z_order() {
        let mut ui = Ui::default();
        let image = CursorImage::new(source(), [16, 12], [7, 3]).unwrap();
        ui.native_surface([10, 10, 400, 300], "screen");
        ui.image_cursor([10, 10, 400, 300], image.clone(), Cursor::Text);
        assert_eq!(ui.cursor_at(10, 10), Some(Cursor::Text));
        assert_eq!(
            ui.cursor_with_image_at(10, 10),
            Some((Cursor::Text, Some(&image)))
        );
        assert_eq!(ui.cursor_with_image_at(410, 10), None);
        ui.cursor([10, 10, 20, 20], Cursor::Hidden);
        assert_eq!(
            ui.cursor_with_image_at(10, 10),
            Some((Cursor::Hidden, None))
        );
        ui.panel([40, 40, 30, 40], crate::Fill::Card, 2);
        assert_eq!(ui.cursor_with_image_at(40, 40), None);
        assert_eq!(
            ui.clone().cursor_with_image_at(75, 85),
            Some((Cursor::Text, Some(&image)))
        );
    }
}
