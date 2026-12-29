use super::*;
use onbit_core::forms::Date;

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
    states::cell_label(view, &ns(label));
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

// NSDatePicker draws its grid at its intrinsic size. Center without scaling.
pub(super) unsafe fn fit(view: Id, rect: NSRect) {
    let size: NSSize = msg_send![view, fittingSize];
    if size.width <= 0. || size.height <= 0. {
        return;
    }
    let frame = frame(
        rect.origin.x + (rect.size.width - size.width) / 2.,
        rect.origin.y + (rect.size.height - size.height) / 2.,
        size.width,
        size.height,
    );
    let _: () = msg_send![view,setFrame:frame];
}

#[test]
fn calendar_exposes_its_label_on_the_editable_element() {
    autoreleasepool(|_| unsafe {
        let date = Date::new(2024, 2, 29).unwrap();
        let view = create(frame(0., 0., 140., 30.), "출발일", date, null_mut());
        let target = controls::exposed(view);
        let label: *const NSString = msg_send![target, accessibilityLabel];
        assert_eq!(
            label.as_ref().map(ToString::to_string).as_deref(),
            Some("출발일")
        );
        assert_eq!(value(view), Some(date));
    })
}
