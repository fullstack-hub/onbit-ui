#![allow(unsafe_op_in_unsafe_fn)]

use crate::dib;
use onbit_core::media::Raster;
use std::{ffi::c_void, ptr};
use windows_sys::Win32::Foundation::{HANDLE, HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW,
    HBITMAP, ReleaseDC,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MF_STRING, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
};

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

pub(super) unsafe fn focused_control(window: usize) -> Option<usize> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor};
    let focus = GetFocus();
    (!focus.is_null()
        && GetAncestor(focus, GA_ROOT) as usize == window
        && IsWindowEnabled(focus) != 0)
        .then_some(focus as usize)
}

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(owner: HWND) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: HANDLE) -> HANDLE;
    fn GetClipboardData(format: u32) -> HANDLE;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> HANDLE;
    fn GlobalFree(memory: HANDLE) -> HANDLE;
    fn GlobalLock(memory: HANDLE) -> *mut c_void;
    fn GlobalUnlock(memory: HANDLE) -> i32;
    fn GlobalSize(memory: HANDLE) -> usize;
}

struct Clipboard;

impl Clipboard {
    unsafe fn open() -> Result<Self, String> {
        if OpenClipboard(GetActiveWindow()) == 0 {
            Err("클립보드를 열 수 없습니다.".into())
        } else {
            Ok(Self)
        }
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

pub(super) fn copy_text(text: &str) -> Result<(), String> {
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _clipboard = Clipboard::open()?;
        let handle = GlobalAlloc(GMEM_MOVEABLE, units.len() * size_of::<u16>());
        if handle.is_null() {
            return Err("클립보드 메모리를 할당할 수 없습니다.".into());
        }
        let data = GlobalLock(handle).cast::<u16>();
        if data.is_null() {
            GlobalFree(handle);
            return Err("클립보드 메모리에 접근할 수 없습니다.".into());
        }
        ptr::copy_nonoverlapping(units.as_ptr(), data, units.len());
        GlobalUnlock(handle);
        if EmptyClipboard() == 0 || SetClipboardData(CF_UNICODETEXT, handle).is_null() {
            GlobalFree(handle);
            return Err("클립보드에 쓸 수 없습니다.".into());
        }
        // SetClipboardData transfers the allocation to Windows on success.
        Ok(())
    }
}

pub(super) fn paste_text() -> Result<String, String> {
    unsafe {
        let _clipboard = Clipboard::open()?;
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return Err("클립보드에 텍스트가 없습니다.".into());
        }
        let data = GlobalLock(handle).cast::<u16>();
        if data.is_null() {
            return Err("클립보드 메모리에 접근할 수 없습니다.".into());
        }
        let length =
            (GlobalSize(handle) / size_of::<u16>()).min(isize::MAX as usize / size_of::<u16>());
        let content = std::slice::from_raw_parts(data, length);
        let end = content
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(content.len());
        let text = String::from_utf16_lossy(&content[..end]);
        GlobalUnlock(handle);
        Ok(text)
    }
}

const CF_BITMAP: u32 = 2;
const CF_DIBV5: u32 = 17;

pub(super) fn copy_image(image: &Raster) -> Result<(), String> {
    let data = dib::encode(image);
    unsafe {
        let _clipboard = Clipboard::open()?;
        let handle = GlobalAlloc(GMEM_MOVEABLE, data.len());
        if handle.is_null() {
            return Err("클립보드 메모리를 할당할 수 없습니다.".into());
        }
        let memory = GlobalLock(handle).cast::<u8>();
        if memory.is_null() {
            GlobalFree(handle);
            return Err("클립보드 메모리에 접근할 수 없습니다.".into());
        }
        ptr::copy_nonoverlapping(data.as_ptr(), memory, data.len());
        GlobalUnlock(handle);
        // Windows derives CF_DIB and CF_BITMAP from this format.
        if EmptyClipboard() == 0 || SetClipboardData(CF_DIBV5, handle).is_null() {
            GlobalFree(handle);
            return Err("클립보드에 그림을 쓸 수 없습니다.".into());
        }
        Ok(())
    }
}

pub(super) fn paste_image() -> Result<Raster, String> {
    unsafe {
        let _clipboard = Clipboard::open()?;
        let handle = GetClipboardData(CF_DIBV5);
        if !handle.is_null() {
            let memory = GlobalLock(handle).cast::<u8>();
            if !memory.is_null() {
                let image = dib::decode(std::slice::from_raw_parts(memory, GlobalSize(handle)));
                GlobalUnlock(handle);
                if let Some(image) = image {
                    return Ok(image);
                }
            }
        }
        let bitmap = GetClipboardData(CF_BITMAP);
        if bitmap.is_null() {
            return Err("클립보드에 그림이 없습니다.".into());
        }
        opaque_bitmap(bitmap).ok_or_else(|| "클립보드의 그림을 읽을 수 없습니다.".into())
    }
}

