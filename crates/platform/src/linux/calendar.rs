use super::*;
use onbit_core::forms::Date;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_calendar_new() -> Ptr;
    fn gtk_calendar_select_month(widget: Ptr, month: u32, year: u32);
    fn gtk_calendar_select_day(widget: Ptr, day: u32);
    fn gtk_calendar_get_date(widget: Ptr, year: *mut u32, month: *mut u32, day: *mut u32);
}

pub(super) unsafe fn create(date: Date) -> Ptr {
    let widget = gtk_calendar_new();
    set(widget, date);
    g_signal_connect_data(
        widget,
        c"day-selected".as_ptr(),
        clicked as *const c_void,
        null_mut(),
        null_mut(),
        0,
    );
    widget
}

pub(super) unsafe fn value(widget: Ptr) -> Option<Date> {
    let (mut year, mut month, mut day) = (0, 0, 0);
    gtk_calendar_get_date(widget, &mut year, &mut month, &mut day);
    Date::new(
        year.try_into().ok()?,
        (month + 1).try_into().ok()?,
        day.try_into().ok()?,
    )
}

pub(super) unsafe fn set(widget: Ptr, date: Date) {
    if value(widget)
        .is_none_or(|previous| (previous.year(), previous.month()) != (date.year(), date.month()))
    {
        gtk_calendar_select_month(widget, u32::from(date.month() - 1), u32::from(date.year()));
    }
    gtk_calendar_select_day(widget, u32::from(date.day()));
}
