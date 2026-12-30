//! Parts an application draws itself: dashed borders, and the accessibility of
//! a progress indicator drawn with panels or on a surface.
use crate::{Action, Fill, Kind, Ui, media::Raster};

/// Pixels per logical point of the generated border images.
const SCALE: i32 = 2;
/// Longer sides are not drawn.
const LONGEST: i32 = 4096;

impl Raster {
    /// A dashed border or a tinted shape, which screen readers skip.
    #[doc(hidden)]
    pub fn is_decoration(&self) -> bool {
        #[cfg(any(feature = "svg", feature = "png"))]
        if let Some(p) = &self.placement {
            return p.decorative;
        }
        self.tint.is_some()
    }
}

impl Ui {
    /// A dashed border inside `rect`, drawn like a panel: it takes no input and
    /// screen readers have nothing to read. `width` is 1 to 8 points; dashes
    /// and gaps are three widths and at least 4 points. The corners of a
    /// rounded border are continuous arcs.
    pub fn dashed_border(&mut self, rect: [i32; 4], fill: Fill, radius: i32, width: i32) {
        let [x, y, w, h] = rect;
        let width = width.clamp(1, 8);
        if w < width * 2 || h < width * 2 || w > LONGEST || h > LONGEST {
            return;
        }
        let radius = if radius > 0 {
            radius.max(width).min(w.min(h) / 2)
        } else {
            0
        };
        // Square corners belong to the top and bottom sides.
        let (side, end) = if radius > 0 {
            (radius, radius)
        } else {
            (0, width)
        };
        for top in [y, y + h - width] {
            self.dashes([x + side, top, w - 2 * side, width], fill, width);
        }
        for left in [x, x + w - width] {
            self.dashes([left, y + end, width, h - 2 * end], fill, width);
        }
        if radius == 0 {
            return;
        }
        for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
            let size = radius * SCALE;
            let outer = f64::from(size);
            let inner = outer - f64::from(width * SCALE);
            let corner = [
                x + if right { w - radius } else { 0 },
                y + if bottom { h - radius } else { 0 },
                radius,
                radius,
            ];
            self.tinted(corner, fill, (size, size), |px, py| {
                // Distance from the center of the arc, mirrored per corner.
                let across = f64::from(if right { px } else { size - 1 - px }) + 0.5;
                let down = f64::from(if bottom { py } else { size - 1 - py }) + 0.5;
                let distance = across.hypot(down);
                (outer - distance + 0.5).clamp(0., 1.) * (distance - inner + 0.5).clamp(0., 1.)
            });
        }
    }

    /// One side, beginning and ending with a dash.
    fn dashes(&mut self, rect: [i32; 4], fill: Fill, width: i32) {
        let [_, _, w, h] = rect;
        if w <= 0 || h <= 0 {
            return;
        }
        let across = w >= h;
        let length = w.max(h) * SCALE;
        let dash = (3 * width).max(4) * SCALE;
        let count = ((length + dash + dash) / (2 * dash)).max(1);
        let step = if count > 1 {
            f64::from(length - dash) / f64::from(count - 1)
        } else {
            f64::from(length)
        };
        self.tinted(rect, fill, (w * SCALE, h * SCALE), |px, py| {
            let at = f64::from(if across { px } else { py }) + 0.5;
            f64::from(u8::from(count == 1 || at % step < f64::from(dash)))
        });
    }

    fn tinted(
        &mut self,
        rect: [i32; 4],
        fill: Fill,
        (w, h): (i32, i32),
        alpha: impl Fn(i32, i32) -> f64,
    ) {
        let [_, r, g, b] = fill.rgb().to_be_bytes();
        let pixels = (0..h)
            .flat_map(|py| (0..w).map(move |px| (px, py)))
            .flat_map(|(px, py)| [r, g, b, (alpha(px, py) * 255.).round() as u8])
            .collect();
        let Ok(mut raster) = Raster::from_rgba(w as usize, h as usize, pixels) else {
            return;
        };
        raster.tint = Some((fill, fill.rgb()));
        self.add(rect, "", Action::none(), Kind::Image(raster));
    }

    /// Tell screen readers about a progress indicator that the application
    /// draws itself in `rect`: a system progress bar with this name and value
    /// lies there without being seen. `None` is progress without a known
    /// fraction. Declare it before controls that overlap it, so that they stay
    /// above it.
    pub fn progress_accessibility(
        &mut self,
        rect: [i32; 4],
        label: impl Into<String>,
        fraction: Option<f64>,
    ) {
        self.opacity(0., |ui| {
            ui.progress_label(label, |ui| match fraction {
                Some(fraction) => ui.progress(rect, fraction),
                None => ui.indeterminate_progress(rect),
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{Fill, Kind, Theme, Ui};

    fn images(ui: &Ui) -> Vec<([i32; 4], &crate::media::Raster)> {
        ui.items
            .iter()
            .filter_map(|item| match &item.kind {
                Kind::Image(raster) => Some((item.rect, raster)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn sides_are_dashed_from_end_to_end_and_follow_the_theme() {
        let mut ui = Ui::default();
        ui.dashed_border([10, 20, 100, 60], Fill::Blue, 0, 1);
        assert!(images(&ui).iter().all(|(_, raster)| raster.is_decoration()));
        let drawn = images(&ui);
        let rects: Vec<_> = drawn.iter().map(|(rect, _)| *rect).collect();
        assert_eq!(
            rects,
            [
                [10, 20, 100, 1],
                [10, 79, 100, 1],
                [10, 21, 1, 58],
                [109, 21, 1, 58]
            ]
        );
        let top = drawn[0].1;
        assert_eq!(top.dimensions(), (200, 2));
        let alpha = |x: usize| top.rgba()[x * 4 + 3];
        assert_eq!((alpha(0), alpha(199)), (255, 255));
        assert!((0..200).any(|x| alpha(x) == 0));
        ui.apply_theme(Theme::Dark);
        assert_eq!(
            images(&ui)[0].1.pixel(0, 0),
            Some(Theme::Dark.fill(Fill::Blue))
        );
    }

    #[test]
    fn rounded_corners_are_arcs_and_small_areas_are_skipped() {
        let mut ui = Ui::default();
        ui.dashed_border([0, 0, 100, 60], Fill::Line, 12, 2);
        let drawn = images(&ui);
        assert_eq!(drawn.len(), 8);
        let (rect, corner) = drawn[4];
        assert_eq!(rect, [0, 0, 12, 12]);
        let alpha = |x: usize, y: usize| corner.rgba()[(y * 24 + x) * 4 + 3];
        assert_eq!((alpha(1, 23), alpha(23, 1), alpha(0, 0)), (255, 255, 0));
        assert_eq!(alpha(23, 23), 0);
        let count = ui.items.len();
        ui.dashed_border([0, 0, 3, 60], Fill::Line, 0, 2);
        ui.dashed_border([0, 0, 9000, 60], Fill::Line, 0, 1);
        assert_eq!(ui.items.len(), count);
    }

    #[test]
    fn drawn_progress_is_a_named_bar_that_is_not_seen() {
        let mut ui = Ui::default();
        ui.progress_accessibility([0, 0, 100, 8], "Upload", Some(0.4));
        ui.progress_accessibility([0, 10, 100, 8], "Connecting", None);
        assert_eq!(ui.items[0].kind, Kind::Progress(0.4));
        assert_eq!(ui.items[1].kind, Kind::IndeterminateProgress);
        assert_eq!(ui.accessible_name(0), "Upload");
        assert_eq!((ui.item_opacity(0), ui.item_opacity(1)), (0., 0.));
    }
}
