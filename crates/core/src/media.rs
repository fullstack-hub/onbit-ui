//! PPM raster images, simple SVG geometry, and timed image sequences.
//! Rendering samples a thumbnail at a fixed resolution and coalesces equal pixels.

use crate::{Fill, Ui};
use std::{collections::BTreeMap, time::Duration};

const MAX_PIXELS: usize = 1_048_576;
const THUMB_WIDTH: usize = 48;
const THUMB_HEIGHT: usize = 36;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaError {
    Format,
    Unsupported,
    Dimensions,
    Truncated,
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Format => "파일 형식을 확인합니다.",
            Self::Unsupported => "지원하지 않는 이미지 기능이 포함되어 있습니다.",
            Self::Dimensions => "지원하는 이미지 크기를 확인합니다.",
            Self::Truncated => "이미지 데이터가 부족합니다.",
        })
    }
}

impl std::error::Error for MediaError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raster {
    width: usize,
    height: usize,
    pixels: Vec<u32>,
}

impl Raster {
    pub fn from_rgb(width: usize, height: usize, pixels: Vec<u32>) -> Result<Self, MediaError> {
        let count = pixel_count(width, height)?;
        if count != pixels.len() || pixels.iter().any(|&pixel| pixel > 0xff_ffff) {
            return Err(MediaError::Format);
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    pub fn pixel(&self, x: usize, y: usize) -> Option<u32> {
        (x < self.width && y < self.height).then(|| self.pixels[y * self.width + x])
    }

    /// Read an exact, single P3 or P6 PPM image with 8-bit samples.
    pub fn from_ppm(bytes: &[u8]) -> Result<Self, MediaError> {
        let mut cursor = TokenReader(bytes);
        let magic = cursor.next()?;
        if !matches!(magic, b"P3" | b"P6") {
            return Err(MediaError::Unsupported);
        }
        let width = decimal(cursor.next()?)?;
        let height = decimal(cursor.next()?)?;
        let count = pixel_count(width, height)?;
        let max = decimal(cursor.next()?)?;
        if !(1..=255).contains(&max) {
            return Err(MediaError::Unsupported);
        }
        let channel = |v| {
            if v > max {
                Err(MediaError::Format)
            } else {
                Ok(((v * 255 + max / 2) / max) as u32)
            }
        };
        let mut pixels = Vec::with_capacity(count);
        if magic == b"P6" {
            // Skip just the separator. Binary samples can themselves equal spaces,
            // newlines, or '#'.
            let binary = match cursor.0 {
                [b'\r', b'\n', rest @ ..] if rest.len() == count * 3 => rest,
                [b, rest @ ..] if b.is_ascii_whitespace() => rest,
                _ => return Err(MediaError::Format),
            };
            if binary.len() < count * 3 {
                return Err(MediaError::Truncated);
            }
            if binary.len() != count * 3 {
                return Err(MediaError::Format);
            }
            for rgb in binary.as_chunks::<3>().0 {
                pixels.push(
                    (channel(usize::from(rgb[0]))? << 16)
                        | (channel(usize::from(rgb[1]))? << 8)
                        | channel(usize::from(rgb[2]))?,
                );
            }
        } else {
            for _ in 0..count {
                let r = channel(decimal(cursor.next()?)?)?;
                let g = channel(decimal(cursor.next()?)?)?;
                let b = channel(decimal(cursor.next()?)?)?;
                pixels.push((r << 16) | (g << 8) | b);
            }
            cursor.skip();
            if !cursor.0.is_empty() {
                return Err(MediaError::Format);
            }
        }
        Self::from_rgb(width, height, pixels)
    }
}

fn pixel_count(w: usize, h: usize) -> Result<usize, MediaError> {
    w.checked_mul(h)
        .filter(|n| (1..=MAX_PIXELS).contains(n))
        .ok_or(MediaError::Dimensions)
}

fn decimal(v: &[u8]) -> Result<usize, MediaError> {
    if v.iter().any(|b| !b.is_ascii_digit()) {
        return Err(MediaError::Format);
    }
    std::str::from_utf8(v)
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or(MediaError::Format)
}

struct TokenReader<'a>(&'a [u8]);

impl<'a> TokenReader<'a> {
    fn skip(&mut self) {
        loop {
            let leading = self
                .0
                .iter()
                .take_while(|b| b.is_ascii_whitespace())
                .count();
            self.0 = &self.0[leading..];
            if self.0.first() != Some(&b'#') {
                break;
            }
            let comment = self
                .0
                .iter()
                .position(|&b| b == b'\n')
                .unwrap_or(self.0.len());
            self.0 = &self.0[comment..];
        }
    }

