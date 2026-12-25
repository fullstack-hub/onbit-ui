//! Popup menus in the colors of the window that opens them. Windows offers no
//! documented way. Like many applications this uses two functions that
//! `uxtheme.dll` exports by number only, from Windows 10 version 1903. Where
//! they are missing, and in high contrast, menus stay as the system draws them.
//! The setting is the process's, so it lasts only while a menu is open.
use super::*;
use std::sync::OnceLock;
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};

/// Version 1903. Before it, number 135 is another function.
const FIRST_BUILD: u32 = 18_362;
const FORCE_DARK: i32 = 2;
const FORCE_LIGHT: i32 = 3;

const DARK: Field<std::cell::Cell<bool>> = Field::new(|state| &state.menu_dark);

/// Note the theme of the current window's view. A menu may open while the
/// application is borrowed, so it cannot ask then.
pub(super) unsafe fn rendered(hwnd: HWND, dark: bool) {
    if DARK.with(|cell| cell.replace(dark)) != dark && !GetMenu(hwnd).is_null() {
        DrawMenuBar(hwnd);
    }
}

/// The menu bar belongs to the window frame, which the system draws light in a
/// dark theme too. These messages of `uxtheme.dll` ask the window to draw it.
const WM_UAHDRAWMENU: u32 = 0x0091;
const WM_UAHDRAWMENUITEM: u32 = 0x0092;
// Grays read the same in BGR.
const BAR: u32 = 0x202020;
const HOT: u32 = 0x3d3d3d;
const EDGE: u32 = 0x2d2d2d;
const TEXT: u32 = 0xffffff;
const FADED: u32 = 0x808080;

#[repr(C)]
struct UahMenu {
    menu: HMENU,
    dc: HDC,
    flags: u32,
}

/// The head of `UAHDRAWMENUITEM`.
#[repr(C)]
struct UahItem {
    draw: DRAWITEMSTRUCT,
    menu: UahMenu,
    position: i32,
}

unsafe fn solid(dc: HDC, rect: &RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, rect, brush);
    DeleteObject(brush);
}

/// Draw the menu bar of a dark window. `None` leaves it to the system, which
/// is also the case in high contrast.
pub(super) unsafe fn bar_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !matches!(
        msg,
        WM_UAHDRAWMENU | WM_UAHDRAWMENUITEM | WM_NCPAINT | WM_NCACTIVATE
    ) || !DARK.with(std::cell::Cell::get)
        || bars::high_contrast()
        || GetMenu(hwnd).is_null()
    {
        return None;
    }
    let mut window = RECT::default();
    GetWindowRect(hwnd, &mut window);
    match msg {
        WM_UAHDRAWMENU => {
            let menu = &*(lp as *const UahMenu);
            let mut info: MENUBARINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MENUBARINFO>() as u32;
            if GetMenuBarInfo(hwnd, OBJID_MENU, 0, &mut info) == 0 {
                return None;
            }
            let mut rect = info.rcBar;
            OffsetRect(&mut rect, -window.left, -window.top);
            solid(menu.dc, &rect, BAR);
            Some(0)
        }
        WM_UAHDRAWMENUITEM => {
            let item = &*(lp as *const UahItem);
            let mut text = [0_u16; 128];
            let mut info: MENUITEMINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MENUITEMINFOW>() as u32;
            info.fMask = MIIM_STRING;
            info.dwTypeData = text.as_mut_ptr();
            info.cch = text.len() as u32 - 1;
            GetMenuItemInfoW(item.menu.menu, item.position as u32, 1, &mut info);
            let state = item.draw.itemState;
            let dc = item.menu.dc;
            let mut rect = item.draw.rcItem;
            let hot = state & (ODS_HOTLIGHT | ODS_SELECTED) != 0;
            solid(dc, &rect, if hot { HOT } else { BAR });
            SetBkMode(dc, TRANSPARENT as i32);
            let faded = state & (ODS_GRAYED | ODS_DISABLED | ODS_INACTIVE) != 0;
            SetTextColor(dc, if faded { FADED } else { TEXT });
            let prefix = if state & ODS_NOACCEL != 0 {
                DT_HIDEPREFIX
            } else {
                0
            };
            DrawTextW(
                dc,
                text.as_ptr(),
                -1,
                &mut rect,
                DT_CENTER | DT_SINGLELINE | DT_VCENTER | prefix,
            );
            Some(0)
        }
        _ => {
            let result = DefWindowProcW(hwnd, msg, wp, lp);
            // The system draws a light line between the bar and the content.
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client);
            let mut origin = POINT { x: 0, y: 0 };
            ClientToScreen(hwnd, &mut origin);
            let top = origin.y - window.top;
            let left = origin.x - window.left;
            let dc = GetWindowDC(hwnd);
            solid(
                dc,
                &RECT {
                    left,
                    top: top - 1,
                    right: left + client.right,
                    bottom: top,
                },
                EDGE,
            );
            ReleaseDC(hwnd, dc);
            Some(result)
        }
    }
}

