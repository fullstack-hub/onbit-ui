//! A disabled Rich Edit ignores its background color and paints the light
//! system face, also in the dark theme. Paint that state here with the colors
//! of a disabled single line field.
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;

const EM_GETRECT: u32 = 0x00b2;
const EM_GETLINECOUNT: u32 = 0x00ba;
const EM_LINEINDEX: u32 = 0x00bb;
const EM_LINELENGTH: u32 = 0x00c1;
const EM_GETLINE: u32 = 0x00c4;
const EM_GETFIRSTVISIBLELINE: u32 = 0x00ce;
/// Rich Edit takes a point to fill and the character index.
const EM_POSFROMCHAR: u32 = 0x00d6;

/// Call again when the theme changes: it replaces the colors.
pub(super) unsafe fn attach(hwnd: HWND, theme: onbit_core::Theme) {
    let fill = rgb(theme.fill(editing::field_colors(false).0));
    let ink = rgb(theme.ink(Style::Muted));
    let colors = (u64::from(ink) << 32 | u64::from(fill)) as usize;
    editing::SetWindowSubclass(hwnd, disabled, 5, colors);
}

unsafe extern "system" fn disabled(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    colors: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        editing::RemoveWindowSubclass(hwnd, disabled, id);
    }
    if IsWindowEnabled(hwnd) == 0 {
        match message {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut paint_info = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint_info);
                if !dc.is_null() {
                    paint(hwnd, dc, colors as u64);
                }
                EndPaint(hwnd, &paint_info);
                return 0;
            }
            WM_PRINTCLIENT => {
                paint(hwnd, wp as HDC, colors as u64);
                return 0;
            }
            _ => {}
        }
    }
    let result = editing::DefSubclassProc(hwnd, message, wp, lp);
    // Rich Edit draws these changes without asking for a paint.
    if matches!(message, WM_ENABLE | WM_SETTEXT) {
        InvalidateRect(hwnd, null(), 1);
    }
    result
}

/// The lines where Rich Edit laid them out.
unsafe fn paint(hwnd: HWND, dc: HDC, colors: u64) {
    let saved = SaveDC(dc);
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    SetDCBrushColor(dc, colors as u32);
    FillRect(dc, &client, GetStockObject(DC_BRUSH) as HBRUSH);
    let mut area = RECT::default();
    SendMessageW(hwnd, EM_GETRECT, 0, (&raw mut area) as isize);
    IntersectClipRect(dc, area.left, area.top, area.right, area.bottom);
    let font = in_window(GetAncestor(hwnd, GA_ROOT), || {
        HOST.with(|slot| {
            let host = slot.try_borrow().ok()?;
            Some(host.as_ref()?.font(Style::Body))
        })
    })
    .flatten();
    if let Some(font) = font {
        SelectObject(dc, font as _);
    }
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, (colors >> 32) as u32);
    let first = SendMessageW(hwnd, EM_GETFIRSTVISIBLELINE, 0, 0).max(0) as usize;
    let count = SendMessageW(hwnd, EM_GETLINECOUNT, 0, 0).max(0) as usize;
    for line in first..count {
        let start = SendMessageW(hwnd, EM_LINEINDEX, line, 0);
        if start < 0 {
            break;
        }
        let mut at = POINT::default();
        SendMessageW(hwnd, EM_POSFROMCHAR, (&raw mut at) as usize, start);
        if at.y >= area.bottom {
            break;
        }
        let length = SendMessageW(hwnd, EM_LINELENGTH, start as usize, 0).max(0) as usize;
        let mut text = vec![0u16; length + 2];
        // The first unit tells the control the size of the buffer.
        text[0] = (length + 1).min(usize::from(u16::MAX)) as u16;
        let used = SendMessageW(hwnd, EM_GETLINE, line, text.as_mut_ptr() as isize);
        text.truncate(used.max(0) as usize);
        while matches!(text.last(), Some(&(0x0a | 0x0d))) {
            text.pop();
        }
        if text.is_empty() {
            continue;
        }
        let mut row = RECT {
            left: at.x,
            top: at.y,
            right: area.right,
            bottom: area.bottom,
        };
        DrawTextW(
            dc,
            text.as_ptr(),
            text.len() as i32,
            &mut row,
            DT_SINGLELINE | DT_NOPREFIX | DT_EXPANDTABS,
        );
    }
    RestoreDC(dc, saved);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Model;
    impl Application for Model {
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Disabled text"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            "text"
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.enabled(false, |ui| ui.text_area([0, 0, 180, 120], "Notes", "notes"));
            ui.apply_theme(onbit_core::Theme::from_seed(0x245dd4, true));
            ui
        }
    }

    #[test]
    fn a_disabled_text_area_keeps_the_dark_fill() {
        with_window(Model, false, |_| unsafe {
            let (area, theme) = HOST.with(|slot| {
                let slot = slot.borrow();
                let host = slot.as_ref().unwrap();
                (host.children[0].hwnd, host.ui.theme)
            });
            assert_eq!(IsWindowEnabled(area), 0);
            let mut client = RECT::default();
            GetClientRect(area, &mut client);
            let screen = GetDC(area);
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, client.right, client.bottom);
            let old = SelectObject(dc, bitmap as _);
            SendMessageW(area, WM_PRINTCLIENT, dc as usize, PRF_CLIENT as isize);
            let corner = GetPixel(dc, client.right - 2, client.bottom - 2);
            SelectObject(dc, old);
            DeleteObject(bitmap as _);
            DeleteDC(dc);
            ReleaseDC(area, screen);
            assert_eq!(corner, rgb(theme.fill(editing::field_colors(false).0)));
        });
    }
}
