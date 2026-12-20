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
unsafe fn flush(window: Id) {
    let _: () = msg_send![window, displayIfNeeded];
    let _: () = msg_send![class!(CATransaction), flush];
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
unsafe fn control(window: Id, key: &str) -> Id {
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
    let root: Id = msg_send![window, contentView];
    let views: Id = msg_send![root, subviews];
    msg_send![views,objectAtIndex:index]
}
unsafe fn press(window: Id, key: &str) -> f64 {
    let sender = control(window, key);
    let target: Id = msg_send![sender, target];
    let before: Id = msg_send![window, contentView];
    let t = Instant::now();
    let ok: bool = msg_send![sender,sendAction:sel!(activate:),to:target];
    flush(window);
    let ms = t.elapsed().as_secs_f64() * 1000.;
    let after: Id = msg_send![window, contentView];
    assert!(ok && before != after, "action failed: {key}");
    ms
}

pub(super) unsafe fn measure(window: Id, field: &str, sets: &[(&str, &str, &str)]) {
    flush(window);
    let input = control(window, field);
    let _: () = msg_send![input,selectText:null_mut::<Obj>()];
    let editor: Id = msg_send![input, currentEditor];
    if editor.is_null() {
        println!("SKIP field editor unavailable");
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
    for &(name, a, b) in sets {
        for i in 0..10 {
            autoreleasepool(|_| press(window, if i % 2 == 0 { a } else { b }));
        }
        series(name, 200, |i| press(window, if i % 2 == 0 { a } else { b }));
    }
}
