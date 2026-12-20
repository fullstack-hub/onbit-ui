#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
use mac as backend;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as backend;
#[cfg(target_os = "linux")]
mod linux;
pub use backend::run;
#[cfg(feature = "diagnostics")]
pub use backend::{benchmark, verify};
#[cfg(target_os = "linux")]
use linux as backend;
mod pointer;
pub mod services;

#[cfg(feature = "diagnostics")]
fn adjacent_calendar_date(date: naru_core::forms::Date) -> naru_core::forms::Date {
    use naru_core::forms::Date;
    let (year, month, day) = (date.year(), date.month(), date.day());
    if day == Date::days_in_month(year, month) {
        Date::new(year, month, day - 1).unwrap()
    } else {
        Date::new(year, month, day + 1).unwrap()
    }
}

#[cfg(feature = "diagnostics")]
mod timing;
