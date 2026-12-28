//! One process per trial. Do not prime the dark appearance or field editor.
use super::*;

#[derive(Debug)]
struct Memory {
    footprint: u64,
    resident: u64,
    peak: u64,
}

impl Memory {
    fn read() -> Self {
        // mach/task_info.h TASK_VM_INFO, rev3 prefix. The second 64-bit slot
        // contains two 32-bit fields (region_count, page_size). Count uses
        // natural_t units, not bytes. The ledger peak is process-lifetime.
        let mut words = [0_u64; 128];
        let mut count = (size_of_val(&words) / size_of::<i32>()) as u32;
        let result =
            unsafe { task_info(mach_task_self_, 22, words.as_mut_ptr().cast(), &mut count) };
        assert_eq!(result, 0, "TASK_VM_INFO failed");
        assert!(count >= 44, "missing task ledger peak");
        Self {
            footprint: words[18],
            resident: words[2],
            peak: words[21],
        }
    }
}

pub(super) fn probe(window: Id, dark: &str, light: &str, mode: &str, run: &dyn Fn(f64)) {
    let shared = mode == "shared";
    let dual = mode == "dual";
    let ready = Memory::read();
    let settle = || {
        autoreleasepool(|_| unsafe {
            run(0.25);
            let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
            flush(window);
        })
    };
    let created = HOST.with_borrow(|slot| slot.as_ref().unwrap().created);
    settle();
    let (initial, root) = HOST.with_borrow(|slot| {
        let h = slot.as_ref().unwrap();
        assert!(!h.ui.dark && h.alternate.is_none());
        assert_eq!(h.appearance_key.is_some(), dual);
        assert!(h.buttons.slots.is_empty() && !h.buttons.pending);
        if shared {
            assert!(h.shared.other.is_some());
            assert_eq!(h.created - created, h.views.len() - h.shared.common);
        }
        (h.views.len(), h.root)
    });
    let mut memory = Vec::with_capacity(5);
    let mut timings = Vec::with_capacity(22);
    memory.push(Memory::read());
    for i in 0..22 {
        let is_dark = i % 2 == 0;
        let row =
            autoreleasepool(|_| unsafe { sample(window, if is_dark { dark } else { light }) });
        timings.push(row);
        if i == 0 {
            memory.push(Memory::read());
        }
        HOST.with_borrow(|slot| unsafe {
            let h = slot.as_ref().unwrap();
            assert_eq!(h.ui.dark, is_dark);
            assert_eq!(h.views.len(), initial);
            assert_eq!(
                h.alternate.as_ref().map(|s| s.views.len()),
                dual.then_some(initial)
            );
            if shared {
                assert!(h.shared.common >= 4);
                assert_eq!(h.created - created, initial - h.shared.common);
                assert_eq!(h.root == root, !is_dark);
                let other = h.shared.other.as_ref().unwrap();
                let parked: bool = msg_send![other.root, isHidden];
                assert!(parked && other.ui.dark != h.ui.dark);
                for (&v, &alt) in h.views.iter().zip(&other.views).rev().take(h.shared.common) {
                    assert_eq!(v, alt);
                    let parent: Id = msg_send![v, superview];
                    assert_eq!(parent, h.container);
                }
            } else {
                assert_eq!(h.created - created, if dual { initial } else { 0 });
                assert_eq!(h.root == root, !dual || !is_dark);
            }
            let hidden: bool = msg_send![h.root, isHidden];
            assert!(!hidden);
            let appearance: Id = msg_send![h.root, effectiveAppearance];
            let name: *const NSString = msg_send![appearance, name];
            assert_eq!(
                (*name).to_string(),
                if is_dark {
                    "NSAppearanceNameDarkAqua"
                } else {
                    "NSAppearanceNameAqua"
                }
            );
        });
        if matches!(i, 0 | 1 | 21) {
            settle();
            HOST.with_borrow(|s| {
                let h = s.as_ref().unwrap();
                assert_eq!(!h.buttons.slots.is_empty(), i > 0 && mode == "buttons");
                if i == 0 {
                    assert!(!h.buttons.pending && h.buttons.prepared == 0);
                }
            });
            memory.push(Memory::read());
        }
    }
    println!(
        "mode={} views={} created={}",
        mode,
        initial,
        HOST.with_borrow(|s| s.as_ref().unwrap().created - created)
    );
    HOST.with_borrow(|s| {
        let h = s.as_ref().unwrap();
        println!(
            "prepare {} {:.4} {} {}",
            if shared {
                h.shared.common
            } else {
                h.buttons.prepared
            },
            (h.buttons.elapsed + h.shared.elapsed).as_secs_f64() * 1e3,
            ready.footprint,
            ready.resident
        );
    });
    if std::env::var_os("ONBIT_THEME_LONG").is_some() {
        unsafe {
            endurance(window, dark, light, run);
        }
    }
    for (stage, m) in ["light", "submitted", "dark", "return", "repeat"]
        .into_iter()
        .zip(memory)
    {
        println!("memory {stage} {} {} {}", m.footprint, m.resident, m.peak);
    }
    for (i, [a, b, c, total]) in timings.into_iter().enumerate() {
        println!("time {i} {a:.6} {b:.6} {c:.6} {total:.6}");
    }
}

