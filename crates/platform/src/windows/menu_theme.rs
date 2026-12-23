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
pub(super) fn rendered(dark: bool) {
    DARK.with(|cell| cell.set(dark));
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
