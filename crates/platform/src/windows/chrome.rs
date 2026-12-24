//! Borderless popups and application content in the title bar. A window with an
//! extended title bar keeps the system's resize borders and hit test codes, so
//! snap layouts, the system menu and double click behave as usual.
use super::*;
use crate::content;
use crate::frame::{self, Caption, FRAME};
use onbit_core::{Popup, TitleBarInsets};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::{
    HiDpi::{GetDpiForMonitor, GetDpiForWindow, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI},
    Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent},
};

/// Pixels of this color are not shown and pass the pointer through.
pub(super) const TRANSPARENT_KEY: u32 = 0x01_00_01;
const NO_FOCUS: windows_sys::core::PCWSTR = w!("OnbitNoFocus");

/// Screen rectangle in physical pixels and the layout scale of a new popup.
pub(super) unsafe fn placement(
    popup: Popup,
    parent: Option<HWND>,
    (w, h): (i32, i32),
) -> ([i32; 4], f64) {
    let per_monitor = popup_scale::per_monitor();
    let mut owner = RECT::default();
    let mut origin = POINT::default();
    if let Some(parent) = parent {
        GetClientRect(parent, &mut owner);
        ClientToScreen(parent, &mut origin);
    } else {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut owner).cast(), 0);
        origin = POINT {
            x: owner.left,
            y: owner.top,
        };
        owner.right -= owner.left;
        owner.bottom -= owner.top;
    }
    let anchor = popup.anchor.filter(|_| parent.is_some()).map(|[x, y]| {
        let parent = parent.unwrap_or(null_mut());
        let shown = per_monitor
            .then(|| popup_scale::display_dpi(parent))
            .flatten();
        let scale = f64::from(shown.unwrap_or_else(|| dpi(parent))) / 96.;
        POINT {
            x: origin.x + (f64::from(x) * scale).round() as i32,
            y: origin.y + (f64::from(y) * scale).round() as i32,
        }
    });
    let target = anchor.unwrap_or(POINT {
        x: origin.x + owner.right / 2,
        y: origin.y + owner.bottom / 2,
    });
    let (mut dx, mut dy) = (96, 96);
    let monitor = MonitorFromPoint(target, MONITOR_DEFAULTTONEAREST);
    if !per_monitor || GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) < 0 {
        dx = GetDpiForSystem();
    }
    let scale = f64::from(dx) / 96.;
    let size = [w, h].map(|v| (f64::from(v) * scale).round() as i32);
    let at = anchor.map_or([target.x - size[0] / 2, target.y - size[1] / 2], |p| {
        [p.x, p.y]
    });
    let areas: Vec<_> = events::monitors().iter().map(|m| m.work_area).collect();
    (frame::anchored(at, size, &areas), scale)
}

pub(super) fn extended_style(popup: Popup) -> u32 {
    let mut style = WS_EX_TOOLWINDOW;
    if popup.always_on_top {
        style |= WS_EX_TOPMOST;
    }
    if popup.transparent {
        style |= WS_EX_LAYERED;
    }
    if !popup.focusable {
        style |= WS_EX_NOACTIVATE;
    }
    style
}

fn transparent() -> bool {
    frame::popup().is_some_and(|popup| popup.transparent)
}

/// The color painted where the view has no item.
pub(super) fn background(ui: &Ui, opaque: Fill) -> Fill {
    if transparent() {
        Fill::Rgb(TRANSPARENT_KEY)
    } else {
        Fill::Rgb(ui.theme.fill(opaque))
    }
}

