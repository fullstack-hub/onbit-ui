//! The caret area for the candidate window, the selection inside a composition,
//! the layout text of a key and consecutive clicks.
use super::*;
use crate::text_input::{Clicks, key_text, utf16_range};
use std::ops::Range;
use windows_sys::Win32::UI::{
    HiDpi::GetSystemMetricsForDpi,
    Input::{
        Ime::{
            ATTR_TARGET_CONVERTED, ATTR_TARGET_NOTCONVERTED, CANDIDATEFORM, CFS_DEFAULT,
            CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, GCS_COMPATTR, GCS_CURSORPOS,
            ImmGetCandidateWindow, ImmGetCompositionWindow, ImmSetCandidateWindow,
            ImmSetCompositionWindow,
        },
        KeyboardAndMouse::{
            GetDoubleClickTime, GetKeyboardLayout, HKL, MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW,
            ToUnicodeEx, VK_CAPITAL, VK_LCONTROL, VK_NUMLOCK, VK_RMENU,
        },
    },
    WindowsAndMessaging::{SM_CXDOUBLECLK, SM_CYDOUBLECLK},
};

#[derive(Default)]
pub(super) struct State {
    clicks: Clicks,
    /// The caret rectangle now set on the input context, in pixels.
    area: Option<[i32; 4]>,
    /// What the context held before, to give back to native editors.
    saved: Option<(COMPOSITIONFORM, CANDIDATEFORM)>,
}

#[derive(Clone, Copy, Default)]
struct Keys {
    shift: bool,
    caps: bool,
    num: bool,
    alt_gr: bool,
}

pub(super) unsafe fn key_value(virtual_key: u16, scan: u16) -> Option<String> {
    let down = |key: u16| GetKeyState(i32::from(key)) < 0;
    let toggled = |key: u16| GetKeyState(i32::from(key)) & 1 != 0;
    translate(
        virtual_key,
        scan,
        Keys {
            shift: down(VK_SHIFT),
            caps: toggled(VK_CAPITAL),
            num: toggled(VK_NUMLOCK),
            alt_gr: down(VK_RMENU) && down(VK_CONTROL),
        },
        GetKeyboardLayout(0),
    )
}

/// `scan` holds the extended key flag in its ninth bit.
unsafe fn translate(mut virtual_key: u16, scan: u16, keys: Keys, layout: HKL) -> Option<String> {
    if virtual_key == VK_PACKET {
        return None;
    }
    if virtual_key == VK_PROCESSKEY {
        // The input method hides the key while it composes.
        let extended = if scan & 0x100 != 0 { 0xe000 } else { 0 };
        let code = u32::from(scan & 0xff) | extended;
        virtual_key = MapVirtualKeyExW(code, MAPVK_VSC_TO_VK_EX, layout) as u16;
    }
    let mut state = [0u8; 256];
    let mut set = |key: u16, value: u8| state[usize::from(key)] = value;
    set(VK_SHIFT, if keys.shift { 0x80 } else { 0 });
    set(VK_CAPITAL, u8::from(keys.caps));
    set(VK_NUMLOCK, u8::from(keys.num));
    if keys.alt_gr {
        for key in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
            set(key, 0x80);
        }
    }
    let mut units = [0u16; 8];
    // Flag 4 leaves the keyboard state, including a pending dead key, alone.
    let count = ToUnicodeEx(
        u32::from(virtual_key),
        u32::from(scan & 0xff),
        state.as_ptr(),
        units.as_mut_ptr(),
        units.len() as i32,
        4,
        layout,
    );
    if count == 0 && keys.alt_gr {
        let keys = Keys {
            alt_gr: false,
            ..keys
        };
        return translate(virtual_key, scan, keys, layout);
    }
    // A dead key returns -1 and writes its spacing accent.
    let length = if count < 0 { 1 } else { count as usize };
    let text = String::from_utf16_lossy(units.get(..length.min(units.len()))?);
    key_text(&text).map(String::from)
}

pub(super) unsafe fn click_count(
    state: &mut State,
    button: u8,
    time: u32,
    at: POINT,
    dpi: u32,
) -> u32 {
    // The metric is the width of a rectangle centered on the previous press.
    let half = |metric| (GetSystemMetricsForDpi(metric, dpi).max(0) / 2) as u32;
    state.clicks.press(
        button,
        time,
        (at.x, at.y),
        GetDoubleClickTime(),
        (half(SM_CXDOUBLECLK), half(SM_CYDOUBLECLK)),
    )
}

