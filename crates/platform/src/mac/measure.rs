//! Development-only measurement of AppKit target/action delivery and submission.
//! These timings exclude physical input, WindowServer composition and scanout.
use super::*;
use objc2_foundation::NSRange;
use std::time::Instant;

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    static mach_task_self_: u32;
    fn task_info(task: u32, flavor: i32, data: *mut i32, count: *mut u32) -> i32;
    fn clock_gettime_nsec_np(clock: i32) -> u64;
}

// mach/task_info.h TASK_POWER_INFO_V2 starts with six u64 CPU counters,
// followed by task_gpu_utilisation. Keep the raw unit and report unavailable
// separately. This counter cannot include work charged to WindowServer.
fn gpu() -> Option<u64> {
    let mut data = [0u64; 16];
    let mut count = 32;
    let rc = unsafe { task_info(mach_task_self_, 26, data.as_mut_ptr().cast(), &mut count) };
    (rc == 0 && count >= 14).then_some(data[6])
}
pub(super) unsafe fn flush(window: Id) {
    let _: () = msg_send![window, displayIfNeeded];
    let _: () = msg_send![class!(CATransaction), flush];
}
// Both list engines use top-left desktop coordinates in points. The first
// screen is the primary one. Keep the normal AppKit margins for chrome so
// a short virtual display cannot silently change the measured wheel delta.
fn fitting_screen(
    screens: &[Monitor],
    (w, h): (i32, i32),
    target: Option<i64>,
) -> Option<(&Monitor, [i32; 2])> {
    screens
        .iter()
        .filter(|m| target.is_none_or(|id| m.id == id))
        .find_map(|m| {
            let [x, y, width, height] = m.work_area;
            (w > 0 && h > 0 && width - 20 >= w && height - 48 >= h)
                .then(|| (m, [x + (width - w) / 2, y + (height - h) / 2]))
        })
}

thread_local! {
    // CPUI creates the window after accepting the position. Check the actual
    // display before the first wheel event, outside the steady-state loop.
    static TARGET: std::cell::Cell<Option<(i64,f32)>> = const { std::cell::Cell::new(None) };
}

pub(super) unsafe fn on_target(window: Id) -> bool {
    let Some((wanted, backing)) = TARGET.get() else {
        return true;
    };
    let screen: Id = msg_send![window, screen];
    if screen.is_null() {
        return false;
    }
    let info: Id = msg_send![screen, deviceDescription];
    let number: Id = msg_send![info,objectForKey:&*ns("NSScreenNumber")];
    if number.is_null() {
        return false;
    }
    let actual: u32 = msg_send![number, unsignedIntValue];
    let scale: f64 = msg_send![window, backingScaleFactor];
    if i64::from(actual) != wanted || scale != f64::from(backing) {
        return false;
    }
    eprintln!("measured window screen={actual} backing_scale={scale}");
    TARGET.set(None);
    true
}

/// Placement for the external engine and the native diagnostic, in points.
pub(super) fn comparison_origin(size: (i32, i32)) -> Option<[i32; 2]> {
    let _mtm = MainThreadMarker::new()?;
    autoreleasepool(|_| unsafe {
        let screens = events::monitors();
        // A virtual display can become primary or change size between
        // runs. Never fall back to a different display when one was named.
        let target = match std::env::var_os("ONBIT_MEASURE_SCREEN") {
            None => None,
            Some(raw) => match raw.to_str().and_then(|s| s.parse::<i64>().ok()) {
                Some(id) => Some(id),
                None => {
                    eprintln!("ONBIT_MEASURE_SCREEN expects a numeric AppKit screen ID");
                    return None;
                }
            },
        };
        let (m, origin) = fitting_screen(&screens, size, target)?;
        eprintln!(
            "measurement screen={} work_area={:?} backing_scale={} content={size:?} origin={origin:?}",
            m.id, m.work_area, m.scale
        );
        TARGET.set(Some((m.id, m.scale)));
        Some(origin)
    })
}

