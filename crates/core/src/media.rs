//! Raster and vector images, and timed image sequences.

use crate::{Kind, Ui};
use image::{ImageDecoder, ImageFormat, ImageReader, Limits};
use std::{io::Cursor, sync::Arc, time::Duration};

const MAX_PIXELS: usize = 16_777_216;
const MAX_EDGE: u32 = 8192;
const MAX_ENCODED_BYTES: usize = 32 * 1024 * 1024;
const MAX_SVG_BYTES: usize = 2 * 1024 * 1024;
const MAX_VECTOR_EDGE: f32 = 1536.;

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

#[derive(Clone, Eq)]
pub struct Raster {
    width: usize,
    height: usize,
    pixels: Arc<[u8]>,
}

impl PartialEq for Raster {
    fn eq(&self, other: &Self) -> bool {
        self.dimensions() == other.dimensions()
            && (Arc::ptr_eq(&self.pixels, &other.pixels) || self.pixels == other.pixels)
    }
}

impl std::fmt::Debug for Raster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Raster")
            .field("dimensions", &self.dimensions())
            .finish_non_exhaustive()
    }
}

impl Raster {
    pub fn from_rgb(width: usize, height: usize, pixels: Vec<u32>) -> Result<Self, MediaError> {
        let count = pixel_count(width, height)?;
        if count != pixels.len() || pixels.iter().any(|&pixel| pixel > 0xff_ffff) {
            return Err(MediaError::Format);
        }
        Self::from_rgba(
            width,
            height,
            pixels
                .into_iter()
                .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, p as u8, 255])
                .collect(),
        )
    }

    pub fn from_rgba(width: usize, height: usize, pixels: Vec<u8>) -> Result<Self, MediaError> {
        if pixel_count(width, height)? * 4 != pixels.len() {
            return Err(MediaError::Format);
        }
        Ok(Self {
            width,
            height,
            pixels: pixels.into(),
        })
    }

    /// Decode PPM, PNG or JPEG, preserving PNG alpha and applying JPEG orientation metadata.
    pub fn decode(bytes: &[u8]) -> Result<Self, MediaError> {
        if bytes.len() > MAX_ENCODED_BYTES {
            return Err(MediaError::Dimensions);
        }
        if bytes.starts_with(b"P3") || bytes.starts_with(b"P6") {
            return Self::from_ppm(bytes);
        }
        let format = image::guess_format(bytes).map_err(|_| MediaError::Unsupported)?;
        if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg) {
            return Err(MediaError::Unsupported);
        }

        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_EDGE);
        limits.max_image_height = Some(MAX_EDGE);
        limits.max_alloc = Some((MAX_PIXELS * 8) as u64);
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(limits);
        let mut decoder = reader.into_decoder().map_err(image_error)?;
        let (w, h) = decoder.dimensions();
        pixel_count(w as usize, h as usize)?;
        let orientation = decoder.orientation().map_err(image_error)?;
        let mut image = image::DynamicImage::from_decoder(decoder).map_err(image_error)?;
        image.apply_orientation(orientation);
        let rgba = image.into_rgba8();
        let (w, h) = rgba.dimensions();
        Self::from_rgba(w as usize, h as usize, rgba.into_raw())
    }

    pub fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Unpremultiplied red, green, blue and alpha bytes, in top-to-bottom row order.
    pub fn rgba(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixel(&self, x: usize, y: usize) -> Option<u32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let start = (y * self.width + x) * 4;
        let rgb = &self.pixels[start..start + 3];
        Some(u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]))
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
    if w > MAX_EDGE as usize || h > MAX_EDGE as usize {
        return Err(MediaError::Dimensions);
    }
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

fn image_error(error: image::ImageError) -> MediaError {
    use image::ImageError;
    match error {
        ImageError::Limits(_) => MediaError::Dimensions,
        ImageError::Unsupported(_) => MediaError::Unsupported,
        ImageError::IoError(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
            MediaError::Truncated
        }
        _ => MediaError::Format,
    }
}

