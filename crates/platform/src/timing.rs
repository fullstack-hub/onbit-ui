//! Only the interval from Application::dispatch to Host::render returning
//! has identical boundaries on every backend. A flush is backend-specific.
use std::{
    cell::RefCell,
    io::{self, Write},
    time::Instant,
};

#[derive(Default)]
struct Batch {
    events: Vec<[f64; 4]>,
    dispatch: Option<Instant>,
    updated: Option<Instant>,
}
thread_local! { static ACTIVE: RefCell<Option<Batch>> = const { RefCell::new(None) }; }

pub fn begin(samples: usize) {
    ACTIVE.with_borrow_mut(|slot| {
        assert!(slot.is_none());
        *slot = Some(Batch {
            events: Vec::with_capacity(samples),
            ..Default::default()
        });
    });
}
pub fn dispatch() {
    ACTIVE.with_borrow_mut(|slot| {
        if let Some(batch) = slot {
            assert!(batch.dispatch.replace(Instant::now()).is_none());
        }
    });
}
pub fn updated() {
    ACTIVE.with_borrow_mut(|slot| {
        if let Some(batch) = slot {
            assert!(batch.updated.replace(Instant::now()).is_none());
        }
    });
}
pub fn submitted(start: Instant, flush: Instant, end: Instant) {
    ACTIVE.with_borrow_mut(|slot| {
        if let Some(batch) = slot {
            let a = batch.dispatch.take().expect("no dispatch");
            let b = batch.updated.take().expect("no view update");
            assert!(start <= a && a <= b && b <= flush && flush <= end);
            let ms = |x: Instant, y: Instant| y.duration_since(x).as_secs_f64() * 1000.;
            batch
                .events
                .push([ms(a, b), ms(start, flush), ms(flush, end), ms(start, end)]);
        }
    });
}
pub fn report(mut out: impl Write, name: &str, n: usize) -> io::Result<()> {
    let batch = ACTIVE.take().expect("missing benchmark batch");
    assert_eq!(batch.events.len(), n);
    assert!(n > 0 && batch.dispatch.is_none() && batch.updated.is_none());
    for (index, stage) in [
        "dispatch_to_views",
        "event_to_flush_start",
        "backend_flush",
        "event_to_submit",
    ]
    .iter()
    .enumerate()
    {
        let mut samples = batch.events.iter().map(|x| x[index]).collect::<Vec<_>>();
        samples.sort_by(f64::total_cmp);
        let p = |q: usize| samples[(q * n).div_ceil(100) - 1];
        writeln!(
            out,
            "phase {name} {stage} n={n} p50={:.4} p95={:.4} p99={:.4} max={:.4} ms",
            p(50),
            p(95),
            p(99),
            p(100)
        )?;
    }
    Ok(())
}
#[test]
fn paired_intervals_use_the_same_sample() {
    use std::time::Duration;
    let start = Instant::now();
    begin(1);
    dispatch();
    updated();
    let flush = Instant::now();
    submitted(start, flush, flush + Duration::from_millis(2));
    let mut log = Vec::new();
    report(&mut log, "mode", 1).unwrap();
    assert!(
        String::from_utf8(log)
            .unwrap()
            .contains("mode backend_flush n=1 p50=2.0000 p95=2.0000")
    );
}

// Collect outside the edit/submit interval so formatting never stalls typing.
#[cfg(not(target_os = "macos"))]
pub fn input_phases(mut out: impl Write, samples: &[[f64; 2]]) -> io::Result<()> {
    for (index, phase) in ["native_edit", "submit"].iter().enumerate() {
        let mut a = samples.iter().map(|s| s[index]).collect::<Vec<_>>();
        a.sort_by(f64::total_cmp);
        writeln!(
            out,
            "input_phase {phase} n={} p50={:.5} p95={:.5} ms",
            a.len(),
            a[a.len().div_ceil(2) - 1],
            a[(a.len() * 95).div_ceil(100) - 1]
        )?;
    }
    Ok(())
}
