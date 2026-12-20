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
            let width = width.min(w);
            let height = height.min(h);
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

// Win32 reuses the title fill as weekday text on the month background.
// Use a readable accent for both and the opposite polarity for title text.
fn header(theme: Theme) -> (u32, u32) {
    let dark = theme.is_dark();
    let default = if dark { 0x9dccff } else { 0x1854ac };
    let accent = theme
        .button_colors(Button::Selected)
        .map_or(default, |(_, fg)| fg);
    (accent, if dark { 0x101927 } else { 0xffffff })
}

pub(super) unsafe fn palette(hwnd: HWND, theme: Theme) {
    let dark = theme.is_dark();
    let (accent, title) = header(theme);
    let background = if dark { 0x202a38 } else { 0xffffff };
    for (part, color) in [
        (MCSC_BACKGROUND, background),
        (MCSC_MONTHBK, background),
        (MCSC_TEXT, if dark { 0xf1f5fc } else { 0x182332 }),
        (MCSC_TRAILINGTEXT, if dark { 0x9faec4 } else { 0x606c80 }),
        (MCSC_TITLEBK, accent),
        (MCSC_TITLETEXT, title),
    ] {
        SendMessageW(hwnd, MCM_SETCOLOR, part as usize, rgb(color) as isize);
    }
}

#[test]
fn weekday_color_remains_readable_for_low_contrast_accents() {
    for base in [Theme::Light, Theme::Dark] {
        let bg = if base.is_dark() { 0x202a38 } else { 0xffffff };
        for theme in [base, base.with_colors(bg, 0)] {
            let (weekday, title) = header(theme);
            assert_ne!(weekday, bg);
            assert_ne!(title, weekday);
            assert_eq!(title < weekday, base.is_dark());
        }
    }
}
