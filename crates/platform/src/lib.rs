mod accessibility;
mod bars;
mod content;
#[cfg(any(windows, test))]
#[path = "windows/cursor_pixels.rs"]
mod cursor_pixels;
mod cursor_shapes;
mod dialog;
#[cfg(any(windows, test))]
#[path = "windows/dib.rs"]
mod dib;
#[cfg(any(windows, test))]
#[path = "windows/dispatch.rs"]
mod dispatch;
mod drag;
mod focus;
pub mod fonts;
mod frame;
mod frames;
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod image_test;
mod limits;
#[cfg(any(target_os = "macos", windows))]
const TOOLTIP_DELAY_MS: u32 = 50;
#[cfg(target_os = "macos")]
mod mac;
mod playback;
#[cfg(any(windows, test))]
#[path = "windows/row_reuse.rs"]
mod row_reuse;
#[cfg(any(target_os = "macos", all(target_os = "linux", feature = "gtk4")))]
mod row_slots;
#[cfg(any(windows, test))]
#[path = "windows/scaled_image.rs"]
mod scaled_image;
mod scroll;
mod slide;
mod surface;
mod text_input;
mod window_press;
#[cfg(target_os = "macos")]
use mac as backend;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as backend;
#[cfg(target_os = "linux")]
mod gtk_shared;
#[cfg(all(target_os = "linux", not(feature = "gtk4")))]
mod linux;
#[cfg(all(target_os = "linux", feature = "gtk4"))]
#[path = "linux4/mod.rs"]
mod linux;
mod menu;
#[cfg(any(windows, target_os = "linux", test))]
mod menu_key;
pub use backend::run;
#[cfg(feature = "diagnostics")]
pub use backend::{benchmark, verify};
#[cfg(all(feature = "diagnostics", target_os = "macos"))]
pub use backend::{comparison_wheel, prepare_comparison_window};
#[cfg(all(
    feature = "diagnostics",
    any(not(target_os = "linux"), feature = "gtk4")
))]
pub use backend::{measure_actions, measure_list};

