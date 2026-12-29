//! Produce top-down, premultiplied BGRA for a 1:1 GDI blend. Each axis
//! independently integrates pixel areas or interpolates at pixel centers.
use onbit_core::media::Raster;

#[derive(Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
    unit: usize,
}
impl Span {
    fn new(i: usize, source: usize, dest: usize) -> Self {
        if source >= dest {
            // One output pixel spans source/dest input pixels.
            Self {
                start: i * source,
                end: (i + 1) * source,
                unit: dest,
            }
        } else {
            // Linear interpolation is a one-pixel box starting at the
            // mapped center. Clamp at either edge instead of fading to zero.
            let unit = 2 * dest;
            let start = ((2 * i + 1) * source)
                .saturating_sub(dest)
                .min((source - 1) * unit);
            Self {
                start,
                end: start + unit,
                unit,
            }
        }
    }

    fn taps(self) -> impl Iterator<Item = (usize, u64)> {
        (self.start / self.unit..self.end.div_ceil(self.unit)).map(move |i| {
            let a = self.start.max(i * self.unit);
            let b = self.end.min((i + 1) * self.unit);
            (i, (b - a) as u64)
        })
    }
}

pub(crate) fn fill(raster: &Raster, width: usize, height: usize, out: &mut [[u8; 4]]) {
    let (w, h) = raster.dimensions();
    let pixels = raster.rgba().as_chunks::<4>().0;
    assert_eq!(out.len(), width * height);
    if (w, h) == (width, height) {
        for (pixel, &[r, g, b, a]) in out.iter_mut().zip(pixels) {
            let premul = |c| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            *pixel = [premul(b), premul(g), premul(r), a];
        }
        return;
    }
    let columns: Vec<_> = (0..width).map(|x| Span::new(x, w, width)).collect();
    // At most two horizontally filtered rows are needed again. Retain full
    // precision until both filters and the alpha multiplication are complete.
    let mut rows = [vec![[0_u64; 4]; width], vec![[0_u64; 4]; width]];
    let mut previous = [None; 2];
    let mut sums = vec![[0_u64; 4]; width];
    for (y, dst) in out.chunks_exact_mut(width).enumerate() {
        let vertical = Span::new(y, h, height);
        sums.fill([0; 4]);
        for (sy, wy) in vertical.taps() {
            let slot = sy % 2;
            let row = &mut rows[slot];
            if previous[slot] != Some(sy) {
                let src = &pixels[sy * w..(sy + 1) * w];
                for (p, column) in row.iter_mut().zip(&columns) {
                    *p = [0; 4];
                    for (sx, wx) in column.taps() {
                        let [r, g, b, a] = src[sx];
                        let weight = wx * u64::from(a);
                        for (channel, c) in p.iter_mut().zip([b, g, r, 255]) {
                            *channel += weight * u64::from(c);
                        }
                    }
                }
                previous[slot] = Some(sy);
            }
            for (sum, pixel) in sums.iter_mut().zip(row) {
                for (v, c) in sum.iter_mut().zip(pixel) {
                    *v += *c * wy;
                }
            }
        }
        let divisor = 255
            * (columns[0].end - columns[0].start) as u64
            * (vertical.end - vertical.start) as u64;
        for (pixel, sum) in dst.iter_mut().zip(&sums) {
            *pixel = sum.map(|c| ((c + divisor / 2) / divisor) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scale(src: &[[u8; 4]], w: usize, width: usize, height: usize) -> Vec<[u8; 4]> {
        let image = Raster::from_rgba(w, src.len() / w, src.as_flattened().to_vec()).unwrap();
        let mut out = vec![[0; 4]; width * height];
        fill(&image, width, height, &mut out);
        out
    }
    #[test]
    fn fractional_downsampling_weights_every_covered_pixel() {
        let src = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
        assert_eq!(scale(&src, 3, 2, 1), [[0, 85, 170, 255], [170, 85, 0, 255]]);
        assert_eq!(scale(&src, 1, 1, 2), [[0, 85, 170, 255], [170, 85, 0, 255]]);
    }
    #[test]
    fn transparent_color_never_bleeds_into_an_edge() {
        let src = [[255, 0, 0, 255], [0, 255, 255, 0]];
        assert_eq!(scale(&src, 2, 1, 1), [[0, 0, 128, 128]]);
        assert_eq!(
            scale(&src, 2, 3, 1),
            [[0, 0, 255, 255], [0, 0, 128, 128], [0, 0, 0, 0]]
        );
        assert_eq!(scale(&src, 2, 2, 1), [[0, 0, 255, 255], [0, 0, 0, 0]]);
    }
    #[test]
    fn one_hundred_seventy_five_percent_and_mixed_axes_keep_pixel_centers() {
        let src = [
            [0, 0, 0, 255],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [255, 255, 255, 255],
        ];
        let out = scale(&src, 4, 7, 1);
        assert_eq!(
            out.iter().map(|c| c[2]).collect::<Vec<_>>(),
            [0, 0, 0, 128, 255, 255, 255]
        );
        let grid = [
            [0, 0, 0, 255],
            [255, 0, 0, 255],
            [0, 0, 255, 255],
            [255, 0, 255, 255],
        ];
        assert_eq!(
            scale(&grid, 2, 3, 1),
            [[128, 0, 0, 255], [128, 0, 128, 255], [128, 0, 255, 255]]
        );
        assert_eq!(
            scale(&grid, 2, 1, 3),
            [[0, 0, 128, 255], [128, 0, 128, 255], [255, 0, 128, 255]]
        );
        assert_eq!(
            scale(&[[100, 200, 255, 128]], 1, 3, 7),
            [[128, 100, 50, 128]; 21]
        );
    }
}
