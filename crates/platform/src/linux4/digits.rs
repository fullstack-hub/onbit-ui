//! A changing number in a fixed caption. Reuse cells only if Pango lays
//! out all ten digits at the same positions. Keep a separate raster per
//! position, as fractional origins affect hinting on scaled displays.
use super::*;
use gtk::{cairo, pango};

pub(super) struct Digits {
    prefix: String,
    count: usize,
    serial: u32,
    color: gdk::RGBA,
    baseline: i32,
    // Offsets in an ARGB scanline, including the end of the last cell.
    cuts: Vec<usize>,
    samples: Vec<Vec<u8>>,
    previous: [Vec<u8>; 3],
}

impl Digits {
    pub(super) fn matches(
        &self,
        w: &gtk::Widget,
        layout: &pango::Layout,
        prefix: &str,
        count: usize,
    ) -> bool {
        self.count == count
            && self.prefix == prefix
            && self.serial == layout.context().serial()
            && self.color == w.style_context().color()
            && self.baseline == w.allocated_baseline()
    }

    pub(super) fn new(
        w: &gtk::Widget,
        layout: &pango::Layout,
        prefix: &str,
        count: usize,
        image: &cairo::ImageSurface,
    ) -> Self {
        let mut table = Self {
            prefix: prefix.to_owned(),
            count,
            serial: layout.context().serial(),
            color: w.style_context().color(),
            baseline: w.allocated_baseline(),
            cuts: Vec::new(),
            samples: Vec::new(),
            previous: Default::default(),
        };
        // Remember unsuitable runs too. Repeating a proportional-font probe
        // on every frame would cost more than drawing the original label.
        if table.populate(w, &layout.copy(), image).is_none() {
            table.samples.clear();
        }
        table
    }

    fn populate(
        &mut self,
        w: &gtk::Widget,
        layout: &pango::Layout,
        image: &cairo::ImageSurface,
    ) -> Option<()> {
        let stride = image.stride() as usize;
        if stride * image.height() as usize * 10 > 1024 * 1024 {
            return None;
        }
        let scale = image.device_scale().0;
        let mut positions = Vec::with_capacity(self.count + 1);
        for digit in '0'..='9' {
            let mut sample = self.prefix.clone();
            sample.extend(std::iter::repeat_n(digit, self.count));
            layout.set_text(&sample);
            if layout.line_count() != 1 || layout.is_ellipsized() {
                return None;
            }
            for i in 0..=self.count {
                let x = layout.index_to_pos((self.prefix.len() + i) as i32).x();
                let cut = (f64::from(x) * scale / f64::from(pango::SCALE)).round() as i32;
                if cut < 0 || cut > image.width() {
                    return None;
                }
                let offset = cut as usize * 4;
                if digit == '0' {
                    if self.cuts.last().is_some_and(|&last| last >= offset) {
                        return None;
                    }
                    positions.push(x);
                    self.cuts.push(offset);
                } else if positions[i] != x {
                    return None;
                }
            }
            raster(w, image, layout)?;
            let mut data = Vec::with_capacity(stride * image.height() as usize);
            image.with_data(|src| data.extend_from_slice(src)).ok()?;
            self.samples.push(data);
        }
        Some(())
    }
    pub(super) fn blit(
        &mut self,
        slot: usize,
        suffix: &[u8],
        image: &mut cairo::ImageSurface,
    ) -> Option<()> {
        let base = self.samples.first()?;
        let stride = image.stride() as usize;
        let mut out = image.data().ok()?;
        let prev = &mut self.previous[slot];
        if prev.is_empty() {
            out.copy_from_slice(base);
        }
        for (cell, &digit) in suffix.iter().enumerate() {
            if prev.get(cell).copied().unwrap_or(b'0') == digit {
                continue;
            }
            let glyph = &self.samples[usize::from(digit - b'0')];
            let r = self.cuts[cell]..self.cuts[cell + 1];
            for (dst, src) in out.chunks_exact_mut(stride).zip(glyph.chunks_exact(stride)) {
                dst[r.clone()].copy_from_slice(&src[r.clone()]);
            }
        }
        suffix.clone_into(prev);
        Some(())
    }
}
pub(super) fn raster(
    w: &gtk::Widget,
    image: &cairo::ImageSurface,
    layout: &pango::Layout,
) -> Option<()> {
    let cr = cairo::Context::new(image).ok()?;
    cr.set_operator(cairo::Operator::Clear);
    cr.paint().ok()?;
    cr.set_operator(cairo::Operator::Over);
    let (_, height) = layout.pixel_size();
    let y = if w.allocated_baseline() >= 0 {
        w.allocated_baseline() - layout.baseline() / pango::SCALE
    } else {
        (w.height() - height).max(0) / 2
    };
    gtk::render_layout(&w.style_context(), &cr, 0., y as f64, layout);
    cr.status().ok()
}