pub(super) unsafe fn measured_host(model: impl Application + 'static) -> Option<(Host, Placement)> {
    let size @ (w, h) = model.size();
    let Some([x, y]) = comparison_origin(size) else {
        eprintln!("no display fits an unscaled {w} x {h} measurement window");
        return None;
    };
    let (mut host, mut placement) = make_host(Box::new(model), None);
    // The regular app starts scaled to the active screen. Set the actual
    // content size before creating any controls, even if the target display
    // is different. The placement in prepare_window also moves the frame.
    if host.scale != 1. {
        host.scale = 1.;
        let _: () = msg_send![host.window,setContentSize:NSSize::new(w.into(),h.into())];
    }
    placement.bounds = Some([x, y, w, h]);
    Some((host, placement))
}

pub(super) unsafe fn full_size(window: Id, size: (i32, i32)) -> bool {
    if !on_target(window) {
        eprintln!("measurement window is on a different display");
        return false;
    }
    let content: Id = msg_send![window, contentView];
    let frame: NSRect = msg_send![content, frame];
    let bounds: NSRect = msg_send![content, bounds];
    let expected = NSSize::new(size.0.into(), size.1.into());
    if frame.size != expected || bounds.size != expected {
        eprintln!(
            "unexpected measurement size: frame={:?} bounds={:?} expected={expected:?}",
            frame.size, bounds.size
        );
        return false;
    }
    true
}

#[test]
fn fixed_measurements_use_the_first_screen_that_fits_without_scaling() {
    let main = Monitor {
        id: 1,
        primary: true,
        bounds: [0, 0, 944, 608],
        work_area: [0, 25, 944, 525],
        scale: 2.,
    };
    let other = Monitor {
        id: 2,
        primary: false,
        bounds: [-1920, -120, 1920, 1080],
        work_area: [-1920, -96, 1920, 1020],
        scale: 2.,
    };
    let screens = [main, other];
    for size in [(800, 600), (1120, 790)] {
        assert!(fitting_screen(&screens[..1], size, None).is_none());
        let (screen, [x, y]) = fitting_screen(&screens, size, None).unwrap();
        assert_eq!(*screen, other);
        assert_eq!(x, -1920 + (1920 - size.0) / 2);
        assert_eq!(y, -96 + (1020 - size.1) / 2);
    }
    assert_eq!(*fitting_screen(&screens, (800, 440), None).unwrap().0, main);
    // Both screens can fit the short window. Pinning chooses the same
    // display regardless of its position in the system's list.
    for order in [[main, other], [other, main]] {
        assert_eq!(
            *fitting_screen(&order, (800, 440), Some(other.id))
                .unwrap()
                .0,
            other
        );
        assert!(fitting_screen(&order, (800, 600), Some(main.id)).is_none());
        assert!(fitting_screen(&order, (800, 440), Some(99)).is_none());
    }
    assert!(fitting_screen(&[], (800, 600), None).is_none());
    assert!(fitting_screen(&screens, (2000, 600), None).is_none());
}

/// Drive typed actions on a real window. Flush AppKit and service deferred
/// work outside each measured dispatch interval.
pub fn measure_actions(
    model: impl Application + 'static,
    suite: impl FnOnce(&mut dyn FnMut(&Action) -> crate::ActionTiming),
) {
    let _mtm = MainThreadMarker::new().expect("AppKit main thread");
    autoreleasepool(|_| {
        WINDOWS.with(|windows| unsafe {
            tooltips::register_delay();
            let app: Id = msg_send![class!(NSApplication), sharedApplication];
            let _: bool = msg_send![app,setActivationPolicy:0_isize];
            standard_menu(app);
            let root = windows.insert();
            windows.scope(root, || {
                let expected = model.size();
                let Some((mut host, placement)) = measured_host(model) else {
                    return;
                };
                // A paired run can disable just the detached label pool in
                // this window, without changing other control reuse.
                if std::env::var_os("ONBIT_CATALOG_FRESH_LABELS").is_some_and(|v| v == "1") {
                    host.detached.fresh_labels = true;
                    eprintln!("catalog detached label reuse disabled");
                }
                let (window, target) = (host.window, host.target);
                prepare_window(host, &placement, false);
                let _: () = msg_send![app, finishLaunching];
                show_window(app, window, target, &placement, None);
                pump_gallery(app, 0.3);
                if !full_size(window, expected) {
                    return;
                }
                suite(&mut |event| {
                    autoreleasepool(|_| {
                        let elapsed = HOST.with_borrow_mut(|slot| {
                            let host = slot.as_mut().expect("catalog window closed");
                            host.commit_fields();
                            crate::timing::one(|| host.dispatch_action(event))
                        });
                        flush(window);
                        pump_gallery(app, 0.02);
                        elapsed
                    })
                });
            });
            windows.scope(root, events::stop);
            close_children();
            dispose_window(root);
        })
    });
}