/// An image without usable alpha, converted by GDI to 32 bit rows.
unsafe fn opaque_bitmap(bitmap: HBITMAP) -> Option<Raster> {
    let mut object: BITMAP = std::mem::zeroed();
    let size = size_of::<BITMAP>() as i32;
    if GetObjectW(bitmap, size, (&raw mut object).cast()) == 0 {
        return None;
    }
    let width = usize::try_from(object.bmWidth).ok()?;
    let height = usize::try_from(object.bmHeight).ok()?;
    if width == 0 || height == 0 || width > 8192 || height > 8192 || width * height > 8192 * 4320 {
        return None;
    }
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width as i32;
    info.bmiHeader.biHeight = -(height as i32); // top down
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    let mut pixels = vec![0_u8; width * height * 4];
    let screen = GetDC(ptr::null_mut());
    let lines = GetDIBits(
        screen,
        bitmap,
        0,
        height as u32,
        pixels.as_mut_ptr().cast(),
        &mut info,
        DIB_RGB_COLORS,
    );
    ReleaseDC(ptr::null_mut(), screen);
    if lines != height as i32 {
        return None;
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    Raster::from_rgba(width, height, pixels).ok()
}

pub(super) fn popup_menu(labels: &[&str]) -> Option<usize> {
    if labels.len() > i32::MAX as usize {
        return None;
    }
    unsafe {
        let owner = GetActiveWindow();
        let mut pointer = POINT { x: 0, y: 0 };
        if owner.is_null() || GetCursorPos(&mut pointer) == 0 {
            return None;
        }
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (index, label) in labels.iter().enumerate() {
            let title: Vec<_> = label
                .replace('&', "&&")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            if AppendMenuW(menu, MF_STRING, index + 1, title.as_ptr()) == 0 {
                DestroyMenu(menu);
                return None;
            }
        }
        let selected = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            pointer.x,
            pointer.y,
            0,
            owner,
            ptr::null(),
        );
        DestroyMenu(menu);
        (selected > 0 && selected as usize <= labels.len()).then(|| selected as usize - 1)
    }
}

#[windows::core::implement(windows::Win32::UI::Accessibility::IRawElementProviderSimple)]
struct AnnouncementProvider {
    hwnd: isize,
}

impl windows::Win32::UI::Accessibility::IRawElementProviderSimple_Impl
    for AnnouncementProvider_Impl
{
    fn ProviderOptions(
        &self,
    ) -> windows::core::Result<windows::Win32::UI::Accessibility::ProviderOptions> {
        Ok(windows::Win32::UI::Accessibility::ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(
        &self,
        _: windows::Win32::UI::Accessibility::UIA_PATTERN_ID,
    ) -> windows::core::Result<windows::core::IUnknown> {
        Err(windows::core::Error::from_hresult(
            windows::Win32::Foundation::E_NOTIMPL,
        ))
    }

    fn GetPropertyValue(
        &self,
        _: windows::Win32::UI::Accessibility::UIA_PROPERTY_ID,
    ) -> windows::core::Result<windows::Win32::System::Variant::VARIANT> {
        Ok(windows::Win32::System::Variant::VARIANT::default())
    }

    fn HostRawElementProvider(
        &self,
    ) -> windows::core::Result<windows::Win32::UI::Accessibility::IRawElementProviderSimple> {
        use windows::Win32::Foundation::HWND as Window;
        use windows::Win32::UI::Accessibility::UiaHostProviderFromHwnd;
        unsafe { UiaHostProviderFromHwnd(Window(self.hwnd as *mut c_void)) }
    }
}

pub(super) fn announce(text: &str) -> Result<(), String> {
    use windows::Win32::UI::Accessibility::{
        IRawElementProviderSimple, NotificationKind_Other, NotificationProcessing_MostRecent,
        UiaRaiseNotificationEvent,
    };
    use windows::core::BSTR;
    let owner = unsafe { GetActiveWindow() };
    if owner.is_null() {
        return Err("활성 Windows 창이 없습니다.".into());
    }
    let provider: IRawElementProviderSimple = AnnouncementProvider {
        hwnd: owner as isize,
    }
    .into();
    unsafe {
        UiaRaiseNotificationEvent(
            &provider,
            NotificationKind_Other,
            NotificationProcessing_MostRecent,
            &BSTR::from(text),
            &BSTR::from("Onbit.LiveRegion"),
        )
    }
    .map_err(|error| format!("접근성 알림을 보내지 못했습니다. {error}"))
}

pub(super) fn pick_file() -> Result<Option<std::path::PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 32768];
    let mut args = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetActiveWindow() },
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    unsafe {
        if GetOpenFileNameW(&mut args) == 0 {
            let code = CommDlgExtendedError();
            if code == 0 {
                return Ok(None);
            }
            return Err(format!("파일 선택 오류 {code}"));
        }
    }
    let end = buf.iter().position(|x| *x == 0).unwrap_or(buf.len());
    Ok(Some(std::ffi::OsString::from_wide(&buf[..end]).into()))
}

#[cfg(feature = "diagnostics")]
pub(super) fn check_clipboard() -> Result<(), String> {
    unsafe extern "system" {
        fn CountClipboardFormats() -> i32;
    }
    if unsafe { CountClipboardFormats() } > 0 {
        return Err("비어 있는 테스트 클립보드가 필요합니다.".into());
    }
    let sample = "Onbit 한글 19";
    copy_text(sample)?;
    let actual = paste_text()?;
    if actual != sample {
        return Err("클립보드 값 불일치".into());
    }
    unsafe {
        let _guard = Clipboard::open()?;
        if EmptyClipboard() == 0 {
            return Err("검사용 클립보드를 비우지 못했습니다.".into());
        }
    }
    Ok(())
}

pub(super) fn confirm(
    title: &str,
    message: &str,
    _accept: &str,
    _cancel: &str,
) -> Result<bool, String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MessageBoxW,
    };
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    let message: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
    let owner = unsafe { GetActiveWindow() };
    if owner.is_null() {
        return Err("No active window".into());
    }
    let result = unsafe {
        MessageBoxW(
            owner,
            message.as_ptr(),
            title.as_ptr(),
            MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    if result == 0 {
        Err("Unable to open dialog".into())
    } else {
        Ok(result == IDOK)
    }
}
