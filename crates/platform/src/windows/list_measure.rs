//! Time the actual wheel, layout and paint path. DWM statistics on Windows
//! 8.1+ are desktop wide, so keep them separate from window presentations.
use super::*;
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Graphics::Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo},
    System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
};

#[derive(Clone, Copy)]
pub(super) enum Stage {
    Wheel,
    Render,
    Window,
    Area,
    Items,
    Button,
    Buffer,
    Blit,
    Rebind,
    MoveRows,
    Canvas,
    ScrollBuffer,
    Text,
    Icon,
    Panel,
    Thumb,
    Commit,
    Model,
}
const NAMES: [&str; 18] = [
    "wheel",
    "render",
    "window_paint",
    "area_paint",
    "items",
    "button",
    "buffer",
    "blit",
    "rebind",
    "move_rows",
    "canvas",
    "scroll_buffer",
    "text",
    "icon",
    "panel",
    "thumb",
    "commit",
    "model",
];
type Samples = [(u64, Duration); NAMES.len()];
thread_local! {
    static TIMELINE:RefCell<Vec<(&'static str,i64,usize)>>=const {RefCell::new(Vec::new())};
    static TRACK:Cell<bool>=const {Cell::new(false)};
    static COSTS:RefCell<Samples>=const { RefCell::new([(0,Duration::ZERO);NAMES.len()]) };
}

// Sample the same clock as Desktop Duplication. A GDI return only tells
// us when the app finished its work, never when a frame was displayed.
pub(super) fn mark(name: &'static str) {
    if TRACK.get() {
        let mut counter = 0;
        unsafe {
            QueryPerformanceCounter(&mut counter);
        }
        TIMELINE.with_borrow_mut(|log| {
            log.push((name, counter, crate::measured_list_position().unwrap_or(0)))
        });
    }
}

/// Isolate the OS opening transition in a diagnostic run only. Never
/// change process or system animation settings, or use this in official runs.
pub(super) unsafe fn before_show(hwnd: HWND) {
    use windows_sys::Win32::Graphics::Dwm::DWMWA_TRANSITIONS_FORCEDISABLED;
    if TRACK.get() && std::env::var_os("ONBIT_LIST_NO_TRANSITION").is_some() {
        let disable = 1_i32;
        let hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            (&raw const disable).cast(),
            std::mem::size_of_val(&disable) as u32,
        );
        mark(if hr >= 0 {
            "transition_disabled"
        } else {
            "transition_unchanged"
        });
    }
    mark("show_start");
}

pub(super) struct Span(Stage, Instant);
impl Drop for Span {
    fn drop(&mut self) {
        let elapsed = self.1.elapsed();
        COSTS.with_borrow_mut(|costs| {
            let (calls, total) = &mut costs[self.0 as usize];
            *calls += 1;
            *total += elapsed;
        });
    }
}
pub(super) fn span(stage: Stage) -> Option<Span> {
    TRACK.get().then(|| Span(stage, Instant::now()))
}