thread_local! {
    static FOCUS_HOOK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Controls take the focus when clicked, which would activate their window.
unsafe extern "system" fn keep_focus(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HCBT_SETFOCUS as i32 || code == HCBT_ACTIVATE as i32 {
        let root = GetAncestor(wp as HWND, GA_ROOT);
        if !root.is_null() && !GetPropW(root, NO_FOCUS).is_null() {
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

/// Finish a popup or an extended title bar before the window is shown.
pub(super) unsafe fn prepare(hwnd: HWND) {
    // The frame was computed while creating the window, without the request to
    // keep the content, which left the system caption above the application's.
    if extended(hwnd) {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        SetWindowPos(hwnd, null_mut(), 0, 0, 0, 0, flags);
    }
    let Some(popup) = frame::popup() else { return };
    if popup.transparent {
        SetLayeredWindowAttributes(hwnd, rgb(TRANSPARENT_KEY), 0, LWA_COLORKEY);
    }
    if !popup.focusable {
        SetPropW(hwnd, NO_FOCUS, std::ptr::without_provenance_mut(1));
        if !FOCUS_HOOK.get() {
            let hook =
                SetWindowsHookExW(WH_CBT, Some(keep_focus), null_mut(), GetCurrentThreadId());
            FOCUS_HOOK.set(!hook.is_null());
        }
    }
}

unsafe fn dpi(hwnd: HWND) -> u32 {
    match GetDpiForWindow(hwnd) {
        0 => 96,
        dpi => dpi,
    }
}

unsafe fn border(hwnd: HWND) -> i32 {
    let dpi = dpi(hwnd);
    GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
}

/// The content covers the caption. False in fullscreen, which removes it.
pub(super) unsafe fn extended(hwnd: HWND) -> bool {
    FRAME.with(|frame| frame.titled.get())
        && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION
}

unsafe fn buttons(hwnd: HWND) -> Vec<(Caption, [i32; 4])> {
    if !extended(hwnd) {
        return Vec::new();
    }
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    frame::caption_buttons(
        (f64::from(client.right) * 96. / f64::from(dpi(hwnd))).round() as i32,
        FRAME.with(|frame| frame.height.get()),
        style & WS_MINIMIZEBOX != 0,
        style & WS_MAXIMIZEBOX != 0,
    )
}

fn hit_code(caption: Caption) -> u32 {
    match caption {
        Caption::Minimize => HTMINBUTTON,
        Caption::Maximize => HTMAXBUTTON,
        Caption::Close => HTCLOSE,
    }
}

pub(super) unsafe fn sync_title(host: &mut Host, hwnd: HWND) {
    let Some(bar) = frame::title_bar(&**host.app.get_mut()) else {
        return;
    };
    let insets = if extended(hwnd) {
        TitleBarInsets {
            left: 0,
            right: buttons(hwnd).len() as i32 * frame::CAPTION_WIDTH,
            height: bar.height,
        }
    } else {
        TitleBarInsets::default()
    };
    if frame::insets(&mut **host.app.get_mut(), insets) {
        content::request_redraw();
    }
}

/// Give the caption of Windows 11 the color of the window. Older versions
/// refuse these attributes and keep their caption. A hidden title is painted
/// in the caption color, so the window keeps it for the taskbar.
pub(super) unsafe fn sync_blend(host: &mut Host, hwnd: HWND) {
    let Some(blend) = frame::blend_change(&**host.app.get_mut(), host.ui.theme) else {
        return;
    };
    let ink = if blend.hide_title {
        blend.background
    } else {
        blend.ink
    };
    // DWMWA_CAPTION_COLOR and DWMWA_TEXT_COLOR
    for (attribute, color) in [(35, blend.background), (36, ink)] {
        let color = rgb(color);
        DwmSetWindowAttribute(hwnd, attribute, std::ptr::from_ref(&color).cast(), 4);
    }
}

pub(super) unsafe fn paint(host: &Host, hwnd: HWND, dc: HDC) {
    let buttons = buttons(hwnd);
    if buttons.is_empty() {
        return;
    }
    let scale = f64::from(dpi(hwnd)) / 96.;
    let px = |v: i32| (f64::from(v) * scale).round() as i32;
    let (hot, pressed) = FRAME.with(|frame| (frame.hot.get(), frame.pressed.get()));
    let font = CreateFontW(
        -px(10),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        w!("Segoe MDL2 Assets"),
    );
    let previous = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    for (caption, [x, y, w, h]) in buttons {
        let mut rect = RECT {
            left: px(x),
            top: px(y),
            right: px(x + w),
            bottom: px(y + h),
        };
        let code = hit_code(caption);
        let lit = hot == code && (pressed == 0 || pressed == code);
        let close = caption == Caption::Close;
        if lit {
            let fill = if close {
                Fill::Rgb(0xc42b1c)
            } else {
                Fill::Rgb(host.ui.theme.fill(Fill::SurfaceContainer))
            };
            FillRect(dc, &rect, host.brush(fill));
        }
        SetTextColor(
            dc,
            rgb(if lit && close {
                0xffffff
            } else {
                host.ui.theme.ink(Style::Body)
            }),
        );
        let glyph = match caption {
            Caption::Minimize => 0xe921,
            Caption::Maximize if IsZoomed(hwnd) != 0 => 0xe923,
            Caption::Maximize => 0xe922,
            Caption::Close => 0xe8bb,
        };
        DrawTextW(
            dc,
            [glyph, 0].as_ptr(),
            1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
    SelectObject(dc, previous);
    DeleteObject(font);
}

unsafe fn repaint_buttons(hwnd: HWND) {
    let scale = f64::from(dpi(hwnd)) / 96.;
    for (_, [x, y, w, h]) in buttons(hwnd) {
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        let rect = RECT {
            left: px(x),
            top: px(y),
            right: px(x + w),
            bottom: px(y + h),
        };
        InvalidateRect(hwnd, &rect, 1);
    }
}

fn set_hot(code: u32) -> bool {
    FRAME.with(|frame| frame.hot.replace(code) != code)
}

unsafe fn hit_test(hwnd: HWND, lp: LPARAM) -> u32 {
    let mut point = POINT {
        x: lp as i16 as i32,
        y: (lp >> 16) as i16 as i32,
    };
    ScreenToClient(hwnd, &mut point);
    let scale = f64::from(dpi(hwnd)) / 96.;
    if extended(hwnd) {
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        let edge = border(hwnd);
        // The top resize border went away with the caption.
        if style & WS_THICKFRAME != 0 && IsZoomed(hwnd) == 0 && point.y < edge {
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client);
            return if point.x < edge * 2 {
                HTTOPLEFT
            } else if point.x >= client.right - edge * 2 {
                HTTOPRIGHT
            } else {
                HTTOP
            };
        }
    }
    let x = (f64::from(point.x) / scale).floor() as i32;
    let y = (f64::from(point.y) / scale).floor() as i32;
    for (caption, [a, b, w, h]) in buttons(hwnd) {
        if x >= a && y >= b && x < a + w && y < b + h {
            return hit_code(caption);
        }
    }
    let drags = HOST.with(|slot| {
        slot.try_borrow()
            .ok()
            .is_some_and(|host| host.as_ref().is_some_and(|host| host.ui.drags_window(x, y)))
    });
    if drags { HTCAPTION } else { HTCLIENT }
}

fn is_button(code: u32) -> bool {
    matches!(code, HTMINBUTTON | HTMAXBUTTON | HTCLOSE)
}

/// Ask a popup to close after the current message.
unsafe fn dismiss(hwnd: HWND) {
    if IsWindowVisible(hwnd) != 0 {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
}

/// A button went down in the current window.
pub(super) unsafe fn pressed() {
    WINDOWS.with(|windows| {
        for id in windows.dismissed_by(Some(windows.current())) {
            if let Some(native) = windows.native(id) {
                dismiss(native as HWND);
            }
        }
    });
}

/// Popups close with the window that opened them.
pub(super) unsafe fn close_owned() {
    let owned: Vec<_> = WINDOWS.with(|windows| {
        windows
            .owned(windows.current())
            .into_iter()
            .filter_map(|id| windows.native(id))
            .collect()
    });
    for hwnd in owned {
        DestroyWindow(hwnd as HWND);
    }
}

fn dismissible() -> bool {
    frame::popup().is_some_and(|popup| popup.close_on_outside_click)
        && crate::dialog::open().is_none()
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    match msg {
        WM_NCCALCSIZE if wp != 0 && extended(hwnd) => {
            let params = lp as *mut NCCALCSIZE_PARAMS;
            let top = (*params).rgrc[0].top;
            let result = DefWindowProcW(hwnd, msg, wp, lp);
            // A maximized window hangs over the display by its border.
            let inset = if IsZoomed(hwnd) != 0 { border(hwnd) } else { 0 };
            (*params).rgrc[0].top = top + inset;
            Some(result)
        }
        WM_NCHITTEST => {
            let result = DefWindowProcW(hwnd, msg, wp, lp);
            Some(if result == HTCLIENT as LRESULT {
                hit_test(hwnd, lp) as LRESULT
            } else {
                result
            })
        }
        WM_NCMOUSEMOVE if extended(hwnd) => {
            let code = wp as u32;
            if set_hot(if is_button(code) { code } else { 0 }) {
                repaint_buttons(hwnd);
            }
            let mut leave = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut leave);
            None
        }
        WM_NCMOUSELEAVE | WM_MOUSEMOVE if extended(hwnd) => {
            FRAME.with(|frame| frame.pressed.set(0));
            if set_hot(0) {
                repaint_buttons(hwnd);
            }
            None
        }
        // The default procedure would draw the classic caption buttons.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if extended(hwnd) && is_button(wp as u32) => {
            FRAME.with(|frame| frame.pressed.set(wp as u32));
            repaint_buttons(hwnd);
            Some(0)
        }
        WM_NCLBUTTONUP if extended(hwnd) && is_button(wp as u32) => {
            let code = wp as u32;
            if FRAME.with(|frame| frame.pressed.replace(0)) == code {
                let command = match code {
                    HTMINBUTTON => SC_MINIMIZE,
                    HTMAXBUTTON if IsZoomed(hwnd) != 0 => SC_RESTORE,
                    HTMAXBUTTON => SC_MAXIMIZE,
                    _ => SC_CLOSE,
                };
                PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, 0);
            }
            repaint_buttons(hwnd);
            Some(0)
        }
        WM_SIZE if extended(hwnd) => {
            InvalidateRect(hwnd, null(), 1);
            None
        }
        WM_MOUSEACTIVATE if frame::popup().is_some_and(|popup| !popup.focusable) => {
            Some(MA_NOACTIVATE as LRESULT)
        }
        WM_ACTIVATE if wp & 0xffff == 0 && dismissible() => {
            let next = lp as HWND;
            let kept = WINDOWS.with(|windows| {
                windows
                    .id_for_native(next as usize)
                    .is_some_and(|next| windows.within(next, windows.current()))
            });
            if !kept {
                dismiss(hwnd);
            }
            None
        }
        WM_ACTIVATEAPP if wp == 0 && dismissible() => {
            dismiss(hwnd);
            None
        }
        WM_DESTROY => {
            RemovePropW(hwnd, NO_FOCUS);
            None
        }
        _ => None,
    }
}
