use ::image::{ImageFormat, ImageReader, Limits};
use material_colors::{
    color::Rgb,
    quantize::{Quantizer, QuantizerCelebi},
    score::Score,
};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};

const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_DIMENSION: u32 = 4096;
const MAX_DECODE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_SAMPLES: usize = 16_384;

pub(super) fn read_seed(path: &Path) -> Result<u32, &'static str> {
    let read_error = "Could not read this image file.";
    let file = File::open(path).map_err(|_| read_error)?;
    let metadata = file.metadata().map_err(|_| read_error)?;
    if !metadata.is_file() {
        return Err(read_error);
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err("Choose an image file up to 16 MB.");
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| read_error)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Choose an image file up to 16 MB.");
    }
    decode_seed(&bytes)
}

fn decode_seed(bytes: &[u8]) -> Result<u32, &'static str> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Could not read this image file.")?;
    if !matches!(reader.format(), Some(ImageFormat::Png | ImageFormat::Jpeg)) {
        return Err("Choose a PNG or JPEG image.");
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    reader.limits(limits);
    let pixels = reader
        .decode()
        .map_err(|error| match error {
            ::image::ImageError::Limits(_) => "Choose an image up to 4096 × 4096 pixels.",
            _ => "Could not decode this image.",
        })?
        .into_rgba8();
    seed_from_rgba(pixels.as_raw()).ok_or("This image has no visible pixels.")
}

pub(super) fn seed_from_rgba(rgba: &[u8]) -> Option<u32> {
    let visible = rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] != 0);
    let stride = visible.clone().count().div_ceil(MAX_SAMPLES).max(1);
    let pixels: Vec<_> = visible
        .step_by(stride)
        .map(|&[r, g, b, _]| Rgb::new(r, g, b))
        .collect();
    if pixels.is_empty() {
        return None;
    }

    let populations = QuantizerCelebi::quantize(&pixels, 32).color_to_count;
    let fallback = populations
        .iter()
        .max_by_key(|&(_, count)| count)
        .map(|(&color, _)| color);
    let color = Score::score(&populations, Some(1), fallback, None)[0];
    Some(u32::from_be_bytes([0, color.red, color.green, color.blue]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::image::{DynamicImage, RgbImage};

    #[test]
    fn reads_png_and_jpeg_by_content() {
        let image = DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, ::image::Rgb([255, 0, 0])));
        for format in [ImageFormat::Png, ImageFormat::Jpeg] {
            let mut bytes = Cursor::new(Vec::new());
            image.write_to(&mut bytes, format).unwrap();
            let seed = decode_seed(bytes.get_ref()).unwrap();
            assert!(seed >> 16 >= 0xfe);
            assert!(seed & 0xffff <= 0x0101);
        }
        assert_eq!(
            decode_seed(b"not an image"),
            Err("Choose a PNG or JPEG image.")
        );
    }
}