impl Ui {
    /// Draw one native image, fitting it inside the available rectangle.
    pub fn raster_image(&mut self, [x, y, w, h]: [i32; 4], image: &Raster) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (width, height) = (image.width as f64, image.height as f64);
        let scale = (f64::from(w) / width).min(f64::from(h) / height);
        let pw = ((width * scale).round() as i32).clamp(1, w);
        let ph = ((height * scale).round() as i32).clamp(1, h);
        self.add(
            [x + (w - pw) / 2, y + (h - ph) / 2, pw, ph],
            "",
            "",
            Kind::Image(image.clone()),
        );
    }

    pub fn vector_image(&mut self, rect: [i32; 4], image: &VectorImage) {
        self.raster_image(rect, &image.raster)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorImage {
    raster: Raster,
}

impl VectorImage {
    /// Rasterize self-contained SVG geometry at a resolution suitable for the native image.
    /// The renderer supports curves, groups, transform matrices, gradients and clip paths.
    /// External resources are never loaded. Text is shaped with the available system fonts.
    pub fn from_svg(source: &str) -> Result<Self, MediaError> {
        use resvg::{tiny_skia, usvg};
        if source.len() > MAX_SVG_BYTES {
            return Err(MediaError::Dimensions);
        }
        let mut options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, data, _| {
                    let reader = ImageReader::new(Cursor::new(&data[..]))
                        .with_guessed_format()
                        .ok()?;
                    let format = reader.format()?;
                    let (w, h) = reader.into_dimensions().ok()?;
                    if w > MAX_EDGE || h > MAX_EDGE || w as u64 * h as u64 > MAX_PIXELS as u64 {
                        return None;
                    }
                    match format {
                        ImageFormat::Png => Some(usvg::ImageKind::PNG(data)),
                        ImageFormat::Jpeg => Some(usvg::ImageKind::JPEG(data)),
                        _ => None,
                    }
                }),
                resolve_string: Box::new(|_, _| None),
            },
            ..usvg::Options::default()
        };
        if source.contains("<text") || source.contains(":text") {
            static FONTS: std::sync::OnceLock<Arc<usvg::fontdb::Database>> =
                std::sync::OnceLock::new();
            options.fontdb = FONTS
                .get_or_init(|| {
                    let mut db = usvg::fontdb::Database::new();
                    db.load_system_fonts();
                    Arc::new(db)
                })
                .clone();
            options.font_family = if cfg!(target_os = "macos") {
                "Helvetica"
            } else if cfg!(windows) {
                "Segoe UI"
            } else {
                "DejaVu Sans"
            }
            .into();
        }
        let tree = usvg::Tree::from_str(source, &options).map_err(|_| MediaError::Format)?;
        if tree.root().children().is_empty() {
            return Err(MediaError::Unsupported);
        }
        let size = tree.size();
        let scale = MAX_VECTOR_EDGE / size.width().max(size.height());
        let w = (size.width() * scale).round().max(1.) as u32;
        let h = (size.height() * scale).round().max(1.) as u32;
        let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or(MediaError::Dimensions)?;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        let bytes = pixmap
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let color = pixel.demultiply();
                [color.red(), color.green(), color.blue(), color.alpha()]
            })
            .collect();
        Ok(Self {
            raster: Raster::from_rgba(w as usize, h as usize, bytes)?,
        })
    }

    pub fn raster(&self) -> &Raster {
        &self.raster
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
        let svg = VectorImage::from_svg(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 20"><g transform="translate(1 2)"><path d="M0 0 H6 Q8 3 6 5 H0 Z" fill="#2244ff"/></g></svg>"##).unwrap();
        let raster = svg.raster();
        assert_eq!(raster.dimensions(), (768, 1536));
        assert_eq!(&raster.rgba()[..4], &[0, 0, 0, 0]);
        assert_eq!(raster.pixel(2 * 76, 3 * 76), Some(0x22_44_ff));
        let mut ui = Ui::default();
        ui.vector_image([0, 0, 200, 200], &svg);
        assert_eq!(ui.items.len(), 1);
        assert_eq!(ui.items[0].rect, [50, 0, 100, 200]);
        assert!(
            VectorImage::from_svg(
                "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'><script/></svg>"
            )
            .is_err()
        );
        assert!(VectorImage::from_svg("<svg width='NaN' height='10'/>").is_err());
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
