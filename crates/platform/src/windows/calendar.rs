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
