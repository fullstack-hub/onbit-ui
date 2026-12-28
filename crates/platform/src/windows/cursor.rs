//! The requested shape answers `WM_SETCURSOR` for the window and its controls.
use super::*;
use std::cell::Cell;

const APPLIED: Field<Cell<bool>> = Field::new(|state| &state.cursor);

const IMAGE: Field<RefCell<Option<Owned>>> = Field::new(|state| &state.custom_cursor);

pub(super) struct Owned {
    image: CursorImage,
    scale: f64,
    handle: HCURSOR,
}

impl Drop for Owned {
    fn drop(&mut self) {
        // Only handles created by CreateIconIndirect are owned here. Remove an
        // active cursor before destroying it, including during window teardown.
        unsafe {
            if GetCursor() == self.handle {
                SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
            }
            DestroyIcon(self.handle);
        }
    }
}

unsafe fn create(image: &CursorImage, scale: f64) -> Option<Owned> {
    let pixels = crate::cursor_pixels::prepare(image, scale)?;
    let [w, h] = pixels.size.map(|v| v as i32);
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
    let mut out = null_mut();
    let color = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut out, null_mut(), 0);
    if color.is_null() {
        return None;
    }
    if out.is_null() {
        DeleteObject(color);
        return None;
    }
    // The top-down 32-bit DIB has exactly four bytes per pixel.
    out.cast::<u8>()
        .copy_from_nonoverlapping(pixels.bgra.as_ptr(), pixels.bgra.len());
    let mask = CreateBitmap(w, h, 1, 1, pixels.mask.as_ptr().cast());
    if mask.is_null() {
        DeleteObject(color);
        return None;
    }
    let handle = CreateIconIndirect(&ICONINFO {
        fIcon: 0,
        xHotspot: pixels.hotspot[0],
        yHotspot: pixels.hotspot[1],
        hbmMask: mask,
        hbmColor: color,
    });
    // The system has copied both bitmaps, including on the cursor path.
    DeleteObject(mask);
    DeleteObject(color);
    (!handle.is_null()).then(|| Owned {
        image: image.clone(),
        scale,
        handle,
    })
}

unsafe fn set_image(image: &CursorImage, scale: f64) -> bool {
    let cached = IMAGE.with_borrow(|entry| {
        entry
            .as_ref()
            .filter(|item| item.image == *image && item.scale == scale)
            .map(|item| item.handle)
    });
    if let Some(handle) = cached {
        SetCursor(handle);
        return true;
    }
    let Some(item) = create(image, scale) else {
        return false;
    };
    SetCursor(item.handle);
    IMAGE.with(|entry| entry.replace(Some(item)));
    true
}

/// Answers `WM_SETCURSOR`. None leaves the shape to the window under the pointer.
pub(super) unsafe fn set(hwnd: HWND, lp: LPARAM) -> Option<LRESULT> {
    if (lp & 0xffff) as u32 != HTCLIENT {
        return None;
    }
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 || ScreenToClient(hwnd, &mut point) == 0 {
        return None;
    }
    let requested = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let logical = |value: i32| (f64::from(value) / host.scale).floor() as i32;
        let (shape, image) = host
            .ui
            .cursor_with_image_at(logical(point.x), logical(point.y))?;
        Some((shape, image.cloned(), host.scale))
    });
    let Some((cursor, image, scale)) = requested else {
        IMAGE.with(|entry| entry.take());
        return None;
    };
    let image = image.as_ref().or_else(|| match cursor {
        Cursor::Copy
        | Cursor::Alias
        | Cursor::ContextMenu
        | Cursor::VerticalText
        | Cursor::ResizeUp
        | Cursor::ResizeDown
        | Cursor::ResizeLeft
        | Cursor::ResizeRight => crate::cursor_shapes::alternative(cursor),
        _ => None,
    });
    if image.is_some_and(|bitmap| set_image(bitmap, scale)) {
        return Some(1);
    }
    let shape = match cursor {
        Cursor::Default => IDC_ARROW,
        Cursor::Pointer => IDC_HAND,
        Cursor::Text | Cursor::VerticalText => IDC_IBEAM,
        Cursor::Move => IDC_SIZEALL,
        Cursor::Copy | Cursor::Alias | Cursor::ContextMenu => IDC_ARROW,
        Cursor::Help => IDC_HELP,
        Cursor::Wait => IDC_WAIT,
        Cursor::Progress => IDC_APPSTARTING,
        Cursor::NoDrop => IDC_NO,
        Cursor::ResizeUp | Cursor::ResizeDown => IDC_SIZENS,
        Cursor::ResizeLeft | Cursor::ResizeRight => IDC_SIZEWE,
        Cursor::ResizeHorizontal => IDC_SIZEWE,
        Cursor::ResizeVertical => IDC_SIZENS,
        Cursor::ResizeNwse => IDC_SIZENWSE,
        Cursor::ResizeNesw => IDC_SIZENESW,
        Cursor::Crosshair => IDC_CROSS,
        // Windows has no system hand shapes for dragging.
        Cursor::Grab => IDC_HAND,
        Cursor::Grabbing => IDC_SIZEALL,
        Cursor::NotAllowed => IDC_NO,
        Cursor::Hidden => null(),
    };
    SetCursor(if shape.is_null() {
        null_mut()
    } else {
        LoadCursorW(null_mut(), shape)
    });
    IMAGE.with(|entry| entry.take());
    Some(1)
}

/// Windows asks again only when the pointer moves, so ask after a render.
pub(super) unsafe fn refresh(hwnd: HWND, declared: bool) {
    // One more round after the last region disappears restores the shape.
    if !APPLIED.with(|applied| applied.replace(declared)) && !declared {
        return;
    }
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 {
        return;
    }
    let under = WindowFromPoint(point);
    if under.is_null() || (under != hwnd && IsChild(hwnd, under) == 0) {
        return;
    }
    let mut client = RECT::default();
    if ScreenToClient(hwnd, &mut point) == 0
        || GetClientRect(hwnd, &mut client) == 0
        || PtInRect(&client, point) == 0
    {
        return;
    }
    let lp = (HTCLIENT | (WM_MOUSEMOVE << 16)) as LPARAM;
    PostMessageW(under, WM_SETCURSOR, under as WPARAM, lp);
}
