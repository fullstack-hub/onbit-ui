use super::*;
use std::{cell::Cell, rc::Rc};

/// Drive the native scroll controllers and retain only completed presentation times.
pub fn measure_list(model: impl Application + 'static, probe: Box<dyn crate::ListProbe>) {
    gtk::init().expect("GTK 4 display");
    let loop_ = glib::MainLoop::new(None, false);
    let id = open(Box::new(model), &loop_, None);
    let (window, canvas) = with(id, |h| (h.window.clone(), h.canvas.clone())).unwrap();
    window.set_default_size(800, 600);
    let probe = Rc::new(RefCell::new(probe));
    let last_tick = Rc::new(Cell::new(glib::monotonic_time()));
    let running = Rc::new(Cell::new(true));
    let stop = loop_.clone();
    let timed = last_tick.clone();
    let active = running.clone();
    let watchdog = glib::timeout_add_local(Duration::from_secs(1), move || {
        if active.get() && glib::monotonic_time() - timed.get() > 5_000_000 {
            active.set(false);
            stop.quit();
        }
        glib::ControlFlow::Continue
    });
    let stop = loop_.clone();
    let active = running.clone();
    let tick_done = Rc::new(Cell::new(false));
    let callback_done = tick_done.clone();
    let next_frame = Cell::new(None);
    let last_presented = Cell::new(0);
    let trace = std::env::var_os("ONBIT_LIST_TRACE").is_some_and(|v| v == "1");
    let ticker = window.add_tick_callback(move |_, clock| {
        last_tick.set(glib::monotonic_time());
        let mut probe = probe.borrow_mut();
        let oldest = clock.history_start();
        let cursor = next_frame.get().unwrap_or(oldest);
        let start = cursor.max(oldest);
        if trace {
            probe.stage("gdk_tick", 1, Duration::ZERO);
            if start > cursor {
                probe.stage("gdk_expired", (start - cursor) as u64, Duration::ZERO);
            }
        }
        let end = clock.frame_counter();
        let mut next = start;
        while next < end {
            let Some(timing) = clock.timings(next) else {
                if trace {
                    probe.stage("gdk_unavailable", 1, Duration::ZERO);
                }
                next += 1;
                continue;
            };
            if !timing.is_complete() {
                break;
            }
            if !record_presentation(
                &mut **probe,
                &last_presented,
                timing.presentation_time(),
                timing.refresh_interval(),
                glib::monotonic_time(),
                trace,
            ) {
                break;
            }
            next += 1;
        }
        next_frame.set(Some(next));
        match probe.tick() {
            None => {
                active.set(false);
                callback_done.set(true);
                stop.quit();
                glib::ControlFlow::Break
            }
            Some(rows) => {
                if rows != 0
                    && let Some(row) = probe.marker_target()
                {
                    crate::list_position(row);
                    with(id, |h| h.render());
                } else if rows != 0 {
                    let started = trace.then(Instant::now);
                    let x = f64::from(canvas.width()) / 2.;
                    let y = f64::from(canvas.height()) / 2.;
                    let view = with(id, |h| {
                        h.ui.scroll_at(x as i32, y as i32)
                            .map(|i| h.areas[i].view.clone())
                    })
                    .flatten();
                    if let Some(view) = view {
                        // GTK uses page_size^(2/3) logical pixels per wheel step.
                        // A capture controller may decline, so continue to the
                        // bubble-phase controller just like event propagation.
                        let adjustment = view.vadjustment();
                        let page = adjustment.page_size();
                        if page > 0. {
                            let delta =
                                wheel_delta(rows, adjustment.value(), adjustment.upper(), page);
                            let controllers = view.observe_controllers();
                            for i in 0..controllers.n_items() {
                                if let Some(scroll) = controllers
                                    .item(i)
                                    .and_downcast::<gtk::EventControllerScroll>()
                                    && scroll.emit_by_name::<bool>("scroll", &[&0f64, &delta])
                                {
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(started) = started {
                        probe.stage("wheel", 1, started.elapsed());
                    }
                }
                glib::ControlFlow::Continue
            }
        }
    });
    loop_.run();
    if !tick_done.get() {
        ticker.remove();
    }
    watchdog.remove();
    close(id);
}

// The recorder rejects future times. Leave such a completed frame in
// GDK's history and read it again on the next tick, without guessing a time.
fn record_presentation(
    probe: &mut dyn crate::ListProbe,
    last: &Cell<i64>,
    time: i64,
    refresh: i64,
    now: i64,
    trace: bool,
) -> bool {
    let stage = if time <= 0 {
        "gdk_no_time"
    } else if time > now {
        "gdk_deferred"
    } else if time <= last.get() {
        "gdk_repeated_or_older"
    } else {
        probe.presented(time, refresh, now);
        last.set(time);
        "gdk_presented"
    };
    if trace {
        probe.stage(stage, 1, Duration::ZERO);
    }
    time <= now
}

// i32::MAX requests the end. Send only the remaining distance to GTK,
// including any fractional offset left over from a previous wheel event.
fn wheel_delta(rows: i32, position: f64, upper: f64, page: f64) -> f64 {
    let pixels = if rows == i32::MAX {
        (upper - page - position).max(0.)
    } else {
        f64::from(rows) * 48.
    };
    pixels / page.powf(2. / 3.)
}

fn wait(ms: u64) {
    let main = glib::MainLoop::new(None, false);
    let end = main.clone();
    glib::timeout_add_local_once(Duration::from_millis(ms), move || end.quit());
    main.run();
}
fn start(model: impl Application + 'static) -> WindowId {
    gtk::init().unwrap();
    let id = open(Box::new(model), &glib::MainLoop::new(None, false), None);
    wait(300);
    assert!(with(id, |h| h.window.is_mapped()).unwrap());
    id
}
fn control(id: WindowId, key: &str) -> gtk::Widget {
    with(id, |h| {
        h.widgets[h
            .ui
            .items
            .iter()
            .position(|i| i.action == key)
            .unwrap_or_else(|| panic!("Missing {key}"))]
        .clone()
    })
    .unwrap()
}
fn press(id: WindowId, key: &str) {
    let widget = control(id, key);
    if let Some(b) = widget.downcast_ref::<gtk::Button>() {
        b.emit_clicked();
    } else {
        with(id, |h| h.activate(&widget));
    }
}
pub fn verify(model: impl Application + Clone + 'static, actions: &[String]) {
    let id = start(model.clone());
    let snapshots = std::env::var_os("ONBIT_SNAPSHOTS").map(std::path::PathBuf::from);
    let reader = crate::reader_delay();
    for (index, page) in actions.iter().enumerate() {
        // A case can represent a variant or a capture with no navigation button.
        let mut next = model.clone();
        next.scenario(page);
        with(id, |h| {
            h.model = Box::new(next);
            h.render();
        })
        .expect("Gallery window closed");
        wait(80);
        with(id, |h| {
            assert_eq!(h.widgets.len(), h.ui.items.len(), "{page}");
            assert!(h.widgets.iter().all(|w| w.parent().is_some()), "{page}");
            assert!(h.window.is_mapped(), "{page}");
        })
        .unwrap();
        if let Some(delay) = reader {
            for ordinal in with(id, |h| crate::reader_targets(&h.ui)).unwrap() {
                let target = with(id, |h| {
                    let (i, _) = crate::preview_controls(&h.ui).nth(ordinal).unwrap();
                    let w = &h.widgets[i];
                    w.downcast_ref::<gtk::ScrolledWindow>()
                        .and_then(|s| s.child())
                        .unwrap_or_else(|| w.clone())
                })
                .unwrap();
                println!("READER {} {page} {ordinal}", crate::reader_stamp());
                println!("READER_FOCUS {page} {}", target.grab_focus());
                wait(delay.into());
            }
        }
        if let Some(folder) = &snapshots {
            let path = folder.join(format!("{index:06}.png"));
            let window = with(id, |h| h.window.clone()).unwrap();
            let paintable = gtk::WidgetPaintable::new(Some(&window));
            let snapshot = gtk::Snapshot::new();
            paintable.snapshot(&snapshot, window.width() as f64, window.height() as f64);
            let node = snapshot.to_node().expect("empty GTK snapshot");
            window
                .renderer()
                .unwrap()
                .render_texture(&node, None)
                .save_to_png(&path)
                .unwrap();
            println!("SNAPSHOT {} {page}", path.display());
        }
        println!("gtk_verify_page={page}");
    }
    close(id);
}
/// Drive typed actions on a real window. GTK layout and paint run outside
/// the dispatch interval, while the main context is being pumped.
pub fn measure_actions(
    model: impl Application + 'static,
    suite: impl FnOnce(&mut dyn FnMut(&Action) -> crate::ActionTiming),
) {
    let id = start(model);
    suite(&mut |event| {
        let event = event.clone();
        let elapsed = with(id, |h| {
            crate::timing::one(|| {
                crate::timing::dispatch();
                h.dispatch(event);
                crate::timing::updated();
            })
        })
        .expect("catalog window closed");
        wait(20);
        elapsed
    });
    close(id);
}

pub fn benchmark(model: impl Application + 'static, field: &str, sets: &[(&str, &str, &str)]) {
    let id = start(model);
    let entry = control(id, field).downcast::<gtk::Entry>().unwrap();
    entry.grab_focus();
    entry.set_text("한글");
    entry.emit_activate();
    wait(50);
    assert!(with(id, |h| h.model.value(field) == "한글").unwrap());
    for &(name, a, b) in sets {
        let mut samples = vec![];
        for i in 0..210 {
            let now = Instant::now();
            press(id, if i % 2 == 0 { a } else { b });
            if i >= 10 {
                samples.push(now.elapsed().as_secs_f64() * 1000.);
            }
            wait(16);
        }
        samples.sort_by(f64::total_cmp);
        println!(
            "{name} dispatch_median_ms={} dispatch_p95_ms={}",
            samples[99], samples[189]
        );
    }
    close(id);
}

#[test]
fn completed_frame_waits_for_its_timestamp_and_counts_once() {
    #[derive(Default)]
    struct Probe(Vec<i64>);
    impl crate::ListProbe for Probe {
        fn tick(&mut self) -> Option<i32> {
            None
        }
        fn presented(&mut self, t: i64, _: i64, now: i64) {
            assert!(t <= now);
            self.0.push(t);
        }
    }
    let mut probe = Probe::default();
    let last = Cell::new(0);
    let mut record = |time, now| record_presentation(&mut probe, &last, time, 4, now, true);
    assert!(record(0, 7));
    assert!(!record(8, 7));
    assert!(record(8, 11));
    assert!(record(8, 12));
    assert!(record(7, 13));
    assert!(record(12, 13));
    assert_eq!(probe.0, [8, 12]);
}

#[test]
fn native_scroll_targets_only_the_remaining_content() {
    let page: f64 = 576.;
    let factor = page.powf(2. / 3.);
    for count in [1_000, 10_000, 100_000] {
        let upper = f64::from(count * 48);
        for offset in [0., 183.5, upper - page] {
            let pixels = wheel_delta(i32::MAX, offset, upper, page) * factor;
            assert!((offset + pixels + page - upper).abs() < 1e-7);
        }
        for step in [-6, -1, 1, 6] {
            let pixels = wheel_delta(step, 288., upper, page) * factor;
            assert!((pixels - f64::from(step * 48)).abs() < 1e-7);
        }
    }
}