    fn next(&mut self) -> Result<&'a [u8], MediaError> {
        self.skip();
        let end = self
            .0
            .iter()
            .position(|&b| b.is_ascii_whitespace() || b == b'#')
            .unwrap_or(self.0.len());
        let (token, rest) = self.0.split_at(end);
        self.0 = rest;
        if token.is_empty() {
            Err(MediaError::Truncated)
        } else {
            Ok(token)
        }
    }
}

/// Renderer for a validated image or vector scene. The thumbnail's longest edge
/// is limited and the image fits inside the rectangle without changing aspect ratio.
fn thumbnail(
    ui: &mut Ui,
    [x, y, w, h]: [i32; 4],
    width: f64,
    height: f64,
    mut sample: impl FnMut(f64, f64) -> Option<u32>,
) {
    if w <= 0 || h <= 0 {
        return;
    }
    let viewport_scale = (f64::from(w) / width).min(f64::from(h) / height);
    let pw = (width * viewport_scale).round() as i32;
    let ph = (height * viewport_scale).round() as i32;
    if pw <= 0 || ph <= 0 {
        return;
    }
    let sample_scale = (THUMB_WIDTH as f64 / width)
        .min(THUMB_HEIGHT as f64 / height)
        .min(1.0);
    let columns = ((width * sample_scale).round() as usize).clamp(1, THUMB_WIDTH);
    let rows = ((height * sample_scale).round() as usize).clamp(1, THUMB_HEIGHT);
    let ox = x + (w - pw) / 2;
    let oy = y + (h - ph) / 2;
    let xx = |i| (i as i64 * i64::from(pw) / columns as i64) as i32;
    let yy = |i| (i as i64 * i64::from(ph) / rows as i64) as i32;
    let mut runs = BTreeMap::new();
    let mut scan = vec![None; columns];
    let mut paint = |(start, finish, color), top, bottom| {
        let extent = [
            ox + xx(start),
            oy + yy(top),
            xx(finish) - xx(start),
            yy(bottom) - yy(top),
        ];
        if extent[2] > 0 && extent[3] > 0 {
            ui.panel(extent, Fill::Rgb(color), 0);
        }
    };
    for row in 0..rows {
        for (column, pixel) in scan.iter_mut().enumerate() {
            *pixel = sample(
                (column as f64 + 0.5) * width / columns as f64,
                (row as f64 + 0.5) * height / rows as f64,
            );
        }
        let mut continued = BTreeMap::new();
        let mut start = 0;
        while start < columns {
            let color = scan[start];
            let finish = (start + 1..columns)
                .find(|&i| scan[i] != color)
                .unwrap_or(columns);
            if let Some(color) = color {
                let key = (start, finish, color);
                continued.insert(key, runs.remove(&key).unwrap_or(row));
            }
            start = finish;
        }
        for (key, top) in runs {
            paint(key, top, row);
        }
        runs = continued;
    }
    for (key, top) in runs {
        paint(key, top, rows);
    }
}

impl Ui {
    pub fn raster_image(&mut self, rect: [i32; 4], image: &Raster) {
        thumbnail(
            self,
            rect,
            image.width as f64,
            image.height as f64,
            |x, y| image.pixel(x as usize, y as usize),
        );
    }

