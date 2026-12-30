use onbit_core::media::Raster;
use std::{cell::RefCell, collections::VecDeque, ptr::null_mut};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

struct Bitmap {
    raster: Raster,
    size: [i32; 2],
    dib: HBITMAP,
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.dib);
        }
    }
}

impl Bitmap {
    fn bytes(&self) -> usize {
        self.raster.rgba().len() + self.size[0] as usize * self.size[1] as usize * 4
    }

    unsafe fn new(dc: HDC, raster: &Raster, size: [i32; 2]) -> Option<Self> {
        let [w, h] = size;
        let count = (w as usize).checked_mul(h as usize)?;
        if w <= 0 || h <= 0 || count > i32::MAX as usize / 4 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut output = null_mut();
        let dib = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut output, null_mut(), 0);
        if dib.is_null() {
            return None;
        }
        let bitmap = Self {
            raster: raster.clone(),
            size,
            dib,
        };
        if output.is_null() {
            return None;
        }
        // 32-bit DIB rows have no extra padding. Fill before selecting it.
        crate::scaled_image::fill(
            raster,
            w as usize,
            h as usize,
            std::slice::from_raw_parts_mut(output.cast::<[u8; 4]>(), count),
        );
        Some(bitmap)
    }
}

#[derive(Default)]
struct Cache(VecDeque<Bitmap>);

impl Cache {
    unsafe fn get(&mut self, dc: HDC, raster: &Raster, size: [i32; 2]) -> Option<HBITMAP> {
        // Holding a Raster clone pins the original immutable allocation, so
        // address reuse after a redraw cannot produce an old image.
        if let Some(i) = self.0.iter().position(|b| {
            b.size == size
                && b.raster.dimensions() == raster.dimensions()
                && (b.raster.rgba().as_ptr() == raster.rgba().as_ptr() || b.raster == *raster)
        }) {
            let bitmap = self.0.remove(i).unwrap();
            let dib = bitmap.dib;
            self.0.push_front(bitmap);
            return Some(dib);
        }
        let bitmap = Bitmap::new(dc, raster, size)?;
        // Account for both source and destination. A single large background
        // can use the whole cache, even when it exceeds the normal budget.
        let mut bytes = self.0.iter().map(Bitmap::bytes).sum::<usize>() + bitmap.bytes();
        while !self.0.is_empty() && (self.0.len() >= 128 || bytes > 64 * 1024 * 1024) {
            bytes -= self.0.pop_back().unwrap().bytes();
        }
        let dib = bitmap.dib;
        self.0.push_front(bitmap);
        Some(dib)
    }
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

pub(super) unsafe fn draw(dc: HDC, rect: RECT, raster: &Raster) {
    let (Some(w), Some(h)) = (
        rect.right.checked_sub(rect.left),
        rect.bottom.checked_sub(rect.top),
    ) else {
        return;
    };
    let Some(dib) = CACHE.with_borrow_mut(|c| c.get(dc, raster, [w, h])) else {
        return;
    };
    let source = CreateCompatibleDC(dc);
    if !source.is_null() {
        let previous = SelectObject(source, dib);
        if !previous.is_null() {
            AlphaBlend(
                dc,
                rect.left,
                rect.top,
                w,
                h,
                source,
                0,
                0,
                w,
                h,
                BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                },
            );
            SelectObject(source, previous);
        }
        DeleteDC(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dib_has_destination_size_and_is_reused_only_for_matching_pixels_and_size() {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut cache = Cache::default();
            let make = |red| Raster::from_rgba(2, 1, vec![red, 0, 0, 255, 0, 255, 0, 0]).unwrap();
            let icon = make(255);
            let scaled = cache.get(dc, &icon, [3, 1]).unwrap();
            let mut info = BITMAP::default();
            assert_ne!(
                GetObjectW(
                    scaled,
                    std::mem::size_of::<BITMAP>() as i32,
                    std::ptr::from_mut(&mut info).cast()
                ),
                0
            );
            assert_eq!((info.bmWidth, info.bmHeight), (3, 1));
            assert_eq!(
                std::slice::from_raw_parts(info.bmBits.cast::<[u8; 4]>(), 3),
                [[0, 0, 255, 255], [0, 0, 128, 128], [0, 0, 0, 0]]
            );
            assert_ne!(cache.get(dc, &icon, [4, 2]), Some(scaled));
            assert_ne!(cache.get(dc, &make(120), [3, 1]), Some(scaled));
            assert_eq!(cache.get(dc, &make(255), [3, 1]), Some(scaled));
            for _ in 0..100 {
                assert_eq!(cache.get(dc, &icon.clone(), [3, 1]), Some(scaled));
            }
            assert_eq!(cache.0.len(), 3);
            assert!(cache.get(dc, &icon, [0, 2]).is_none());
            assert!(cache.get(dc, &icon, [-1, 2]).is_none());
            for size in 1..=150 {
                cache.get(dc, &icon, [size, 1]).unwrap();
            }
            assert_eq!(cache.0.len(), 128);
            drop(cache);
            DeleteDC(dc);
        }
    }
}
