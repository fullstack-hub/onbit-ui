use super::*;
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows_sys::core::PCWSTR;

fn rich_edit_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| unsafe {
        !LoadLibraryExW(w!("Msftedit.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32).is_null()
    })
}

pub(super) fn multiline_class() -> PCWSTR {
    if rich_edit_available() {
        w!("RICHEDIT50W")
    } else {
        WC_EDITW
    }
}

pub(super) unsafe fn configure_multiline(hwnd: HWND, value: &str) {
    if rich_edit_available() {
        const EM_SETTEXTMODE: u32 = WM_USER + 89;
        const TM_PLAINTEXT: usize = 1;
        const TM_MULTILEVELUNDO: usize = 8;
        SendMessageW(hwnd, EM_SETTEXTMODE, TM_PLAINTEXT | TM_MULTILEVELUNDO, 0);
    }
    set_multiline(hwnd, value);
}

pub(super) unsafe fn set_multiline(hwnd: HWND, value: &str) {
    let value = value.replace("\r\n", "\n").replace('\n', "\r\n");
    SetWindowTextW(hwnd, wide(&value).as_ptr());
}

pub(super) fn normalized(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub(super) unsafe fn range_pos(hwnd: HWND) -> i32 {
    const TBM_GETPOS: u32 = WM_USER;
    SendMessageW(hwnd, TBM_GETPOS, 0, 0) as i32
}

pub(super) unsafe fn multiline_theme(hwnd: HWND, dark: bool) {
    if !rich_edit_available() {
        return;
    }
    // Rich Edit draws its own background and ignores the parent's CTLCOLOR.
    const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
    const EM_SETCHARFORMAT: u32 = WM_USER + 68;
    const CFM_COLOR: u32 = 0x4000_0000;
    const CFE_AUTOCOLOR: u32 = CFM_COLOR;
    #[repr(C)]
    struct CharFormat {
        size: u32,
        mask: u32,
        effects: u32,
        height: i32,
        offset: i32,
        color: COLORREF,
        charset: u8,
        pitch_and_family: u8,
        family: [u16; 32],
    }
    let format = CharFormat {
        size: std::mem::size_of::<CharFormat>() as u32,
        mask: CFM_COLOR,
        effects: if dark { 0 } else { CFE_AUTOCOLOR },
        height: 0,
        offset: 0,
        color: rgb(Style::White.rgb()),
        charset: 0,
        pitch_and_family: 0,
        family: [0; 32],
    };
    SendMessageW(
        hwnd,
        EM_SETBKGNDCOLOR,
        usize::from(!dark),
        rgb(Fill::Dark.rgb()) as isize,
    );
    SendMessageW(
        hwnd,
        EM_SETCHARFORMAT,
        0,
        std::ptr::from_ref(&format) as isize,
    );
}