fn series(name: &str, n: usize, mut f: impl FnMut(usize) -> f64) {
    let mut times = Vec::with_capacity(n);
    let gpu0 = gpu();
    let cpu = unsafe { clock_gettime_nsec_np(12) };
    let start = Instant::now();
    for i in 0..n {
        times.push(autoreleasepool(|_| f(i)))
    }
    let wall = start.elapsed().as_secs_f64() * 1000.;
    let cpu = (unsafe { clock_gettime_nsec_np(12) } - cpu) as f64 / 1e6;
    let delta = gpu0.zip(gpu()).and_then(|(a, b)| b.checked_sub(a));
    times.sort_by(f64::total_cmp);
    let q = |p: usize| times[(n * p).div_ceil(100) - 1];
    println!(
        "{name} n={n} p50={:.3} p95={:.3} p99={:.3} max={:.3} ms over16.67={} wall_ms={wall:.2} cpu_ms={cpu:.2} gpu_raw_delta={delta:?}",
        q(50),
        q(95),
        q(99),
        q(100),
        times.iter().filter(|t| **t > 1000. / 60.).count()
    );
}
unsafe fn control(_window: Id, key: &str) -> Id {
    let index = HOST
        .with(|h| {
            h.borrow()
                .as_ref()
                .unwrap()
                .ui
                .items
                .iter()
                .position(|it| it.action == key)
        })
        .unwrap_or_else(|| panic!("missing {key}"));
    HOST.with_borrow(|slot| slot.as_ref().unwrap().views[index])
}
unsafe fn press(window: Id, key: &str) -> f64 {
    sample(window, key)[3]
}
unsafe fn sample(window: Id, key: &str) -> [f64; 4] {
    let sender = control(window, key);
    let target: Id = msg_send![sender, target];
    let before = HOST.with(|h| h.borrow().as_ref().unwrap().generation);
    let t = Instant::now();
    let ok: bool = msg_send![sender,sendAction:sel!(activate:),to:target];
    let flushing = Instant::now();
    let _: () = msg_send![window, displayIfNeeded];
    let displayed = Instant::now();
    let _: () = msg_send![class!(CATransaction), flush];
    let end = Instant::now();
    let ms = end.duration_since(t).as_secs_f64() * 1000.;
    crate::timing::submitted(t, flushing, end);
    let after = HOST.with(|h| h.borrow().as_ref().unwrap().generation);
    assert!(ok && after == before + 1, "action failed: {key}");
    let elapsed = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.;
    [
        elapsed(t, flushing),
        elapsed(flushing, displayed),
        elapsed(displayed, end),
        ms,
    ]
}