#[cfg(feature = "diagnostics")]
pub trait ListProbe {
    /// Signed rows, zero for idle, i32::MAX for the end, None to stop.
    fn tick(&mut self) -> Option<i32>;
    /// Presentation and sample times on the same monotonic clock, in microseconds.
    fn presented(&mut self, timestamp_us: i64, refresh_interval_us: i64, now_us: i64);
    /// A compositor-wide timestamp cannot prove this window was displayed.
    fn composition(&mut self, _timestamp_us: i64, _refresh_interval_us: i64) {}
    /// Optional common input clock for the Windows comparison drivers.
    /// A wakeup never supplies a presentation timestamp.
    #[cfg(windows)]
    fn take_input_clock(&mut self) -> Option<Box<dyn FnMut() + Send>> {
        None
    }
    /// Windows only. A tag-only baseline has no list to receive wheel input.
    fn marker_target(&self) -> Option<usize> {
        None
    }
    /// CPU-side Windows milestones on the presentation QPC clock (microseconds).
    fn milestone(&mut self, _name: &'static str, _timestamp_us: i64, _row: usize) {}
    /// CPU-side diagnostic spans are never counted as presentations.
    fn stage(&mut self, _name: &'static str, _calls: u64, _elapsed: std::time::Duration) {}
}

/// Keep both Windows list drivers on the original time grid after a
/// delayed wake. Rebasing to "now" can put every subsequent callback
/// on the half-slot rounding boundary of the elapsed-time route.
#[cfg(all(feature = "diagnostics", any(windows, test)))]
#[doc(hidden)]
pub fn list_deadline(
    scheduled: std::time::Instant,
    now: std::time::Instant,
    period: std::time::Duration,
) -> std::time::Instant {
    let late = now.saturating_duration_since(scheduled);
    if late < period {
        return scheduled;
    }
    // The supplied refresh interval is between one millisecond and one second.
    now - std::time::Duration::from_nanos((late.as_nanos() % period.as_nanos()) as u64)
}

#[cfg(all(feature = "diagnostics", test))]
#[test]
fn late_list_callbacks_skip_whole_periods_without_shifting_the_grid() {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let period = Duration::from_nanos(4_166_667);
    for skipped in [0, 1, 2, 37, 240] {
        for jitter in [Duration::ZERO, period / 2, period - Duration::from_nanos(1)] {
            let scheduled = start + period;
            let wake = scheduled + period * skipped + jitter;
            let recovered = list_deadline(scheduled, wake, period);
            assert_eq!(recovered, scheduled + period * skipped);
            assert!(recovered <= wake && recovered + period > wake);
        }
    }
    assert_eq!(list_deadline(start + period, start, period), start + period);
}

#[cfg(feature = "diagnostics")]
thread_local! {
    static LIST_POSITION: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

#[cfg(feature = "diagnostics")]
pub fn list_position(index: usize) {
    LIST_POSITION.set(Some(index));
}

#[cfg(feature = "diagnostics")]
pub fn measured_list_position() -> Option<usize> {
    LIST_POSITION.get()
}
#[cfg(target_os = "linux")]
use linux as backend;
mod field_events;
mod physical_key;
mod pointer;
mod raw_keyboard;
pub mod services;
mod tray;
mod typing;
mod vector;
mod wake;
mod windows_state;

#[cfg(feature = "diagnostics")]
fn adjacent_calendar_date(date: onbit_core::forms::Date) -> onbit_core::forms::Date {
    use onbit_core::forms::Date;
    let (year, month, day) = (date.year(), date.month(), date.day());
    if day == Date::days_in_month(year, month) {
        Date::new(year, month, day - 1).unwrap()
    } else {
        Date::new(year, month, day + 1).unwrap()
    }
}

#[cfg(feature = "diagnostics")]
mod timing;
#[cfg(feature = "diagnostics")]
pub use timing::ActionTiming;

/// Hold native focus while an external screen reader processes each change.
/// This mode never synthesizes speech or invokes announcement services.
#[cfg(feature = "diagnostics")]
fn reader_delay() -> Option<u32> {
    (std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--reader"))).then(|| {
        std::env::var("ONBIT_READER_MS")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(5200)
            .clamp(1500, 30000)
    })
}
#[cfg(feature = "diagnostics")]
fn reader_stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis()
}
// The gallery places its preview after Reset and before the source tabs.
// Keep diagnostics out of the sidebar, toolbar and overview links.
#[cfg(feature = "diagnostics")]
fn preview_controls(ui: &onbit_core::Ui) -> impl Iterator<Item = (usize, &onbit_core::Item)> {
    ui.items
        .iter()
        .enumerate()
        .skip_while(|(_, it)| it.action != "@reset")
        .skip(1)
        .take_while(|(_, it)| it.action != "@rust")
        .filter(|(_, it)| !it.action.is_empty() || matches!(it.kind, onbit_core::Kind::Tree(_)))
}

// --reader defaults to one target per preview. Set ONBIT_READER_FROM
// to a zero-based ordinal to visit it and all remaining preview controls.
#[cfg(feature = "diagnostics")]
fn reader_targets(ui: &onbit_core::Ui) -> std::ops::Range<usize> {
    let start = std::env::var("ONBIT_READER_FROM")
        .ok()
        .map(|s| s.parse().expect("invalid reader ordinal"));
    target_range(preview_controls(ui).count(), start)
}

#[cfg(feature = "diagnostics")]
fn target_range(count: usize, start: Option<usize>) -> std::ops::Range<usize> {
    match start {
        Some(n) => n.min(count)..count,
        None => {
            assert!(count > 0, "missing reader target");
            0..1
        }
    }
}

#[cfg(all(feature = "diagnostics", test))]
#[test]
fn reader_can_visit_remaining_controls_without_repeating_the_first() {
    assert_eq!(target_range(3, None), 0..1);
    assert_eq!(target_range(3, Some(1)), 1..3);
    assert!(target_range(1, Some(1)).is_empty());
    assert_eq!(target_range(14, Some(0)), 0..14);
}

#[cfg(all(feature = "diagnostics", test))]
#[test]
fn focus_probe_skips_chrome_and_display_only_examples() {
    use onbit_core::{Button, Ui};
    let mut ui = Ui::default();
    ui.button(
        [0; 4],
        "Next",
        onbit_core::Action::none().id("@next"),
        Button::Normal,
    );
    assert_eq!(preview_controls(&ui).count(), 0);
    ui.button(
        [0; 4],
        "Reset",
        onbit_core::Action::none().id("@reset"),
        Button::Normal,
    );
    ui.button(
        [0; 4],
        "Rust source",
        onbit_core::Action::none().id("@rust"),
        Button::Normal,
    );
    assert_eq!(preview_controls(&ui).count(), 0);
    ui.items.insert(
        2,
        onbit_core::Item {
            syntax: None,
            centered: false,
            action: "demo".into(),
            handler: onbit_core::Action::none().id("demo"),
            text: "Example".into(),
            kind: onbit_core::Kind::Btn(Button::Plain),
            rect: [0; 4],
        },
    );
    assert_eq!(
        preview_controls(&ui)
            .map(|(_, x)| x.action.as_str())
            .collect::<Vec<_>>(),
        ["demo"]
    );
}

/// GDK button events include the state *before* the press. Suppress both
/// those events and motion with any of the five button masks set.
#[cfg(any(target_os = "linux", test))]
fn tooltip_point(point: Option<(i32, i32)>, event: i32, state: u32) -> Option<(i32, i32)> {
    point.filter(|_| !matches!(event, 4..=7) && state & (0x1f << 8) == 0)
}

#[test]
fn tooltip_follows_hover_but_never_press_or_drag() {
    let first = Some((12, 4));
    let next = Some((44, 4));
    assert_eq!(tooltip_point(first, 10, 0), first);
    assert_eq!(tooltip_point(next, 3, 0), next);
    assert_eq!(tooltip_point(None, 11, 0), None);
    assert_eq!(tooltip_point(first, 4, 0), None);
    for button in 8..=12 {
        assert_eq!(tooltip_point(next, 3, 1 << button), None);
    }
    assert_eq!(tooltip_point(next, 7, 1 << 8), None);
    assert_eq!(tooltip_point(next, 3, 0), next);
}
