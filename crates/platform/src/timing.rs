//! Only the interval from Application::dispatch to Host::render returning
//! has identical boundaries on every backend. A flush is backend-specific.
use std::{
    cell::RefCell,
    io::{self, Write},
    time::{Duration, Instant},
};

/// Synchronous costs for a typed action. Drawing can continue after this.
#[derive(Clone, Copy, Default, Debug)]
pub struct ActionTiming {
    pub views: Duration,
    pub model_and_layout: Duration,
    pub passes: usize,
    pub items: usize,
}

#[derive(Default)]
struct Batch {
    events: Vec<[f64; 4]>,
    stages: Vec<(&'static str, usize, Duration)>,
    detail: Option<ActionTiming>,
    dispatch: Option<Instant>,
    updated: Option<Instant>,
}
thread_local! { static ACTIVE: RefCell<Option<Batch>> = const { RefCell::new(None) }; }

// Diagnostic runs only. Nothing is printed between dispatch and the native
// update. Stage intervals can nest, so they must never be summed as latency.
thread_local! {
    static TRACE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub(crate) struct Stage(&'static str, Instant);
pub(crate) fn stage(name: &'static str) -> Option<Stage> {
    TRACE.get().then(|| Stage(name, Instant::now()))
}
impl Drop for Stage {
    fn drop(&mut self) {
        let elapsed = self.1.elapsed();
        ACTIVE.with_borrow_mut(|batch| {
            let Some(batch) = batch else { return };
            if let Some((_, count, duration)) =
                batch.stages.iter_mut().find(|(label, ..)| *label == self.0)
            {
                *count += 1;
                *duration += elapsed;
            } else {
                batch.stages.push((self.0, 1, elapsed));
            }
        });
    }
}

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
/// One typed event, with the same dispatch and view boundaries as the
/// native-control benchmark. The host drains deferred work after this call.
#[cfg(any(not(target_os = "linux"), feature = "gtk4"))]
pub(crate) fn one(action: impl FnOnce()) -> ActionTiming {
    begin(0);
    ACTIVE.with_borrow_mut(|slot| slot.as_mut().unwrap().detail = Some(ActionTiming::default()));
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("ONBIT_CATALOG_TRACE").is_some_and(|v| v == "1")
    });
    TRACE.set(*ENABLED);
    action();
    TRACE.set(false);
    let batch = ACTIVE.take().expect("missing action");
    assert!(batch.events.is_empty());
    let mut detail = batch.detail.unwrap();
    if *ENABLED {
        use std::fmt::Write as _;
        let mut row = String::from("catalog_ns");
        for (label, count, elapsed) in batch.stages {
            let _ = write!(row, " {label}={count},{}", elapsed.as_nanos());
        }
        eprintln!("{row}");
    }
    detail.views = batch.updated.expect("no view update") - batch.dispatch.expect("no dispatch");
    detail
}

#[cfg(any(not(target_os = "linux"), feature = "gtk4"))]
pub(crate) fn layout_start() -> Option<Instant> {
    ACTIVE.with_borrow(|slot| {
        slot.as_ref()
            .and_then(|b| b.detail.as_ref())
            .map(|_| Instant::now())
    })
}

#[cfg(any(not(target_os = "linux"), feature = "gtk4"))]
pub(crate) fn layout_end(start: Option<Instant>, items: usize) {
    if let Some(start) = start {
        let elapsed = start.elapsed();
        ACTIVE.with_borrow_mut(|slot| {
            let detail = slot.as_mut().unwrap().detail.as_mut().unwrap();
            detail.model_and_layout += elapsed;
            detail.passes += 1;
            detail.items += items;
        });
    }
}

#[cfg(all(test, any(not(target_os = "linux"), feature = "gtk4")))]
#[test]
fn a_single_event_accumulates_scroll_feedback_passes_only_during_measurement() {
    assert!(layout_start().is_none());
    let detail = one(|| {
        dispatch();
        for n in [8, 11] {
            layout_end(layout_start(), n);
        }
        updated();
    });
    assert_eq!((detail.passes, detail.items), (2, 19));
    assert!(detail.model_and_layout <= detail.views);
    assert!(layout_start().is_none());
}

#[test]
fn native_stage_counts_only_record_during_the_trace() {
    assert!(stage("button").is_none());
    begin(0);
    TRACE.set(true);
    for _ in 0..3 {
        let _controls = stage("controls");
        drop(stage("button"));
        drop(stage("button"));
    }
    TRACE.set(false);
    let stages = ACTIVE.take().unwrap().stages;
    assert_eq!(stages.len(), 2);
    assert_eq!((stages[0].0, stages[0].1), ("button", 6));
    assert_eq!((stages[1].0, stages[1].1), ("controls", 3));
    assert!(stages[0].2 <= stages[1].2);
    assert!(stage("button").is_none());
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