    pub fn vector_image(&mut self, rect: [i32; 4], image: &VectorImage) {
        let [ox, oy, w, h] = image.view_box;
        thumbnail(self, rect, w, h, |x, y| {
            image
                .shapes
                .iter()
                .rev()
                .find_map(|shape| shape.sample(ox + x, oy + y))
        });
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VectorImage {
    view_box: [f64; 4],
    shapes: Vec<VectorShape>,
}

#[derive(Clone, Debug, PartialEq)]
enum VectorShape {
    Rect([f64; 4], u32),
    Ellipse([f64; 4], u32),
    Line([f64; 4], f64, u32),
}

impl VectorShape {
    fn sample(&self, x: f64, y: f64) -> Option<u32> {
        match *self {
            Self::Rect([a, b, w, h], color) => {
                (x >= a && x < a + w && y >= b && y < b + h).then_some(color)
            }
            Self::Ellipse([a, b, rx, ry], color) => {
                (((x - a) / rx).powi(2) + ((y - b) / ry).powi(2) <= 1.0).then_some(color)
            }
            Self::Line([x1, y1, x2, y2], thickness, color) => {
                let dx = x2 - x1;
                let dy = y2 - y1;
                let length = dx * dx + dy * dy;
                let t = if length > 0.0 {
                    ((x - x1) * dx + (y - y1) * dy) / length
                } else {
                    0.0
                };
                let t = t.clamp(0.0, 1.0);
                ((x - x1 - t * dx).hypot(y - y1 - t * dy) <= thickness / 2.0).then_some(color)
            }
        }
    }
}

impl VectorImage {
    /// Supports one <svg> root and flat, self-closing <rect>, <circle>,
    /// <ellipse>, and <line> elements. Paint is opaque and external content,
    /// CSS, transforms, paths, embedded text, and scripts are unsupported.
    pub fn from_svg(source: &str) -> Result<Self, MediaError> {
        if source.len() > 65_536 {
            return Err(MediaError::Dimensions);
        }
        let source = source
            .trim()
            .strip_prefix("<svg ")
            .ok_or(MediaError::Format)?;
        let (root, body) = source.split_once('>').ok_or(MediaError::Format)?;
        let body = body
            .strip_suffix("</svg>")
            .ok_or(MediaError::Format)?
            .trim();
        let attrs = read_attrs(root)?;
        check_attrs(&attrs, &["xmlns", "viewBox", "width", "height"])?;
        let view_box = if let Some(value) = attrs.get("viewBox") {
            let four = value
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .map(finite)
                .collect::<Result<Vec<_>, _>>()?;
            four.try_into().map_err(|_| MediaError::Format)?
        } else {
            [
                0.,
                0.,
                number(&attrs, "width", 0.)?,
                number(&attrs, "height", 0.)?,
            ]
        };
        if view_box[2] <= 0.0 || view_box[3] <= 0.0 {
            return Err(MediaError::Dimensions);
        }
        let mut shapes = Vec::new();
        let mut remaining = body;
        while !remaining.is_empty() {
            if shapes.len() >= 128 {
                return Err(MediaError::Dimensions);
            }
            let (tag, rest) = remaining
                .strip_prefix('<')
                .ok_or(MediaError::Format)?
                .split_once("/>")
                .ok_or(MediaError::Unsupported)?;
            let (element, attr) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
            let a = read_attrs(attr)?;
            let n = |k| number(&a, k, 0.);
            let fill = || color(a.get("fill").copied().unwrap_or("black"));
            let shape = match element {
                "rect" => {
                    check_attrs(&a, &["x", "y", "width", "height", "fill"])?;
                    let (width, height) = (n("width")?, n("height")?);
                    if width <= 0.0 || height <= 0.0 {
                        return Err(MediaError::Dimensions);
                    }
                    VectorShape::Rect([n("x")?, n("y")?, width, height], fill()?)
                }
                "circle" | "ellipse" => {
                    let (rx, ry) = if element == "circle" {
                        check_attrs(&a, &["cx", "cy", "r", "fill"])?;
                        let r = n("r")?;
                        (r, r)
                    } else {
                        check_attrs(&a, &["cx", "cy", "rx", "ry", "fill"])?;
                        (n("rx")?, n("ry")?)
                    };
                    if rx <= 0.0 || ry <= 0.0 {
                        return Err(MediaError::Dimensions);
                    }
                    VectorShape::Ellipse([n("cx")?, n("cy")?, rx, ry], fill()?)
                }
                "line" => {
                    check_attrs(&a, &["x1", "y1", "x2", "y2", "stroke", "stroke-width"])?;
                    let width = number(&a, "stroke-width", 1.)?;
                    if width <= 0.0 {
                        return Err(MediaError::Dimensions);
                    }
                    VectorShape::Line(
                        [n("x1")?, n("y1")?, n("x2")?, n("y2")?],
                        width,
                        color(a.get("stroke").ok_or(MediaError::Unsupported)?)?,
                    )
                }
                _ => return Err(MediaError::Unsupported),
            };
            shapes.push(shape);
            remaining = rest.trim_start();
        }
        Ok(Self { view_box, shapes })
    }
}

fn read_attrs(mut input: &str) -> Result<BTreeMap<&str, &str>, MediaError> {
    let mut attrs = BTreeMap::new();
    loop {
        input = input.trim_start();
        if input.is_empty() {
            return Ok(attrs);
        }
        let (key, rest) = input.split_once('=').ok_or(MediaError::Format)?;
        let rest = rest.trim_start();
        let quote = rest
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))
            .ok_or(MediaError::Format)?;
        let (value, tail) = rest[1..].split_once(quote).ok_or(MediaError::Format)?;
        if value.contains(['<', '>', '&']) || attrs.insert(key.trim_end(), value).is_some() {
            return Err(MediaError::Format);
        }
        input = tail;
    }
}

