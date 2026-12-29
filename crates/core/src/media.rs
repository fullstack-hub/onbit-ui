//! Display caller-supplied RGB or RGBA pixels.
use crate::{Kind, Ui};
use std::sync::Arc;
const MAX_RGB_PIXELS: usize = 16_777_216;
const MAX_RGBA_PIXELS: usize = 8192 * 4320;
const MAX_EDGE: u32 = 8192;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaError {
    Format,
    Dimensions,
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Format => "픽셀 데이터를 확인하십시오.",
            Self::Dimensions => "지원하는 이미지 크기를 확인합니다.",
        })
    }
}

impl std::error::Error for MediaError {}

#[derive(Clone, Eq)]
pub struct Raster {
    width: usize,
    height: usize,
    pixels: Arc<Vec<u8>>,
    // Semantic fill and current RGB for single-color antialiased artwork.
    pub(crate) tint: Option<(crate::Fill, u32)>,
    #[cfg(any(feature = "svg", feature = "png"))]
    pub(crate) placement: Option<encoded::Placement>,
}

impl PartialEq for Raster {
    fn eq(&self, other: &Self) -> bool {
        #[cfg(any(feature = "svg", feature = "png"))]
        if self.placement.is_some() || other.placement.is_some() {
            return self.placement == other.placement && Arc::ptr_eq(&self.pixels, &other.pixels);
        }
        self.tint.map(|t| t.0) == other.tint.map(|t| t.0)
            && self.dimensions() == other.dimensions()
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
    #[doc(hidden)]
    pub fn fits_frame(&self) -> bool {
        #[cfg(any(feature = "png", feature = "svg"))]
        {
            self.placement.is_some()
        }
        #[cfg(not(any(feature = "png", feature = "svg")))]
        {
            false
        }
    }
    pub fn from_rgb(width: usize, height: usize, pixels: Vec<u32>) -> Result<Self, MediaError> {
        let count = pixel_count(width, height, MAX_RGB_PIXELS)?;
        if count != pixels.len() || pixels.iter().any(|&pixel| pixel > 0xff_ffff) {
            return Err(MediaError::Format);
        }
        Self::from_rgba(
            width,
            height,
            pixels
                .into_iter()
                .map(|p| ((p << 8) | 255).to_be_bytes())
                .collect::<Vec<_>>()
                .into_flattened(),
        )
    }

    /// Accepts raw frames up to the 8192 × 4320 pixel budget.
    pub fn from_rgba(width: usize, height: usize, pixels: Vec<u8>) -> Result<Self, MediaError> {
        if pixel_count(width, height, MAX_RGBA_PIXELS)? * 4 != pixels.len() {
            return Err(MediaError::Format);
        }
        Ok(Self {
            width,
            height,
            pixels: Arc::new(pixels),
            tint: None,
            #[cfg(any(feature = "svg", feature = "png"))]
            placement: None,
        })
    }

    pub(crate) fn recolor(&mut self, theme: crate::Theme) {
        let Some((fill, current)) = &mut self.tint else {
            return;
        };
        let rgb = theme.fill(*fill);
        if *current == rgb {
            return;
        }
        *current = rgb;
        let [_, r, g, b] = rgb.to_be_bytes();
        let ink = u32::from_le_bytes([r, g, b, 0]);
        let recolored = |pixel: &[u8; 4]| {
            let bits = u32::from_le_bytes(*pixel);
            let coverage = bits & 0xff00_0000;
            if coverage == 0 {
                *pixel
            } else {
                (ink | coverage).to_le_bytes()
            }
        };
        if let Some(bytes) = Arc::get_mut(&mut self.pixels) {
            for pixel in bytes.as_chunks_mut::<4>().0 {
                *pixel = recolored(pixel);
            }
        } else {
            // The retained scene or stroke cache still owns its pixels.
            // Produce the next color directly instead of copying them first.
            let bytes = self
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(recolored)
                .collect::<Vec<_>>()
                .into_flattened();
            self.pixels = Arc::new(bytes);
        }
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
}
fn pixel_count(w: usize, h: usize, max_pixels: usize) -> Result<usize, MediaError> {
    if w > MAX_EDGE as usize || h > MAX_EDGE as usize {
        return Err(MediaError::Dimensions);
    }
    w.checked_mul(h)
        .filter(|n| (1..=max_pixels).contains(n))
        .ok_or(MediaError::Dimensions)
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
            crate::Action::none(),
            Kind::Image(image.clone()),
        );
    }
}

