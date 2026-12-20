use super::*;
use naru_core::forms::Date;

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    static NSCalendarIdentifierGregorian: *const NSString;
}

pub(super) unsafe fn create(rect: NSRect, label: &str, date: Date, target: Id) -> Id {
    let view = make(class!(NSDatePicker), rect);
    let _: () = msg_send![view,setDatePickerStyle:1_usize];
    let _: () = msg_send![view,setDatePickerElements:0x00e0_usize];
    let zone: Id = msg_send![class!(NSTimeZone),timeZoneForSecondsFromGMT:0_isize];
    let calendar: Id =
        msg_send![class!(NSCalendar),calendarWithIdentifier:NSCalendarIdentifierGregorian];
    let _: () = msg_send![calendar,setTimeZone:zone];
    let _: () = msg_send![view,setCalendar:calendar];
    let _: () = msg_send![view,setTimeZone:zone];
    let _: () = msg_send![view,setMinDate:from_civil(calendar,Date::CALENDAR_MIN)];
    let _: () = msg_send![view,setMaxDate:from_civil(calendar,Date::CALENDAR_MAX)];
    let _: () = msg_send![view,setTarget:target];
    let _: () = msg_send![view,setAction:sel!(activate:)];
    let _: () = msg_send![view,setAccessibilityLabel:&*ns(label)];
    set(view, date);
    view
}

unsafe fn from_civil(calendar: Id, date: Date) -> Id {
    msg_send![calendar,dateWithEra:1_isize, year:date.year() as isize,
        month:isize::from(date.month()), day:isize::from(date.day()),
        hour:0_isize, minute:0_isize, second:0_isize, nanosecond:0_isize]
}

pub(super) unsafe fn set(view: Id, date: Date) {
    let calendar: Id = msg_send![view, calendar];
    let _: () = msg_send![view,setDateValue:from_civil(calendar,date)];
}

pub(super) unsafe fn value(view: Id) -> Option<Date> {
    let calendar: Id = msg_send![view, calendar];
    let date: Id = msg_send![view, dateValue];
    let unit = (1_usize << 2) | (1 << 3) | (1 << 4);
    let components: Id = msg_send![calendar,components:unit, fromDate:date];
    let year: isize = msg_send![components, year];
    let month: isize = msg_send![components, month];
    let day: isize = msg_send![components, day];
    Date::new(
        year.try_into().ok()?,
        month.try_into().ok()?,
        day.try_into().ok()?,
    )
}

// NSDatePicker draws its grid at its intrinsic size. Match its coordinate
// space to the available frame so AppKit also scales native hit testing.
pub(super) unsafe fn fit(view: Id, rect: NSRect) {
    let size: NSSize = msg_send![view, fittingSize];
    if size.width <= 0. || size.height <= 0. {
        return;
    }
    let scale = (rect.size.width / size.width)
        .min(rect.size.height / size.height)
        .min(1.5);
    if scale <= 1. {
        return;
    }
    let width = size.width * scale;
    let height = size.height * scale;
    let frame = frame(
        rect.origin.x + (rect.size.width - width) / 2.,
        rect.origin.y + (rect.size.height - height) / 2.,
        width,
        height,
    );
    let _: () = msg_send![view,setFrame:frame];
    let _: () = msg_send![view,setBoundsSize:size];
}