pub(super) unsafe fn measure(window: Id, field: &str, sets: &[(&str, &str, &str)]) {
    flush(window);
    // Let the window settle and sample an idle event loop, not a sleeping thread.
    let runloop: Id = msg_send![class!(NSRunLoop), currentRunLoop];
    let run = |seconds: f64| {
        let date: Id = msg_send![class!(NSDate),dateWithTimeIntervalSinceNow:seconds];
        let _: () = msg_send![runloop,runUntilDate:date];
    };
    if let Ok(mode) = std::env::var("ONBIT_THEME_PROBE") {
        let &(_, dark, light) = sets
            .iter()
            .find(|set| set.0 == "mode")
            .expect("theme actions");
        assert!(matches!(
            mode.as_str(),
            "single" | "dual" | "buttons" | "shared"
        ));
        cold::probe(window, dark, light, &mode, &run);
        return;
    }
    // Use the normal single hierarchy outside the four-way comparison.
    HOST.with_borrow_mut(|slot| slot.as_mut().unwrap().reference = true);
    run(0.3);
    let before = gpu();
    let cpu = clock_gettime_nsec_np(12);
    let start = Instant::now();
    run(3.);
    println!(
        "idle_wall_ms={:.1} idle_cpu_ms={:.3} idle_gpu_raw_delta={:?}",
        start.elapsed().as_secs_f64() * 1000.,
        (clock_gettime_nsec_np(12) - cpu) as f64 / 1e6,
        before.zip(gpu()).and_then(|(a, b)| b.checked_sub(a))
    );
    let input = control(window, field);
    let _: () = msg_send![input,selectText:null_mut::<Obj>()];
    let editor: Id = msg_send![input, currentEditor];
    if editor.is_null() {
        panic!("field editor unavailable, cannot compare benchmark workloads");
    } else {
        // Exercise the marked-text protocol, including final consonant removal
        // and syllable re-segmentation. This is not a keyboard/IME driver.
        let stages = [
            "ㅎ",
            "하",
            "한",
            "한ㄱ",
            "한그",
            "한글",
            "한그",
            "한글",
            "한그라",
            "한글",
        ];
        let absent = NSRange::new(isize::MAX as usize, 0);
        series("marked-text", 200, |i| {
            let text = stages[i % stages.len()];
            let value = ns(text);
            let end = NSRange::new(text.encode_utf16().count(), 0);
            let t = Instant::now();
            let _: () =
                msg_send![editor,setMarkedText:&*value,selectedRange:end,replacementRange:absent];
            flush(window);
            let ms = t.elapsed().as_secs_f64() * 1000.;
            if i % 10 == 5 {
                HOST.with(|h| {
                    let mut slot = h.borrow_mut();
                    let host = slot.as_mut().unwrap();
                    let before = host.app.value(field).to_owned();
                    host.commit_fields();
                    assert_eq!(
                        host.app.value(field),
                        before,
                        "preedit leaked into the model"
                    );
                    host.render();
                });
                assert_eq!(control(window, field), input);
                let live: Id = msg_send![input, currentEditor];
                assert_eq!(live, editor);
            }
            let marked: bool = msg_send![editor, hasMarkedText];
            let actual: *const NSString = msg_send![editor, string];
            assert!(marked);
            assert_eq!((*actual).to_string(), text);
            ms
        });
        let _: () = msg_send![editor,insertText:&*ns("한글"),replacementRange:absent];
        let marked: bool = msg_send![editor, hasMarkedText];
        assert!(!marked);
        let ms = press(window, field);
        HOST.with(|h| assert_eq!(h.borrow().as_ref().unwrap().app.value(field), "한글"));
        println!("commit=ok submit_ms={ms:.3}");
    }
    for full in [true, false] {
        HOST.with(|h| h.borrow_mut().as_mut().unwrap().full = full);
        println!("full_rebuild={full}");
        for &(name, a, b) in sets {
            let first = autoreleasepool(|_| press(window, a));
            let second = autoreleasepool(|_| press(window, b));
            println!("{name} first_pair_ms={first:.3},{second:.3}");
            for i in 0..8 {
                autoreleasepool(|_| press(window, if i % 2 == 0 { a } else { b }));
            }
            run(0.10);
            let count = || HOST.with(|h| h.borrow().as_ref().unwrap().created);
            let before = count();
            crate::timing::begin(200);
            series(name, 200, |i| press(window, if i % 2 == 0 { a } else { b }));
            crate::timing::report(std::io::stdout().lock(), name, 200).unwrap();
            println!("created={}", count() - before);
        }
        if !full && let Some(&(_, dark, light)) = sets.iter().find(|s| s.0 == "mode") {
            compare(window, dark, light, &run);
            // Also sample individual clicks with no pending previous transition.
            crate::timing::begin(40);
            for i in 0..40 {
                run(0.20);
                let key = if i % 2 == 0 { dark } else { light };
                autoreleasepool(|_| press(window, key));
            }
            crate::timing::report(std::io::stdout().lock(), "spaced_mode", 40).unwrap();
        }
    }
}

