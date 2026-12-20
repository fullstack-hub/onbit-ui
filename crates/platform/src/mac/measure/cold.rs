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

pub(super) fn probe(window: Id, dark: &str, light: &str, dual: bool, run: &dyn Fn(f64)) {
    let settle = || {
        autoreleasepool(|_| unsafe {
            run(0.25);
            let _: bool = msg_send![window,makeFirstResponder:null_mut::<Obj>()];
            flush(window);
        })
    };
    settle();
    let (initial, root, created) = HOST.with_borrow(|slot| {
        let h = slot.as_ref().unwrap();
        assert!(!h.ui.dark && h.alternate.is_none());
        assert_eq!(h.appearance_key.is_some(), dual);
        (h.views.len(), h.root, h.created)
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
            assert_eq!(h.created - created, if dual { initial } else { 0 });
            assert_eq!(h.root == root, !dual || !is_dark);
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
            memory.push(Memory::read());
        }
    }
    println!(
        "mode={} views={} created={}",
        if dual { "dual" } else { "single" },
        initial,
        HOST.with_borrow(|s| s.as_ref().unwrap().created - created)
    );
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
