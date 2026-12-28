//! Pixels of application vector icons, kept for views that redraw often.
use onbit_core::{VectorIcon, media::Raster};
use std::{cell::RefCell, collections::VecDeque};

/// `None` for invalid data, which draws nothing.
pub(crate) fn raster(icon: VectorIcon, width: i32, height: i32, rgb: u32) -> Option<Raster> {
    type Key = (VectorIcon, i32, i32, u32);
    thread_local! {
        static CACHE: RefCell<VecDeque<(Key, Raster)>> = RefCell::default();
    }
    if width <= 0 || height <= 0 {
        return None;
    }
    let key = (icon, width, height, rgb);
    CACHE.with_borrow_mut(|cache| {
        if let Some((_, raster)) = cache.iter().find(|(held, _)| *held == key) {
            return Some(raster.clone());
        }
        let raster = icon.rasterize(width as usize, height as usize, rgb).ok()?;
        if cache.len() >= 64 {
            cache.pop_front();
        }
        cache.push_back((key, raster.clone()));
        Some(raster)
    })
}
