use onbit_core::media::Raster;
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

pub(super) unsafe fn draw(dc: HDC, rect: RECT, raster: &Raster) {
    let (w, h) = raster.dimensions();
    let (w, h) = (w as i32, h as i32);
    let data = raster.rgba();
    let bitmap = BITMAPINFO {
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
    let dib = CreateDIBSection(dc, &bitmap, DIB_RGB_COLORS, &mut output, null_mut(), 0);
    if dib.is_null() || output.is_null() {
        return;
    }
    let image = std::slice::from_raw_parts_mut(output.cast::<u8>(), data.len());
    for (pixel, rgba) in image
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(data.as_chunks::<4>().0)
    {
        let [r, g, b, a] = *rgba;
        let multiply = |c| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        *pixel = [multiply(b), multiply(g), multiply(r), a];
    }
    let source = CreateCompatibleDC(dc);
    if !source.is_null() {
        let previous = SelectObject(source, dib);
        AlphaBlend(
            dc,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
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
        if !previous.is_null() {
            SelectObject(source, previous);
        }
        DeleteDC(source);
    }
    DeleteObject(dib);
}
