//! Linear gradient fills. Angles and stops follow CSS `linear-gradient`.

/// Colors a gradient can hold.
pub const MAX_STOPS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ColorStop {
    // Position from 0 to 10000.
    at: u16,
    rgb: u32,
    alpha: u8,
}
impl ColorStop {
    /// Position along the gradient from 0 to 1.
    pub fn position(self) -> f64 {
        f64::from(self.at) / 10000.
    }
    pub fn rgb(self) -> u32 {
        self.rgb
    }
    pub fn alpha(self) -> f64 {
        f64::from(self.alpha) / 255.
    }
}

/// A linear gradient for [`Fill::Gradient`](crate::Fill::Gradient).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Gradient {
    angle: u16,
    count: u8,
    stops: [ColorStop; MAX_STOPS],
}
impl Gradient {
    /// Degrees clockwise from upward: 90 runs left to right, 180 top to bottom.
    pub fn new(degrees: i32) -> Self {
        Self {
            angle: degrees.rem_euclid(360) as u16,
            count: 0,
            stops: [ColorStop::default(); MAX_STOPS],
        }
    }
    /// Add an opaque `0xRRGGBB` color at a position from 0 to 1.
    pub fn stop(self, at: f64, rgb: u32) -> Self {
        self.stop_alpha(at, rgb, 1.)
    }
    /// Add a color with an opacity from 0 to 1. Stops are kept in position
    /// order. Those beyond [`MAX_STOPS`] are ignored.
    pub fn stop_alpha(mut self, at: f64, rgb: u32, alpha: f64) -> Self {
        let count = usize::from(self.count);
        if count < MAX_STOPS {
            let unit = |v: f64| if v.is_nan() { 0. } else { v.clamp(0., 1.) };
            let stop = ColorStop {
                at: (unit(at) * 10000.).round() as u16,
                rgb: rgb & 0xffffff,
                alpha: (unit(alpha) * 255.).round() as u8,
            };
            let index = self.stops[..count].partition_point(|s| s.at <= stop.at);
            self.stops.copy_within(index..count, index + 1);
            self.stops[index] = stop;
            self.count += 1;
        }
        self
    }
    pub fn angle(&self) -> i32 {
        i32::from(self.angle)
    }
    pub fn stops(&self) -> &[ColorStop] {
        &self.stops[..usize::from(self.count)]
    }
    pub fn opaque(&self) -> bool {
        self.count > 0 && self.stops().iter().all(|s| s.alpha == 255)
    }

    /// Premultiplied RGBA from 0 to 255 at a position along the gradient.
    fn sample(&self, t: f64) -> [f64; 4] {
        let color = |s: ColorStop| {
            let a = f64::from(s.alpha);
            let channel = |shift: u32| f64::from((s.rgb >> shift) & 255) * a / 255.;
            [channel(16), channel(8), channel(0), a]
        };
        let stops = self.stops();
        let next = stops.partition_point(|s| s.position() <= t);
        match (next.checked_sub(1).map(|i| stops[i]), stops.get(next)) {
            (Some(before), Some(&after)) => {
                let part = (t - before.position()) / (after.position() - before.position());
                let (a, b) = (color(before), color(after));
                std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
            }
            (Some(only), None) => color(only),
            (None, Some(&only)) => color(only),
            (None, None) => [0.; 4],
        }
    }

    // The direction in pixels, with y down, and the CSS gradient line length.
    fn direction(&self, width: f64, height: f64) -> (f64, f64, f64) {
        let angle = f64::from(self.angle).to_radians();
        let (x, y) = (angle.sin(), -angle.cos());
        (x, y, (width * x).abs() + (height * y).abs())
    }

    /// Start and end points in the unit square, with y down, for renderers that
    /// stretch a unit gradient over the box. Bands stay perpendicular to the
    /// angle in pixels, as in CSS.
    pub fn unit_line(&self, width: f64, height: f64) -> [[f64; 2]; 2] {
        let (width, height) = (width.max(1.), height.max(1.));
        let (x, y, length) = self.direction(width, height);
        // Position is a * u + b * v plus a constant in unit coordinates.
        let (a, b) = (width * x / length, height * y / length);
        let scale = 0.5 / (a * a + b * b);
        [
            [0.5 - a * scale, 0.5 - b * scale],
            [0.5 + a * scale, 0.5 + b * scale],
        ]
    }

    /// The CSS form of this gradient.
    pub fn css(&self) -> String {
        let color = |s: &ColorStop| {
            format!(
                "rgba({},{},{},{:.3})",
                (s.rgb >> 16) & 255,
                (s.rgb >> 8) & 255,
                s.rgb & 255,
                s.alpha()
            )
        };
        let mut stops: Vec<_> = self
            .stops()
            .iter()
            .map(|s| format!("{} {:.2}%", color(s), s.position() * 100.))
            .collect();
        // CSS needs two stops.
        match self.stops() {
            [] => stops = vec!["transparent 0%".into(), "transparent 100%".into()],
            [only] => {
                stops = vec![
                    format!("{} 0%", color(only)),
                    format!("{} 100%", color(only)),
                ]
            }
            _ => {}
        }
        format!("linear-gradient({}deg, {})", self.angle, stops.join(", "))
    }

