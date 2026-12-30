use super::*;
use onbit_core::forms::Date;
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

// WM_SETFONT makes the native control lay out the entire month. Keep
// the minimum sizes of the two optional fonts for this window and DPI.
// Always ask the control itself for the bounds of the chosen font.
#[derive(Default)]
pub(super) struct MonthSizes(std::cell::Cell<[Option<[i32; 2]>; 2]>);

impl MonthSizes {
    pub(super) fn clear(&self) {
        self.0.set([None; 2]);
    }
}

// The common layout gives us a bounding box. A month control fills surplus
// space with extra months, so measure one month after setting its font.
pub(super) unsafe fn fit(host: &Host, hwnd: HWND, [x, y, w, h]: [i32; 4]) {
    let mut sizes = host.month_sizes.0.get();
    let mut current = SendMessageW(hwnd, WM_GETFONT, 0, 0);
    for (i, style) in [Style::Title, Style::Heading, Style::Body]
        .into_iter()
        .enumerate()
    {
        if let Some(Some([width, height])) = sizes.get(i)
            && (*width > w || *height > h)
        {
            continue;
        }
        let font = host.font(style) as isize;
        if font != current {
            SendMessageW(hwnd, WM_SETFONT, font as usize, 0);
            current = font;
        }
        let mut natural = RECT::default();
        if SendMessageW(hwnd, MCM_GETMINREQRECT, 0, (&raw mut natural) as isize) == 0 {
            continue;
        }
        let width = natural.right - natural.left;
        let height = natural.bottom - natural.top;
        if let Some(size) = sizes.get_mut(i) {
            *size = Some([width, height]);
            host.month_sizes.0.set(sizes);
        }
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
            return;
        }
    }
    // Keep a moved control in its requested box if measurement fails.
    SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
}

// Win32 reuses the title fill as weekday text on the month background.
// Use a readable accent for both and the opposite polarity for title text.
fn header(theme: Theme) -> (u32, u32) {
    let accent = theme.ink(Style::Accent);
    (accent, theme.pair(Fill::Blue).1)
}

pub(super) unsafe fn palette(hwnd: HWND, theme: Theme) {
    let (accent, title) = header(theme);
    let background = theme.fill(Fill::Card);
    for (part, color) in [
        (MCSC_BACKGROUND, background),
        (MCSC_MONTHBK, background),
        (MCSC_TEXT, theme.ink(Style::Body)),
        (MCSC_TRAILINGTEXT, theme.ink(Style::Muted)),
        (MCSC_TITLEBK, accent),
        (MCSC_TITLETEXT, title),
    ] {
        SendMessageW(hwnd, MCM_SETCOLOR, part as usize, rgb(color) as isize);
    }
}

#[test]
fn weekday_color_remains_readable_for_low_contrast_accents() {
    for base in [Theme::Light, Theme::Dark] {
        let bg = base.fill(Fill::Card);
        for theme in [base, base.with_colors(bg, 0)] {
            let (weekday, title) = header(theme);
            assert_ne!(weekday, bg);
            assert_ne!(title, weekday);
        }
    }
}