fn check_attrs(attrs: &BTreeMap<&str, &str>, allowed: &[&str]) -> Result<(), MediaError> {
    if attrs.keys().all(|k| allowed.contains(k)) {
        Ok(())
    } else {
        Err(MediaError::Unsupported)
    }
}

fn finite(s: &str) -> Result<f64, MediaError> {
    s.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1_048_576.)
        .ok_or(MediaError::Format)
}

fn number(attrs: &BTreeMap<&str, &str>, key: &str, fallback: f64) -> Result<f64, MediaError> {
    attrs.get(key).map_or(Ok(fallback), |v| finite(v))
}

fn color(s: &str) -> Result<u32, MediaError> {
    match s {
        "black" => Ok(0),
        "white" => Ok(0xff_ffff),
        _ => {
            let hex = s.strip_prefix('#').ok_or(MediaError::Unsupported)?;
            if hex.len() != 6 || hex.as_bytes().iter().any(|b| !b.is_ascii_hexdigit()) {
                return Err(MediaError::Unsupported);
            }
            u32::from_str_radix(hex, 16).map_err(|_| MediaError::Format)
        }
    }
}

/// A timed sequence of equally sized raster frames supplied by a caller.
pub struct FrameSequence {
    frames: Vec<Raster>,
    frame_duration: Duration,
}

impl FrameSequence {
    pub fn new(frames: Vec<Raster>, frame_duration: Duration) -> Result<Self, MediaError> {
        let first = frames.first().ok_or(MediaError::Truncated)?;
        if frame_duration.is_zero() || frames.iter().any(|f| f.dimensions() != first.dimensions()) {
            return Err(MediaError::Dimensions);
        }
        Ok(Self {
            frames,
            frame_duration,
        })
    }

    pub fn count(&self) -> usize {
        self.frames.len()
    }