    /// Straight alpha RGBA pixels of a box with anti-aliased rounded corners.
    pub fn rasterize(&self, width: usize, height: usize, radius: usize) -> Vec<u8> {
        const STEPS: usize = 1024;
        let table: Vec<[f64; 4]> = (0..=STEPS)
            .map(|i| self.sample(i as f64 / STEPS as f64))
            .collect();
        let (w, h) = (width as f64, height as f64);
        let (dx, dy, length) = self.direction(w, h);
        let length = length.max(1.);
        let radius = (radius as f64).min(w / 2.).min(h / 2.);
        let mut pixels = Vec::with_capacity(width * height * 4);
        for row in 0..height {
            let y = row as f64 + 0.5;
            let cy = (radius - y).max(y - (h - radius)).max(0.);
            for column in 0..width {
                let x = column as f64 + 0.5;
                let t = ((x - w / 2.) * dx + (y - h / 2.) * dy) / length + 0.5;
                let [r, g, b, a] = table[(t.clamp(0., 1.) * STEPS as f64).round() as usize];
                let cx = (radius - x).max(x - (w - radius)).max(0.);
                let coverage = if cx > 0. && cy > 0. {
                    (radius - cx.hypot(cy) + 0.5).clamp(0., 1.)
                } else {
                    1.
                };
                let straight = |c: f64| {
                    if a > 0. {
                        (c * 255. / a).round() as u8
                    } else {
                        0
                    }
                };
                pixels.extend([
                    straight(r),
                    straight(g),
                    straight(b),
                    (a * coverage).round() as u8,
                ]);
            }
        }
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(data: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
        data[(y * width + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn stops_are_ordered_clamped_and_bounded() {
        let mut g = Gradient::new(-90)
            .stop(2., 0xff0000ff)
            .stop_alpha(-1., 0x00ff00, 7.)
            .stop(0.5, 1);
        assert_eq!(g.angle(), 270);
        let positions: Vec<_> = g.stops().iter().map(|s| s.position()).collect();
        assert_eq!(positions, [0., 0.5, 1.]);
        assert_eq!(g.stops()[2].rgb(), 0x0000ff);
        assert!(g.opaque());
        for _ in 0..12 {
            g = g.stop_alpha(0.2, 0, 0.);
        }
        assert_eq!(g.stops().len(), MAX_STOPS);
        assert!(!g.opaque());
    }

    #[test]
    fn rasterizes_direction_stops_opacity_and_corners() {
        let g = Gradient::new(90).stop(0.25, 0xff0000).stop(0.75, 0x0000ff);
        let data = g.rasterize(100, 40, 10);
        assert_eq!(data.len(), 16000);
        assert_eq!(pixel(&data, 100, 10, 20), [255, 0, 0, 255]);
        assert_eq!(pixel(&data, 100, 90, 20), [0, 0, 255, 255]);
        let middle = pixel(&data, 100, 50, 20);
        assert!(middle[0].abs_diff(middle[2]) < 8 && middle[3] == 255);
        assert_eq!(pixel(&data, 100, 0, 0)[3], 0);
        assert_eq!(pixel(&data, 100, 50, 0)[3], 255);
        // Transparency does not darken the visible color.
        let fade = Gradient::new(180)
            .stop(0., 0xffffff)
            .stop_alpha(1., 0x000000, 0.)
            .rasterize(1, 100, 0);
        let [r, _, _, a] = pixel(&fade, 1, 0, 50);
        assert!(r == 255 && a.abs_diff(127) < 3);
    }

    #[test]
    fn unit_line_keeps_css_angles_in_any_box() {
        let close = |a: [[f64; 2]; 2], b: [[f64; 2]; 2]| {
            for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
                assert!((a - b).abs() < 1e-9, "{a} {b}");
            }
        };
        let g = |angle| Gradient::new(angle);
        close(g(90).unit_line(300., 100.), [[0., 0.5], [1., 0.5]]);
        close(g(180).unit_line(300., 100.), [[0.5, 0.], [0.5, 1.]]);
        // At 45 degrees CSS reaches the two opposite corners exactly.
        let [start, end] = g(45).unit_line(300., 100.);
        let at = |u: f64, v: f64| {
            let (x, y) = (end[0] - start[0], end[1] - start[1]);
            ((u - start[0]) * x + (v - start[1]) * y) / (x * x + y * y)
        };
        assert!(at(0., 1.).abs() < 1e-9 && (at(1., 0.) - 1.).abs() < 1e-9);
    }

    #[test]
    fn writes_css() {
        let g = Gradient::new(135)
            .stop(0., 0x102030)
            .stop_alpha(1., 0xffffff, 0.);
        assert_eq!(
            g.css(),
            "linear-gradient(135deg, rgba(16,32,48,1.000) 0.00%, rgba(255,255,255,0.000) 100.00%)"
        );
        assert!(Gradient::new(0).stop(0.5, 0).css().contains(" 100%"));
    }
}