fn mode(dark: bool, high_contrast: bool) -> Option<i32> {
    (!high_contrast).then_some(if dark { FORCE_DARK } else { FORCE_LIGHT })
}

#[derive(Clone, Copy)]
struct Functions {
    set: unsafe extern "system" fn(i32) -> i32,
    flush: unsafe extern "system" fn(),
}

unsafe fn build() -> Option<u32> {
    #[repr(C)]
    struct Version {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    let ntdll = GetModuleHandleW(w!("ntdll.dll"));
    // Unlike the documented call, this one is not limited by the manifest.
    let get = GetProcAddress(ntdll, c"RtlGetVersion".as_ptr().cast())?;
    let get: unsafe extern "system" fn(*mut Version) -> i32 = std::mem::transmute(get);
    let mut version = Version {
        size: std::mem::size_of::<Version>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    (get(&mut version) >= 0).then_some(version.build)
}

unsafe fn load() -> Option<Functions> {
    if build()? < FIRST_BUILD {
        return None;
    }
    let module = LoadLibraryExW(w!("uxtheme.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    if module.is_null() {
        return None;
    }
    let set = GetProcAddress(module, std::ptr::without_provenance(135))?;
    let flush = GetProcAddress(module, std::ptr::without_provenance(136))?;
    Some(Functions {
        set: std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            unsafe extern "system" fn(i32) -> i32,
        >(set),
        flush: std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            unsafe extern "system" fn(),
        >(flush),
    })
}

fn functions() -> Option<Functions> {
    static FUNCTIONS: OnceLock<Option<Functions>> = OnceLock::new();
    *FUNCTIONS.get_or_init(|| unsafe { load() })
}

/// While it lives, menus that open take the current window's theme.
pub(super) struct Scope(Option<(Functions, i32)>);

impl Scope {
    pub(super) fn new() -> Self {
        Self::of(DARK.with(std::cell::Cell::get))
    }

    fn of(dark: bool) -> Self {
        Self(
            mode(dark, unsafe { bars::high_contrast() })
                .zip(functions())
                .map(|(mode, functions)| unsafe {
                    let previous = (functions.set)(mode);
                    (functions.flush)();
                    (functions, previous)
                }),
        )
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some((functions, previous)) = self.0.take() {
            unsafe {
                (functions.set)(previous);
                (functions.flush)();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_take_the_window_theme_except_in_high_contrast() {
        assert_eq!(mode(true, false), Some(FORCE_DARK));
        assert_eq!(mode(false, false), Some(FORCE_LIGHT));
        assert_eq!(mode(true, true), None);
        assert_eq!(mode(false, true), None);
    }

    #[test]
    fn the_theme_lasts_only_while_the_scope_does() {
        let supported = unsafe { build().is_some_and(|build| build >= FIRST_BUILD) };
        assert_eq!(functions().is_some(), supported);
        let Some(functions) = functions() else {
            return;
        };
        unsafe {
            let initial = (functions.set)(0);
            drop(Scope::of(true));
            assert_eq!((functions.set)(initial), 0);
        }
    }
}
