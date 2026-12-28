use super::*;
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