    pub fn frame(&self, index: usize) -> Option<&Raster> {
        self.frames.get(index)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Playback {
    index: usize,
    remaining: Duration,
    playing: bool,
}

impl Playback {
    pub fn position(self) -> usize {
        self.index
    }

    pub fn playing(self) -> bool {
        self.playing
    }

    pub fn seek(&mut self, clip: &FrameSequence, index: usize) {
        self.index = index.min(clip.count() - 1);
        self.remaining = Duration::ZERO;
    }

    pub fn start(&mut self, clip: &FrameSequence) {
        if self.index >= clip.count() - 1 {
            self.seek(clip, 0);
        }
        self.playing = true;
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn advance(&mut self, clip: &FrameSequence, elapsed: Duration) -> bool {
        if !self.playing {
            return false;
        }
        let old = *self;
        let period = clip.frame_duration.as_nanos();
        let time = self.remaining.saturating_add(elapsed).as_nanos();
        let step = usize::try_from(time / period).unwrap_or(usize::MAX);
        self.index = self.index.saturating_add(step).min(clip.count() - 1);
        if self.index == clip.count() - 1 {
            self.pause();
            self.remaining = Duration::ZERO;
        } else {
            let nanos = time % period;
            self.remaining = Duration::new(
                (nanos / 1_000_000_000) as u64,
                (nanos % 1_000_000_000) as u32,
            );
        }
        self.index != old.index || self.playing != old.playing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppm_readers_handle_real_binary_and_text_samples() {
        let binary = Raster::from_ppm(b"P6\n# c\n2 1\n255\n\x20\x0a\x23\xff\x00\x7f").unwrap();
        assert_eq!(binary.pixel(0, 0), Some(0x20_0a_23));
        assert_eq!(binary.pixel(1, 0), Some(0xff_00_7f));
        let text = Raster::from_ppm(b"P3\n2 1\n10\n0 5 10\n10 0 0\n# trailing comment").unwrap();
        assert_eq!(text.pixel(0, 0), Some(0x00_80_ff));
        assert_eq!(text.pixel(0, 1), None);
        assert_eq!(
            Raster::from_ppm(b"P6 2 1 255\n\x00"),
            Err(MediaError::Truncated)
        );
        assert_eq!(
            Raster::from_ppm(b"P3 20000 20000 255\n"),
            Err(MediaError::Dimensions)
        );
    }

    #[test]
    fn svg_layers_and_letterbox_render_without_overflow() {
        let svg = VectorImage::from_svg(r##"<svg viewBox="0 0 10 20"><rect width="10" height="20" fill="#2244ff"/><circle cx="5" cy="10" r="3" fill="white"/></svg>"##).unwrap();
        let mut ui = Ui::default();
        ui.vector_image([0, 0, 200, 200], &svg);
        assert!(
            ui.items
                .iter()
                .all(|i| i.rect[0] >= 50 && i.rect[0] + i.rect[2] <= 150)
        );
        assert!(
            ui.items
                .iter()
                .any(|i| i.kind == crate::Kind::Box(Fill::Rgb(0xff_ffff), 0))
        );
        assert!(VectorImage::from_svg("<svg width='10' height='10'><script/></svg>").is_err());
        assert!(VectorImage::from_svg("<svg width='NaN' height='10'/>").is_err());
        let image = Raster::from_rgb(1024, 1024, vec![0x33_66_99; 1_048_576]).unwrap();
        let mut ui = Ui::default();
        ui.raster_image([0, 0, 840, 600], &image);
        assert_eq!(ui.items.len(), 1);
        assert_eq!(ui.items[0].rect, [120, 0, 600, 600]);
    }

    #[test]
    fn clip_playback_keeps_remaining_time_and_stops_at_end() {
        let image = Raster::from_rgb(1, 1, vec![0]).unwrap();
        let clip = FrameSequence::new(vec![image; 4], Duration::from_millis(100)).unwrap();
        let mut play = Playback::default();
        play.start(&clip);
        assert!(!play.advance(&clip, Duration::from_millis(80)));
        assert!(play.advance(&clip, Duration::from_millis(30)));
        assert_eq!(play.position(), 1);
        play.pause();
        assert!(!play.advance(&clip, Duration::from_secs(60)));
        play.start(&clip);
        assert!(play.advance(&clip, Duration::from_millis(95)));
        assert_eq!(play.position(), 2);
        assert!(play.advance(&clip, Duration::from_millis(100)));
        assert_eq!(play.position(), 3);
        assert!(!play.playing());
        play.start(&clip);
        assert_eq!(play.position(), 0);
    }
}