pub fn measure_list(model: impl Application + 'static, mut probe: Box<dyn crate::ListProbe>) {
    let trace = std::env::var_os("ONBIT_LIST_TRACE").is_some();
    TRACK.set(trace);
    mark("model_ready");
    with_window(model, false, |hwnd| unsafe {
        mark("window_ready");
        let desktop_trace = std::env::var_os("ONBIT_LIST_DESKTOP_TRACE").is_some();
        let mut frequency = 0;
        QueryPerformanceFrequency(&mut frequency);

        let hz = std::env::var("ONBIT_LIST_HZ")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|hz| (1.0..=1000.).contains(hz))
            .unwrap_or(60.);
        let period = Duration::from_secs_f64(1. / hz);
        let mut clock = probe.take_input_clock();
        let mut deadline = Instant::now();
        let mut last = 0;
        let mut vblank = 0;
        let mut remainder = 0.;
        let mut checked_labels = false;
        let mut lines = 3u32;
        SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0);
        let mut msg = MSG::default();
        while IsWindow(hwnd) != 0 {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return;
                }
                process_message(&msg);
            }
            if IsWindow(hwnd) == 0 {
                break;
            }
            if trace {
                TIMELINE.with_borrow_mut(|events| {
                    for (name, ticks, row) in events.drain(..) {
                        probe.milestone(
                            name,
                            (ticks as i128 * 1_000_000 / frequency as i128) as i64,
                            row,
                        );
                    }
                });
                COSTS.with_borrow_mut(|data| {
                    for (name, (calls, elapsed)) in NAMES.into_iter().zip(data.iter_mut()) {
                        if *calls > 0 {
                            probe.stage(name, std::mem::take(calls), std::mem::take(elapsed));
                        }
                    }
                });
            }
            let Some(rows) = probe.tick() else { break };
            if rows != 0 {
                mark("input_start");
            }
            if rows != 0
                && let Some(row) = probe.marker_target()
            {
                crate::list_position(row);
                mark("draw_start");
                in_window(hwnd, || {
                    HOST.with(|host| host.borrow_mut().as_mut().unwrap().render(hwnd))
                });
                UpdateWindow(hwnd);
                mark("paint_return");
            } else if rows == i32::MAX {
                let area = in_window(hwnd, || {
                    HOST.with(|s| s.borrow().as_ref()?.areas.first().map(|a| a.hwnd))
                })
                .flatten();
                if let Some(area) = area {
                    SendMessageW(area, WM_VSCROLL, SB_BOTTOM as usize, 0);
                }
            } else if rows != 0 && lines != 0 {
                let mut rect = RECT::default();
                GetClientRect(hwnd, &mut rect);
                let (width, height) = (rect.right, rect.bottom);
                let mut pt = POINT {
                    x: width / 2,
                    y: height / 2,
                };
                ClientToScreen(hwnd, &mut pt);
                let per_detent = in_window(hwnd, || {
                    HOST.with(|s| {
                        let host = s.borrow();
                        crate::scroll::wheel(&host.as_ref().unwrap().ui.scrolls[0], 1, 1., lines)
                    })
                })
                .unwrap_or_default();
                if per_detent > 0. {
                    let exact = -f64::from(rows) * 48. * 120. / per_detent + remainder;
                    let delta = exact.round() as i16;
                    remainder = exact - f64::from(delta);
                    let wheel = MSG {
                        hwnd,
                        message: WM_MOUSEWHEEL,
                        pt,
                        wParam: (delta as u16 as usize) << 16,
                        lParam: ((pt.x as u16 as usize) | ((pt.y as u16 as usize) << 16)) as isize,
                        ..Default::default()
                    };
                    {
                        let _span = span(Stage::Wheel);
                        process_message(&wheel);
                    }
                    mark("wheel_return");
                    if trace && !checked_labels {
                        checked_labels = true;
                        in_window(hwnd, || {
                            HOST.with_borrow(|slot| {
                                let host = slot.as_ref().unwrap();
                                let mut labels = 0;
                                for child in &host.children {
                                    if host.ui.scroll_of(child.index) != Some(0) {
                                        continue;
                                    }
                                    let expected = wide(control_label(&host.ui, child.index));
                                    let mut buf = vec![0u16; expected.len() + 1];
                                    let n = GetWindowTextW(
                                        child.hwnd,
                                        buf.as_mut_ptr(),
                                        buf.len() as i32,
                                    );
                                    assert_eq!(&buf[..=n as usize], &expected);
                                    assert_eq!(
                                        GetWindowLongPtrW(child.hwnd, GWLP_ID),
                                        (child.index + 100) as isize
                                    );
                                    labels += 1;
                                }
                                eprintln!("Verified native row names and IDs: {labels}");
                            })
                        });
                    }
                }
            }
            // Process pending invalidations before waiting for the next composition.
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    return;
                }
                process_message(&msg);
            }
            if rows != 0 {
                mark("pump_done");
            }
            // Match the comparison driver's absolute schedule. Waiting for
            // a new composition after drawing can cost an extra refresh.
            if let Some(wait) = &mut clock {
                wait();
                mark("clock_wake");
            } else {
                deadline += period;
                std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
                deadline = crate::list_deadline(deadline, Instant::now(), period);
            }
            if !desktop_trace {
                continue;
            }
            let mut info = DWM_TIMING_INFO {
                cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
                ..Default::default()
            };
            if frequency > 0 && DwmGetCompositionTimingInfo(null_mut(), &mut info) >= 0 {
                let t = info.qpcFrameDisplayed;
                let mut now = 0;
                QueryPerformanceCounter(&mut now);
                let us = |q: u64| (q as u128 * 1_000_000 / frequency as u128) as i64;
                if info.qpcVBlank > vblank {
                    vblank = info.qpcVBlank;
                    probe.milestone("dwm_vblank", us(vblank), 0);
                }
                if t > last && t <= now as u64 {
                    last = t;
                    probe.composition(us(t), us(info.qpcRefreshPeriod));
                }
            }
        }
    });
    TRACK.set(false);
    TIMELINE.with_borrow_mut(Vec::clear);
}

#[cfg(test)]
pub(super) fn trace_during(update: impl FnOnce()) -> Vec<&'static str> {
    TIMELINE.with_borrow_mut(Vec::clear);
    TRACK.set(true);
    update();
    TRACK.set(false);
    TIMELINE.with_borrow_mut(|events| events.drain(..).map(|(name, _, _)| name).collect())
}

#[cfg(test)]
pub(super) fn thumb_moves_during(update: impl FnOnce()) -> usize {
    trace_during(update)
        .into_iter()
        .filter(|&name| name == "thumb_move")
        .count()
}