/// The clause being converted, or the caret, inside `preedit`.
pub(super) unsafe fn selection(hwnd: HWND, preedit: &str) -> Range<usize> {
    let handle = ImmGetContext(hwnd);
    if handle.is_null() {
        return preedit.len()..preedit.len();
    }
    let cursor = ImmGetCompositionStringW(handle, GCS_CURSORPOS, null_mut(), 0).max(0) & 0xffff;
    let size = ImmGetCompositionStringW(handle, GCS_COMPATTR, null_mut(), 0).max(0);
    let mut attributes = vec![0u8; size as usize];
    let read = ImmGetCompositionStringW(
        handle,
        GCS_COMPATTR,
        attributes.as_mut_ptr().cast(),
        size as u32,
    );
    attributes.truncate(read.max(0) as usize);
    ImmReleaseContext(hwnd, handle);
    let (start, length) = target(&attributes).unwrap_or((cursor as usize, 0));
    utf16_range(preedit, start, length)
}

fn target(attributes: &[u8]) -> Option<(usize, usize)> {
    let converting = |a: &u8| {
        let a = u32::from(*a);
        a == ATTR_TARGET_CONVERTED || a == ATTR_TARGET_NOTCONVERTED
    };
    let start = attributes.iter().position(converting)?;
    let length = attributes[start..]
        .iter()
        .take_while(|a| converting(a))
        .count();
    Some((start, length))
}

/// Put the input method at the application's caret while the window itself has
/// keyboard focus. Controls share this input context, so give it back after.
pub(super) unsafe fn sync(hwnd: HWND) {
    super::raw::sync(hwnd);
    if crate::raw_keyboard::applied() {
        return;
    }
    if INPUT.with(|s| s.borrow().is_none()) || GetFocus() != hwnd {
        return;
    }
    let Some((area, scale)) = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let area = host.app.try_borrow().ok()?.ime_cursor_area();
        Some((area, f64::from(window_dpi(hwnd)) / 96.))
    }) else {
        return;
    };
    let area = area.map(|rect| rect.map(|v| (f64::from(v) * scale).round() as i32));
    apply(hwnd, area);
}

/// Give the context that the window shares with its controls back before the
/// window leaves it, and set the caret again when it returns.
pub(super) unsafe fn release(hwnd: HWND) {
    apply(hwnd, None);
    INPUT.with(|s| {
        if let Some(input) = s.borrow_mut().as_mut() {
            input.text.area = None;
        }
    });
}

unsafe fn apply(hwnd: HWND, area: Option<[i32; 4]>) {
    let Some((previous, saved)) = INPUT.with(|s| {
        let mut input = s.borrow_mut();
        let state = &mut input.as_mut()?.text;
        Some((std::mem::replace(&mut state.area, area), state.saved))
    }) else {
        return;
    };
    // Without an area, a saved context still has to be restored.
    if previous == area && (area.is_some() || saved.is_none()) {
        return;
    }
    let handle = ImmGetContext(hwnd);
    if handle.is_null() {
        return;
    }
    match area {
        Some([x, y, width, height]) => {
            if saved.is_none() {
                let mut composition = COMPOSITIONFORM::default();
                if ImmGetCompositionWindow(handle, &mut composition) == 0 {
                    composition.dwStyle = CFS_DEFAULT;
                }
                let mut candidate = CANDIDATEFORM::default();
                if ImmGetCandidateWindow(handle, 0, &mut candidate) == 0 {
                    candidate.dwStyle = CFS_DEFAULT;
                }
                remember(Some((composition, candidate)));
            }
            let rect = RECT {
                left: x,
                top: y,
                right: x + width.max(1),
                bottom: y + height.max(1),
            };
            ImmSetCompositionWindow(
                handle,
                &COMPOSITIONFORM {
                    dwStyle: CFS_POINT,
                    ptCurrentPos: POINT { x, y },
                    rcArea: rect,
                },
            );
            ImmSetCandidateWindow(
                handle,
                &CANDIDATEFORM {
                    dwIndex: 0,
                    dwStyle: CFS_EXCLUDE,
                    ptCurrentPos: POINT { x, y: rect.bottom },
                    rcArea: rect,
                },
            );
        }
        None => {
            if let Some((composition, candidate)) = saved {
                ImmSetCompositionWindow(handle, &composition);
                ImmSetCandidateWindow(handle, &candidate);
                remember(None);
            }
        }
    }
    ImmReleaseContext(hwnd, handle);
}

