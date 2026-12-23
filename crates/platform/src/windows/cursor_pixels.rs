//! Pixel buffers for a Win32 cursor. DIB rows are top down, and each row of
//! its one-bit AND mask starts on a word boundary.
use onbit_core::CursorImage;

pub(crate) struct Pixels {
    pub size: [u32; 2],
    pub hotspot: [u32; 2],
    pub bgra: Vec<u8>,
    pub mask: Vec<u8>,
}

pub(crate) fn prepare(image: &CursorImage, scale: f64) -> Option<Pixels> {
    let (size, hotspot) = image.scaled(scale)?;
    let [w, h] = size.map(|n| n as usize);
    let (src_w, src_h) = image.raster().dimensions();
    let data = image.raster().rgba();
    let stride = w.div_ceil(16) * 2;
    let mut mask = vec![0; stride * h];
    let mut bgra = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let sy = (y * 2 + 1) * src_h / (h * 2);
        for x in 0..w {
            let sx = (x * 2 + 1) * src_w / (w * 2);
            let pos = (sy * src_w + sx) * 4;
            let [r, g, b, a] = data[pos..pos + 4].try_into().unwrap();
            let multiply = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            bgra.extend_from_slice(&[multiply(b), multiply(g), multiply(r), a]);
            if a == 0 {
                mask[y * stride + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    Some(Pixels {
        size,
        hotspot,
        bgra,
        mask,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::media::Raster;

    #[test]
    fn cursor_pixels_preserve_hotspot_premultiply_alpha_and_pad_the_mask() {
        let raster = Raster::from_rgba(
            3,
            2,
            vec![
                10, 20, 30, 0, 10, 20, 30, 128, 10, 20, 30, 255, 40, 60, 80, 255, 50, 70, 90, 0, 0,
                0, 0, 0,
            ],
        )
        .unwrap();
        let image = CursorImage::new(raster, [3, 2], [2, 1]).unwrap();
        let pixels = prepare(&image, 1.).unwrap();
        assert_eq!(pixels.size, [3, 2]);
        assert_eq!(pixels.hotspot, [2, 1]);
        assert_eq!(
            &pixels.bgra[..12],
            &[0, 0, 0, 0, 15, 10, 5, 128, 30, 20, 10, 255]
        );
        assert_eq!(pixels.mask, [0x80, 0, 0x60, 0]);
        let scaled = prepare(&image, 2.).unwrap();
        assert_eq!(scaled.size, [6, 4]);
        assert_eq!(scaled.hotspot, [4, 2]);
        assert_eq!(&scaled.bgra[8..16], &[15, 10, 5, 128, 15, 10, 5, 128]);
        assert_eq!(scaled.mask, [0xc0, 0, 0xc0, 0, 0x3c, 0, 0x3c, 0]);
        assert!(prepare(&image, f64::NAN).is_none());
    }
}