// Reconcile identical model state before each arm and keep the original
// dispatch, display and transaction boundaries. Emit raw samples off-clock.
unsafe fn compare(window: Id, dark: &str, light: &str, run: &dyn Fn(f64)) {
    let mut expected = [None, None];
    // Four balanced orders isolate the cost of window chrome from retention.
    let paths = ["legacy", "window_cache", "before", "after"];
    for (block, path) in [0, 1, 3, 2, 1, 2, 0, 3, 2, 3, 1, 0, 3, 0, 2, 1]
        .into_iter()
        .enumerate()
    {
        let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
        HOST.with_borrow_mut(|slot| {
            let host = slot.as_mut().unwrap();
            host.reference = true;
            host.render();
            host.force_window_theme = path < 2;
            host.reference = path % 2 == 0;
            host.render();
        });
        flush(window);
        run(0.1);
        let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
        let press_one = |i: usize| {
            autoreleasepool(|_| {
                let index = i % 2;
                let row = sample(window, if index == 0 { dark } else { light });
                HOST.with_borrow(|slot| {
                    let h = slot.as_ref().unwrap();
                    assert_eq!(h.ui.dark, index == 0);
                    let hidden: bool = msg_send![h.root, isHidden];
                    let effective: Id = msg_send![h.root, effectiveAppearance];
                    let name = if index == 0 {
                        "NSAppearanceNameDarkAqua"
                    } else {
                        "NSAppearanceNameAqua"
                    };
                    let desired: Id = msg_send![class!(NSAppearance),appearanceNamed:&*ns(name)];
                    let chrome: Id = msg_send![window, appearance];
                    assert_eq!(
                        chrome.is_null(),
                        path >= 2 && h.app.system_window_appearance()
                    );
                    assert!(!hidden && effective == desired);
                    assert_eq!(h.views.len(), h.ui.items.len());
                    if let Some(alt) = &h.alternate {
                        let hidden: bool = msg_send![alt.root, isHidden];
                        assert!(hidden && alt.ui.dark != h.ui.dark);
                    }
                });
                row
            })
        };
        let arm = paths[path];
        for i in 0..10 {
            let row = press_one(i);
            if i < 2 {
                HOST.with_borrow(|slot| {
                    let h = slot.as_ref().unwrap();
                    assert_eq!(
                        expected[i % 2].get_or_insert_with(|| h.ui.items.clone()),
                        &h.ui.items
                    );
                    println!(
                        "warm {block} {arm} {i} views={} ms={:.4}",
                        h.views.len(),
                        row[3]
                    );
                });
            }
        }
        run(0.10);
        for (kind, n) in [("burst", 200), ("spaced", 10)] {
            run(0.10);
            let count = || HOST.with_borrow(|s| s.as_ref().unwrap().created);
            let before = count();
            let mut rows = Vec::with_capacity(n);
            crate::timing::begin(n);
            for i in 0..n {
                if kind == "spaced" {
                    run(0.2);
                }
                rows.push(press_one(i));
            }
            let delta = count() - before;
            println!("block={block} arm={arm} kind={kind} created={delta}");
            crate::timing::report(std::io::stdout().lock(), kind, n).unwrap();
            for (i, [update, display, transaction, total]) in rows.into_iter().enumerate() {
                println!(
                    "sample {block} {arm} {kind} {i} {update:.6} {display:.6} {transaction:.6} {total:.6}"
                );
            }
        }
    }
    HOST.with_borrow_mut(|slot| {
        let host = slot.as_mut().unwrap();
        host.reference = true;
        host.force_window_theme = false;
        host.render();
    });
    flush(window);
}

mod cold;
