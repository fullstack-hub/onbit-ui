#![allow(unsafe_op_in_unsafe_fn)]
use onbit_core::{Family, Style};
use std::{cell::Cell, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::{
    Win32::{Foundation::RECT, Graphics::Gdi::*, UI::HiDpi::GetDpiForSystem},
    w,
};

thread_local! {
    // The scale of the window that last rendered. GDI widths depend on it.
    static SCALE: Cell<f64> = const { Cell::new(0.) };
}
pub(crate) fn set_scale(scale: f64) {
    SCALE.set(scale);
}

pub(crate) fn register(path: &Path) -> Result<(), String> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: the path is terminated, and the reserved argument is null.
    if unsafe { AddFontResourceExW(wide.as_ptr(), FR_PRIVATE, null_mut()) } > 0 {
        Ok(())
    } else {
        Err(format!("{}: 글꼴을 등록할 수 없습니다.", path.display()))
    }
}

/// A new font at a window scale. The caller deletes it.
pub(crate) unsafe fn create(style: Style, scale: f64, malgun: bool) -> HFONT {
    let (size, bold, mono) = style.font();
    let mut height = (size as f64 * scale).round() as i32;
    let mut weight = if bold { 600 } else { 400 };
    let mut face = [0_u16; 32];
    let mut name = if malgun {
        w!("Malgun Gothic")
    } else if mono {
        w!("Consolas")
    } else {
        w!("Segoe UI")
    };
    if let Some(font) = style.custom_font() {
        height = (font.size() * scale).round() as i32;
        weight = i32::from(font.face_weight().value());
        if let Family::Named(family) = font.face_family() {
            // A GDI face name holds 31 units and a terminator.
            for (slot, unit) in face[..31].iter_mut().zip(family.encode_utf16()) {
                *slot = unit;
            }
            name = face.as_ptr();
        }
    }
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        5,
        0,
        name,
    )
}

fn window_scale() -> f64 {
    let scale = SCALE.get();
    if scale > 0. {
        scale
    } else {
        // SAFETY: this query takes no arguments or owned resources.
        f64::from(unsafe { GetDpiForSystem() }.max(96)) / 96.
    }
}

pub(super) fn metrics_context() -> u64 {
    window_scale().to_bits()
}

pub(crate) fn measure(text: &str, style: Style) -> (i32, i32) {
    let scale = window_scale();
    // SAFETY: the context and font are owned here and released before returning.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return (0, 0);
        }
        let font = create(style, scale, super::use_malgun(style, text));
        let old = SelectObject(dc, font);
        let single = if text.contains('\n') {
            0
        } else {
            DT_SINGLELINE
        };
        let text_units: Vec<u16> = if text.is_empty() { " " } else { text }
            .encode_utf16()
            .chain([0])
            .collect();
        let mut rect = RECT::default();
        // The same layout engine and flags that draw the label.
        DrawTextW(
            dc,
            text_units.as_ptr(),
            -1,
            &mut rect,
            DT_CALCRECT | DT_NOPREFIX | single,
        );
        SelectObject(dc, old);
        DeleteObject(font);
        DeleteDC(dc);
        // One unit covers rounding of the label's edges to physical pixels.
        let logical = |n: i32| (f64::from(n) / scale).ceil() as i32 + 1;
        let width = if text.is_empty() { 0 } else { rect.right };
        (logical(width), logical(rect.bottom))
    }
}