// Exercise actual NSButton target/action delivery and drain a real AppKit
// run loop between batches. Never use synthetic global keyboard or mouse input.
unsafe fn endurance(window: Id, dark: &str, light: &str, run: &dyn Fn(f64)) {
    let check = |is_dark: bool| {
        HOST.with_borrow(|slot| {
            let h = slot.as_ref().unwrap();
            assert_eq!(h.ui.dark, is_dark);
            let hidden: bool = msg_send![h.root, isHidden];
            assert!(!hidden);
            for &(i, other) in &h.buttons.slots {
                let live = h.views[i];
                let visible: bool = msg_send![live, isHidden];
                let parked: bool = msg_send![other, isHidden];
                let a: Id = msg_send![live, effectiveAppearance];
                let b: Id = msg_send![h.root, effectiveAppearance];
                assert!(!visible && parked && a == b);
            }
        })
    };
    let report = |n| {
        let m = Memory::read();
        println!("long {n} {} {} {}", m.footprint, m.resident, m.peak);
    };
    report(0);
    for batch in 1..=10 {
        for i in 0..100 {
            let d = i % 2 == 0;
            autoreleasepool(|_| {
                sample(window, if d { dark } else { light });
                check(d);
            });
        }
        autoreleasepool(|_| run(0.25));
        report(batch * 100);
    }
    for i in 0..100 {
        autoreleasepool(|_| {
            let d = i % 2 == 0;
            let button = control(window, if d { dark } else { light });
            let _: () = msg_send![button,performClick:null_mut::<Obj>()];
            flush(window);
            check(d);
            run(0.03);
        });
        if i == 19 || i == 59 || i == 99 {
            report(1001 + i);
        }
    }
    autoreleasepool(|_| run(5.));
    report(1105);
    HOST.with_borrow(|s| {
        let h = s.as_ref().unwrap();
        assert!(h.buttons.slots.is_empty() && !h.buttons.pending);
        let subviews: Id = msg_send![h.root, subviews];
        let count: usize = msg_send![subviews, count];
        assert_eq!(count, h.views.len());
        assert!(h.shared.other.is_none());
        println!("idle views={count} parked=0 pending=0");
    });
    // Re-enter via the visible button after the siblings have disappeared.
    for (key, d) in [(dark, true), (light, false)] {
        autoreleasepool(|_| {
            let button = control(window, key);
            let _: () = msg_send![button,performClick:null_mut::<Obj>()];
            flush(window);
            check(d);
            run(0.25);
        });
        if d {
            HOST.with_borrow(|s| {
                let h = s.as_ref().unwrap();
                assert!(h.buttons.slots.is_empty() && !h.buttons.pending);
            });
        }
    }
    autoreleasepool(|_| run(2.5));
    HOST.with_borrow(|s| {
        let h = s.as_ref().unwrap();
        assert!(h.buttons.slots.is_empty() && !h.buttons.pending);
        println!("reentry prepared={} parked=0 pending=0", h.buttons.prepared);
    });
    report(1107);
}