fn remember(saved: Option<(COMPOSITIONFORM, CANDIDATEFORM)>) {
    INPUT.with(|s| {
        if let Some(input) = s.borrow_mut().as_mut() {
            input.text.saved = saved;
        }
    });
}

pub(super) unsafe fn message(hwnd: HWND, message: u32) {
    match message {
        WM_KILLFOCUS => apply(hwnd, None),
        // A new composition may follow a change to the shared context.
        WM_IME_STARTCOMPOSITION => {
            INPUT.with(|s| {
                if let Some(input) = s.borrow_mut().as_mut() {
                    input.text.area = None;
                }
            });
        }
        WM_SETFOCUS => sync(hwnd),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayoutList, LoadKeyboardLayoutW, UnloadKeyboardLayout, VK_OEM_7,
    };

    const KLF_NOTELLSHELL: u32 = 0x80;

    unsafe fn loaded() -> Vec<HKL> {
        let mut layouts = vec![null_mut(); 64];
        let count = GetKeyboardLayoutList(64, layouts.as_mut_ptr());
        layouts.truncate(count.max(0) as usize);
        layouts
    }

    unsafe fn load(id: &str) -> HKL {
        let id: Vec<u16> = id.encode_utf16().chain([0]).collect();
        let layout = LoadKeyboardLayoutW(id.as_ptr(), KLF_NOTELLSHELL);
        assert!(!layout.is_null());
        layout
    }

    #[test]
    fn layout_text_ignores_control_and_alt_and_keeps_dead_keys() {
        let shift = Keys {
            shift: true,
            ..Keys::default()
        };
        let alt_gr = Keys {
            alt_gr: true,
            ..Keys::default()
        };
        unsafe {
            let before = loaded();
            // Korean types Latin letters here; the input method composes later.
            for id in ["00000409", "00000412"] {
                let layout = load(id);
                let key = |vk, scan, keys| translate(vk, scan, keys, layout);
                assert_eq!(key(0x43, 0x2e, Keys::default()).as_deref(), Some("c"));
                assert_eq!(key(0x43, 0x2e, shift).as_deref(), Some("C"));
                assert_eq!(
                    key(VK_PROCESSKEY, 0x2e, Keys::default()).as_deref(),
                    Some("c")
                );
                // Right Alt and Control type nothing new on these layouts.
                assert_eq!(key(0x43, 0x2e, alt_gr).as_deref(), Some("c"));
                assert_eq!(key(0x0d, 0x1c, Keys::default()), None);
                assert_eq!(key(0x25, 0x14b, Keys::default()), None);
            }
            // US International has a dead acute on the quote key.
            let layout = load("00020409");
            let dead = translate(VK_OEM_7, 0x28, Keys::default(), layout);
            assert_eq!(dead.as_deref(), Some("'"));
            // Leave a real dead key pending and check that reading keeps it.
            let state = [0u8; 256];
            let mut units = [0u16; 8];
            let type_key = |vk: u32, units: &mut [u16; 8]| {
                ToUnicodeEx(vk, 0, state.as_ptr(), units.as_mut_ptr(), 8, 0, layout)
            };
            assert_eq!(type_key(u32::from(VK_OEM_7), &mut units), -1);
            let pending = translate(0x45, 0x12, Keys::default(), layout);
            assert_eq!(type_key(0x45, &mut units), 1);
            assert_eq!(char::from_u32(u32::from(units[0])), Some('é'));
            // Windows composes with the pending key without consuming it.
            assert_eq!(pending.as_deref(), Some("é"));
            for layout in loaded() {
                if !before.contains(&layout) {
                    UnloadKeyboardLayout(layout);
                }
            }
        }
    }

    #[test]
    fn the_converting_clause_is_the_selection() {
        assert_eq!(target(&[0, 0]), None);
        assert_eq!(target(&[2, 1, 1, 2]), Some((1, 2)));
        assert_eq!(target(&[3]), Some((0, 1)));
    }
}
