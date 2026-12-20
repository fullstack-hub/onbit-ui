use super::*;
use naru_core::forms::Date;
use windows_sys::Win32::Foundation::SYSTEMTIME;

fn system_time(date: Date) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: date.year(),
        wMonth: u16::from(date.month()),
        wDay: u16::from(date.day()),
        ..Default::default()
    }
}

pub(super) unsafe fn configure(hwnd: HWND, date: Date) {
    let range = [
        system_time(Date::CALENDAR_MIN),
        system_time(Date::CALENDAR_MAX),
    ];
    SendMessageW(
        hwnd,
        MCM_SETRANGE,
        (GDTR_MIN | GDTR_MAX) as usize,
        range.as_ptr() as isize,
    );
    set(hwnd, date);
}

pub(super) unsafe fn value(hwnd: HWND) -> Option<Date> {
    let mut time = SYSTEMTIME::default();
    if SendMessageW(
        hwnd,
        MCM_GETCURSEL,
        0,
        &mut time as *mut SYSTEMTIME as isize,
    ) == 0
    {
        return None;
    }
    Date::new(
        time.wYear,
        time.wMonth.try_into().ok()?,
        time.wDay.try_into().ok()?,
    )
}

pub(super) unsafe fn set(hwnd: HWND, date: Date) {
    let time = system_time(date);
    SendMessageW(hwnd, MCM_SETCURSEL, 0, &time as *const SYSTEMTIME as isize);
}

// The common layout gives us a bounding box. A month control fills surplus
// space with extra months, so measure one month after setting its font.
pub(super) unsafe fn fit(host: &Host, hwnd: HWND, bounds: [i32; 4]) {
    let [x, y, w, h] = bounds.map(|v| host.px(v));
    for style in [Style::Title, Style::Heading, Style::Body] {
        SendMessageW(hwnd, WM_SETFONT, host.font(style) as usize, 0);
        let mut natural = RECT::default();
        if SendMessageW(hwnd, MCM_GETMINREQRECT, 0, (&raw mut natural) as isize) == 0 {
            continue;
        }
        let width = natural.right - natural.left;
        let height = natural.bottom - natural.top;
        if (width <= w && height <= h) || style == Style::Body {
            // The themed month control may ignore WM_SETFONT. Give a single
            // month extra space, while keeping below the two-month threshold.
            let width = (width * 3 / 2).min(w);
            let height = (height * 3 / 2).min(h);
            SetWindowPos(
                hwnd,
                null_mut(),
                x + (w - width) / 2,
                y + (h - height) / 2,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
            break;
        }
    }
}