#[test]
fn palette_changes_preserve_coverage_and_transparent_bytes_on_both_ownership_paths() {
    use crate::{Fill, Theme};
    let data: Vec<u8> = (0..=255).flat_map(|a| [17, 22, 37, a]).collect();
    let mut image = Raster::from_rgba(256, 1, data.clone()).unwrap();
    image.tint = Some((Fill::Plot, 0x111625));
    let old = image.clone();
    image.recolor(Theme::Dark);
    assert_eq!(old.rgba(), data);
    let shared = image.rgba().to_vec();
    let [_, r, g, b] = Theme::Dark.fill(Fill::Plot).to_be_bytes();
    assert_eq!(&shared[..4], &data[..4]);
    for (i, pixel) in shared.as_chunks::<4>().0.iter().enumerate().skip(1) {
        assert_eq!(*pixel, [r, g, b, i as u8]);
    }
    let mut unique = old;
    let original = unique.rgba().as_ptr();
    unique.recolor(Theme::Dark);
    assert_eq!(original, unique.rgba().as_ptr());
    assert_eq!(unique.rgba(), shared);
}

#[test]
fn rgba_layout_and_constraints() {
    assert_eq!(Raster::from_rgba(0, 1, vec![]), Err(MediaError::Dimensions));
    assert!(Raster::from_rgb(usize::MAX, 2, vec![]).is_err());
    assert!(Raster::from_rgba(2, 1, vec![0; 7]).is_err());
    assert!(Raster::from_rgb(1, 1, vec![0x1000000]).is_err());
    let colors = Raster::from_rgb(3, 1, vec![0, 0x123456, 0xffffff]).unwrap();
    assert_eq!(
        colors.rgba(),
        &[0, 0, 0, 255, 18, 52, 86, 255, 255, 255, 255, 255]
    );
    let image = Raster::from_rgba(2, 1, vec![1, 2, 3, 128, 0, 0, 0, 255]).unwrap();
    assert_eq!(image.pixel(0, 0), Some(0x010203));
    assert_eq!(image.rgba()[3], 128);
    assert_eq!(image.pixel(2, 0), None);
    let mut ui = Ui::default();
    ui.raster_image([10, 10, 0, 20], &image);
    ui.raster_image([10, 10, 20, 20], &image);
    assert_eq!(ui.items.len(), 1);
    assert_eq!(ui.items[0].rect, [10, 15, 20, 10]);
}

#[test]
fn rgba_supports_8k_without_copying_the_frame() {
    let mut pixels = vec![0; 8192 * 4320 * 4];
    let last = pixels.len() - 4;
    pixels[last..].copy_from_slice(&[17, 22, 37, 255]);
    let data = pixels.as_ptr();
    let frame = Raster::from_rgba(8192, 4320, pixels).unwrap();
    assert_eq!(frame.rgba().as_ptr(), data);
    assert_eq!(frame.clone().pixel(8191, 4319), Some(0x111625));
    assert_eq!(
        Raster::from_rgba(8192, 4321, vec![]),
        Err(MediaError::Dimensions)
    );
    assert_eq!(
        Raster::from_rgb(8192, 4320, vec![]),
        Err(MediaError::Dimensions)
    );
}

#[cfg(any(feature = "svg", feature = "png"))]
mod encoded;
#[cfg(any(feature = "svg", feature = "png"))]
pub use encoded::{Image, ImageFit};
