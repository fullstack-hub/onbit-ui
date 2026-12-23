//! Development diagnostics for GTK event dispatch, native controls and paint submission.

use super::*;
use std::{cell::Cell, ffi::c_long, time::Instant};

thread_local! { static PAINTS: Cell<usize> = const { Cell::new(0) }; }

unsafe extern "C" fn count_paint(_: Ptr, _: Ptr, _: Ptr) -> i32 {
    PAINTS.set(PAINTS.get() + 1);
    0
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_button_clicked(button: Ptr);
    fn gtk_widget_activate(widget: Ptr) -> i32;
    fn gtk_widget_get_window(widget: Ptr) -> Ptr;
    fn gtk_widget_get_mapped(widget: Ptr) -> i32;
    fn gtk_widget_get_parent(widget: Ptr) -> Ptr;
    fn gtk_widget_get_visible(widget: Ptr) -> i32;
    fn gtk_widget_grab_focus(widget: Ptr);
    fn gtk_widget_has_focus(widget: Ptr) -> i32;
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_window_present(window: Ptr);
    fn gtk_window_is_active(window: Ptr) -> i32;
    fn gtk_window_set_focus_visible(window: Ptr, visible: i32);
    fn gtk_main_iteration_do(blocking: i32) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_container_check_resize(container: Ptr);
    fn gtk_label_get_text(label: Ptr) -> Str;
    fn gtk_entry_get_visibility(entry: Ptr) -> i32;
    fn gtk_entry_get_placeholder_text(entry: Ptr) -> Str;
    fn gtk_progress_bar_get_fraction(progress: Ptr) -> f64;
    fn gtk_image_get_storage_type(image: Ptr) -> i32;
    fn gtk_image_get_icon_name(image: Ptr, icon: *mut Str, size: *mut i32);
}
#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_object_get_name(object: Ptr) -> Str;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_window_process_updates(window: Ptr, children: i32);
    fn gdk_window_get_display(window: Ptr) -> Ptr;
    fn gdk_display_flush(display: Ptr);
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_timeout_add(
        milliseconds: u32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
    ) -> u32;
}
unsafe extern "C" {
    fn clock() -> c_long;
}

fn host<T>(f: impl FnOnce(&Host) -> T) -> T {
    HOST.with(|slot| f(slot.borrow().as_ref().unwrap()))
}

fn host_mut<T>(f: impl FnOnce(&mut Host) -> T) -> T {
    HOST.with(|slot| f(slot.borrow_mut().as_mut().unwrap()))
}

unsafe fn string_equals(raw: Str, expected: &str) -> bool {
    if raw.is_null() {
        expected.is_empty()
    } else {
        CStr::from_ptr(raw).to_bytes() == expected.as_bytes()
    }
}

unsafe extern "C" fn stop_main(_: Ptr) -> i32 {
    gtk_main_quit();
    0
}

unsafe fn run_loop(milliseconds: u32) {
    g_timeout_add(milliseconds, stop_main, null_mut());
    gtk_main();
}

unsafe fn settle_slides() {
    crate::slide::settle(|| host(|h| h.clock.1.active()), || unsafe { run_loop(20) });
}

unsafe fn close(window: Ptr) {
    gtk_widget_destroy(window);
}

#[derive(Default)]
struct FlushStats {
    resize_ms: f64,
    paint_ms: f64,
    events_ms: f64,
}

unsafe fn flush(window: Ptr) {
    flush_traced(window, false);
}

unsafe fn flush_traced(window: Ptr, trace: bool) -> FlushStats {
    let started = trace.then(Instant::now);
    let mut stats = FlushStats::default();
    gtk_container_check_resize(window);
    if let Some(start) = started {
        stats.resize_ms = start.elapsed().as_secs_f64() * 1000.;
    }
    let started = trace.then(Instant::now);
    let surface = gtk_widget_get_window(window);
    assert!(!surface.is_null(), "GTK window is not realized");
    gdk_window_process_updates(surface, 1);
    gdk_display_flush(gdk_window_get_display(surface));
    if let Some(start) = started {
        stats.paint_ms = start.elapsed().as_secs_f64() * 1000.;
    }
    let started = trace.then(Instant::now);
    // Handle a bounded amount of ready GLib work without waiting for a frame.
    for _ in 0..32 {
        if gtk_events_pending() == 0 {
            break;
        }
        gtk_main_iteration_do(0);
    }
    if let Some(start) = started {
        stats.events_ms = start.elapsed().as_secs_f64() * 1000.;
    }
    stats
}

unsafe fn activate(widget: Ptr, kind: &Kind) {
    assert_eq!(gtk_widget_get_visible(widget), 1);
    g_object_ref(widget);
    match kind {
        Kind::Field(_) => assert_eq!(gtk_widget_activate(widget), 1, "GTK entry activation"),
        Kind::Btn(_) | Kind::Check(_) | Kind::Radio { .. } => gtk_button_clicked(widget),
        Kind::Switch(on) => choices::set_toggle(widget, !on),
        _ => panic!("non-interactive control {kind:?}"),
    }
    g_object_unref(widget);
}

#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_object_get_role(object: Ptr) -> i32;
    fn atk_role_get_name(role: i32) -> Str;
}

unsafe fn assert_role(widget: Ptr, expected: &str) {
    let role = atk_role_get_name(atk_object_get_role(gtk_widget_get_accessible(widget)));
    assert!(
        string_equals(role, expected),
        "unexpected ATK role for {expected}"
    );
}

unsafe fn inspect(h: &Host, model: &impl Application) {
    assert!(h.cache.len() <= 2);
    let expected_theme = h.theme.variants[usize::from(h.ui.dark)];
    assert_eq!(
        g_object_get_data(h.window, NATIVE_THEME.as_ptr()),
        expected_theme
    );
    assert_eq!(gtk_widget_get_mapped(h.overlay), 1, "active overlay");
    for scene in &h.cache {
        assert_eq!(gtk_widget_get_mapped(scene.overlay), 0, "inactive overlay");
        assert!(
            !scene
                .ui
                .items
                .iter()
                .any(|item| matches!(item.kind, Kind::Field(true))),
            "private field in cached scene"
        );
        assert!(
            scene
                .widgets
                .iter()
                .all(|widget| !h.actions.contains_key(widget))
        );
    }
    assert_eq!(h.widgets.len(), h.ui.items.len());
    for (i, item) in h.ui.items.iter().enumerate() {
        let widget = h.widgets[i];
        if !matches!(
            item.kind,
            Kind::Box(..)
                | Kind::Text(_)
                | Kind::Image(_)
                | Kind::Icon(..)
                | Kind::NativeSurface(_)
        ) {
            assert_eq!(
                g_object_get_data(widget, NATIVE_THEME.as_ptr()),
                expected_theme,
                "{i} native GTK theme"
            );
        }
        let parent = h.ui.scroll_of(i).map(|area| h.areas[area].overlay);
        assert_eq!(
            gtk_widget_get_parent(widget),
            parent.unwrap_or(h.overlay),
            "{i} parent"
        );
        assert_ne!(gtk_widget_get_visible(widget), 0, "{i} visibility");
        let rect = g_object_get_data(widget, RECT_KEY.as_ptr()).cast::<[i32; 4]>();
        assert!(!rect.is_null(), "{i} geometry");
        assert_eq!(*rect, h.ui.place(i).1, "{i} geometry");
        if !item.action.is_empty() {
            let accessible = gtk_widget_get_accessible(widget);
            assert!(!accessible.is_null(), "{i} accessibility object");
            assert!(
                string_equals(atk_object_get_name(accessible), h.ui.accessible_name(i)),
                "{i} accessibility name"
            );
            assert_eq!(h.actions.get(&widget), Some(&i), "{i} callback index");
        }
        match &item.kind {
            Kind::NativeSurface(_) => {}
            Kind::Box(..) => assert!(string_equals(gtk_label_get_text(widget), ""), "{i} panel"),
            Kind::Text(_) => {
                assert!(
                    string_equals(gtk_label_get_text(widget), &item.text),
                    "{i} label"
                )
            }
            Kind::Btn(_) => {
                assert!(
                    string_equals(gtk_label_get_text(gtk_bin_get_child(widget)), &item.text),
                    "{i} button"
                )
            }
            Kind::Radio { on, .. } => {
                assert_role(widget, "radio button");
                assert_eq!(gtk_toggle_button_get_active(widget) != 0, *on, "{i} radio");
            }
            Kind::Switch(on) => {
                assert_role(widget, "toggle button");
                assert_eq!(choices::toggle_value(widget), *on, "{i} switch");
            }
            Kind::Check(on) => {
                assert_eq!(gtk_toggle_button_get_active(widget) != 0, *on, "{i} check")
            }
            Kind::Field(secret) => {
                assert!(
                    string_equals(gtk_entry_get_text(widget), model.value(&item.action)),
                    "{i} entry value"
                );
                assert!(
                    string_equals(gtk_entry_get_placeholder_text(widget), &item.text),
                    "{i} placeholder"
                );
                assert_eq!(
                    gtk_entry_get_visibility(widget) == 0,
                    *secret,
                    "{i} entry privacy"
                );
            }
            Kind::TextArea => assert_eq!(
                editing::text(widget),
                model.value(&item.action),
                "{i} editor"
            ),
            Kind::Calendar(date) => {
                assert_eq!(calendar::value(widget), Some(*date), "{i} calendar")
            }
            Kind::Range(range) => assert_eq!(
                editing::slider_value(widget),
                range.value(model.value(&item.action)),
                "{i} slider"
            ),
            Kind::Tree(_) => assert!(tree::is_tree(widget)),
            Kind::Image(_) => {
                const GTK_IMAGE_PIXBUF: i32 = 1;
                assert_eq!(
                    images::gtk_image_get_storage_type(widget),
                    GTK_IMAGE_PIXBUF,
                    "{i} image"
                );
            }
            Kind::IndeterminateProgress => {}
            Kind::Progress(p) => {
                assert_eq!(
                    gtk_progress_bar_get_fraction(widget),
                    p.clamp(0., 1.),
                    "{i} progress"
                );
            }
            Kind::Icon(symbol, style) => {
                if h.ui.vector_icon(symbol).is_some() {
                    continue;
                }
                if !h.icons.legacy {
                    assert!(
                        icons::verifies_surface(
                            widget,
                            symbol,
                            item.rect[2].min(item.rect[3]),
                            *style
                        ),
                        "{i} cached GTK icon {symbol}"
                    );
                    continue;
                }
                const GTK_IMAGE_ICON_NAME: i32 = 5;
                assert_eq!(
                    gtk_image_get_storage_type(widget),
                    GTK_IMAGE_ICON_NAME,
                    "{i} icon type"
                );
                let mut name = std::ptr::null();
                gtk_image_get_icon_name(widget, &mut name, null_mut());
                let resolved = icons::resolve(symbol);
                assert!(string_equals(name, resolved), "{i} icon name");
                if Icon::from_name(symbol).is_some() {
                    assert_ne!(resolved, icons::MISSING, "{i} missing GTK icon {symbol}");
                }
            }
        }
    }
}

pub fn verify(model: impl Application + Clone + 'static, actions: &[String]) {
    unsafe {
        let window = open(model.clone());
        gtk_widget_show_all(window);
        let legacy_reuse = std::env::var_os("ONBIT_DIAGNOSTIC_GTK_RECREATE").is_some();
        host_mut(|h| {
            h.trace_render = true;
            h.legacy_reuse = legacy_reuse;
        });
        println!(
            "GTK legacy_reuse={legacy_reuse} lazy_icons={}",
            host(|h| h.icons.legacy)
        );
        run_loop(150);
        icons::verify();
        let mut tested = 0;
        let mut counts = [0; 11];
        let mut fields = 0;
        let mut checks = 0;
        let snapshots = std::env::var_os("ONBIT_SNAPSHOTS").map(std::path::PathBuf::from);
        let reader = crate::reader_delay();
        if reader.is_some() || (snapshots.is_some() && std::env::var_os("ONBIT_FOCUS").is_some()) {
            gtk_window_present(window);
            run_loop(350);
        }
        for (page_index, page) in actions.iter().enumerate() {
            println!("gtk_verify_page={page}");
            let mut baseline = model.clone();
            baseline.scenario(page);
            host_mut(|h| {
                h.model = Box::new(baseline.clone());
                h.render();
            });
            settle_slides();
            if let Some(delay) = reader {
                run_loop(100);
                for ordinal in host(|h| crate::reader_targets(&h.ui)) {
                    let target = host(|h| {
                        let (i, item) = crate::preview_controls(&h.ui)
                            .nth(ordinal)
                            .expect("missing reader target");
                        let w = h.widgets[i];
                        if matches!(item.kind, Kind::TextArea | Kind::Tree(_)) {
                            gtk_bin_get_child(w)
                        } else {
                            w
                        }
                    });
                    gtk_window_set_focus(window, null_mut());
                    println!("READER {} {page} {ordinal}", crate::reader_stamp());
                    gtk_widget_grab_focus(target);
                    run_loop(delay);
                    println!(
                        "READER_FOCUS {page} {}",
                        gtk_window_get_focus(window) == target
                    );
                }
                continue;
            }
            let expected = baseline.render().settled(
                &Ui::default(),
                baseline.size(),
                &crate::fonts::label_width,
            );
            host(|h| {
                assert_eq!(h.ui.items, expected.items, "{page} initial UI");
                inspect(h, &baseline);
                if std::env::var_os("ONBIT_A11Y").is_some() {
                    for (i, item) in
                        h.ui.items
                            .iter()
                            .enumerate()
                            .filter(|(_, t)| !t.action.is_empty())
                    {
                        let obj = gtk_widget_get_accessible(h.widgets[i]);
                        let role = atk_role_get_name(atk_object_get_role(obj));
                        assert!(!role.is_null());
                        println!(
                            "AX\t{page_index}\t{}\t{}\t{}",
                            item.action,
                            std::ffi::CStr::from_ptr(role).to_string_lossy(),
                            h.ui.accessible_name(i)
                        );
                    }
                }
                if page == "go:ui.lines" {
                    for (index, item) in h.ui.items.iter().enumerate() {
                        if matches!(item.kind, Kind::TextArea) {
                            editing::verify_history(h.widgets[index]);
                            println!("GTK multiline history=ok");
                        }
                    }
                }
            });
            if let Some(folder) = &snapshots {
                if std::env::var_os("ONBIT_FOCUS").is_some() {
                    let target = host(|h| {
                        crate::preview_controls(&h.ui).next().map(|(i, item)| {
                            let w = h.widgets[i];
                            let target = if matches!(item.kind, Kind::TextArea | Kind::Tree(_)) {
                                gtk_bin_get_child(w)
                            } else {
                                w
                            };
                            (target, item.action.clone())
                        })
                    });
                    if let Some((widget, action)) = target {
                        gtk_window_set_focus_visible(window, 1);
                        gtk_widget_grab_focus(widget);
                        run_loop(100);
                        let mut actual = gtk_window_get_focus(window);
                        let active = gtk_window_is_active(window) != 0;
                        let native = !actual.is_null() && gtk_widget_has_focus(actual) != 0;
                        let mut focused = false;
                        while !actual.is_null() && !focused {
                            focused = actual == widget;
                            actual = gtk_widget_get_parent(actual);
                        }
                        let focused = focused && active && native;
                        println!(
                            "GTK_FOCUS page={page} action={action} focused={focused} active={active} native={native}"
                        );
                    } else {
                        println!("GTK_FOCUS page={page} target=none");
                    }
                }
                let path = folder.join(format!("{page_index:06}.png"));
                snapshot(window, &path);
                println!("SNAPSHOT {} {page}", path.display());
                continue;
            }
            if page == "go:ui.tree" {
                let tree_index = expected
                    .items
                    .iter()
                    .position(|item| matches!(item.kind, Kind::Tree(_)));
                if let Some(index) = tree_index {
                    let (widget, dispatched) = host(|h| (h.widgets[index], h.dispatched));
                    g_object_ref(widget);
                    tree::verify_selection_keeps_expansion(widget);
                    host(|h| {
                        assert_eq!(h.widgets[index], widget, "native tree remounted");
                        assert_eq!(
                            h.dispatched,
                            dispatched + 1,
                            "native tree selection was not dispatched"
                        );
                    });
                    g_object_unref(widget);
                    host_mut(|h| {
                        h.model = Box::new(baseline.clone());
                        h.render();
                    });
                    settle_slides();
                    println!("GTK tree expansion and selection=ok");
                }
            }
            for (i, item) in expected.items.iter().enumerate() {
                counts[match item.kind {
                    Kind::Text(_) => 0,
                    Kind::Box(..) => 1,
                    Kind::Icon(..) => 2,
                    Kind::Btn(_) => 3,
                    Kind::Field(_) => 4,
                    Kind::Check(_) | Kind::Switch(_) | Kind::Radio { .. } => 5,
                    Kind::Progress(_) | Kind::IndeterminateProgress => 6,
                    Kind::Image(_) => 7,
                    Kind::TextArea => 8,
                    Kind::Range(_) | Kind::Tree(_) => 9,
                    Kind::Calendar(_) => 10,
                    Kind::NativeSurface(_) => continue,
                }] += 1;
                // The tree receives native row selections in verify_selection_keeps_expansion above.
                if item.action.is_empty() || matches!(item.kind, Kind::TextArea | Kind::Tree(_)) {
                    continue;
                }
                let mut expected_model = baseline.clone();
                host_mut(|h| {
                    h.model = Box::new(baseline.clone());
                    h.render();
                });
                settle_slides();
                let (widget, before) = host(|h| (h.widgets[i], h.dispatched));
                if matches!(item.kind, Kind::Field(_)) {
                    let value = format!("한글 입력 {i}");
                    gtk_entry_set_text(widget, c(&value).as_ptr());
                    expected_model.edit(&item.action, value);
                    fields += 1;
                }
                if matches!(item.kind, Kind::Check(_)) {
                    checks += 1;
                }
                if matches!(item.kind, Kind::Btn(onbit_core::Button::Primary))
                    && let Some((editor, area)) = expected
                        .items
                        .iter()
                        .enumerate()
                        .find(|(_, candidate)| matches!(candidate.kind, Kind::TextArea))
                {
                    let native = host(|h| h.widgets[editor]);
                    let key = &area.action;
                    let sample = "한글 테스트\n둘째 줄";
                    editing::set_text(native, sample);
                    expected_model.edit(key, sample.into());
                }
                let slider = if let Kind::Range(range) = item.kind {
                    let value = range.sample(expected_model.value(&item.action));
                    expected_model.edit(&item.action, value.to_string());
                    Some(value)
                } else {
                    None
                };
                let date = if let Kind::Calendar(date) = item.kind {
                    let next = crate::adjacent_calendar_date(date);
                    expected_model.edit(&item.action, next.to_string());
                    Some(next)
                } else {
                    None
                };
                expected_model.dispatch(&item.event());
                let component = page.contains("ui.");
                if component {
                    flush(window);
                }
                let started = Instant::now();
                if let Some(value) = slider {
                    editing::gtk_range_set_value(widget, f64::from(value));
                } else if let Some(date) = date {
                    calendar::set(widget, date);
                } else {
                    activate(widget, &item.kind);
                }
                if component {
                    let activate_ms = started.elapsed().as_secs_f64() * 1000.;
                    let stats = host(|h| h.render_stats);
                    let flush = flush_traced(window, true);
                    let total_ms = started.elapsed().as_secs_f64() * 1000.;
                    let action = item.event();
                    println!("TIME {page} {i} {total_ms:.4} {action}");
                    println!(
                        "GTK_PHASE {page} {i} render_ms={:.4} activate_ms={activate_ms:.4} flush_ms={:.4} mounted={} removed={} updated={} reordered={} icon_hits={} icon_misses={} resize_ms={:.4} paint_ms={:.4} events_ms={:.4} {action}",
                        stats.ms,
                        total_ms - activate_ms,
                        stats.mounted,
                        stats.removed,
                        stats.updated,
                        stats.reordered,
                        stats.icon_hits,
                        stats.icon_misses,
                        flush.resize_ms,
                        flush.paint_ms,
                        flush.events_ms,
                    );
                }
                // Count the dispatch before the transition renders again.
                assert_eq!(
                    host(|h| h.dispatched),
                    before + 1,
                    "{page} #{i} {:?}",
                    item.action
                );
                settle_slides();
                host(|h| {
                    let expected_ui =
                        expected_model
                            .render()
                            .settled(&h.ui, h.size, &crate::fonts::label_width);
                    assert!(
                        h.ui.items == expected_ui.items,
                        "{page} #{i} {:?} UI differs",
                        item.action
                    );
                    if matches!(item.kind, Kind::Field(_)) {
                        assert!(
                            h.model.value(&item.action) == expected_model.value(&item.action),
                            "{page} #{i} {:?} entry result differs",
                            item.action
                        );
                    }
                    inspect(h, &expected_model);
                });
                tested += 1;
            }
            flush(window);
        }
        if reader.is_some() {
            println!("Reader traversal ended. Check external audio separately.");
            close(window);
            return;
        }
        println!(
            "GTK verify passed pages={} actions={tested} fields={fields} checks={checks} native_widgets={} labels={} panels={} icons={} buttons={} entries={} checkboxes={} progress={} images={} editors={} sliders={} calendars={}",
            actions.len(),
            counts.iter().sum::<usize>(),
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            counts[4],
            counts[5],
            counts[6],
            counts[7],
            counts[8],
            counts[9],
            counts[10]
        );
        close(window);
    }
}

fn cpu_ms() -> f64 {
    // glibc clock() reports process CPU at CLOCKS_PER_SEC = 1,000,000.
    unsafe { clock() as f64 / 1000. }
}

fn series(name: &str, mut action: impl FnMut(usize) -> f64) {
    const N: usize = 200;
    let mut values = [0.; N];
    let cpu = cpu_ms();
    let start = Instant::now();
    let paints = PAINTS.get();
    for (i, value) in values.iter_mut().enumerate() {
        *value = action(i);
    }
    let wall = start.elapsed().as_secs_f64() * 1000.;
    let used = cpu_ms() - cpu;
    values.sort_by(f64::total_cmp);
    let q = |p: usize| values[(N * p).div_ceil(100) - 1];
    println!(
        "{name} n={N} p50={:.3} p95={:.3} p99={:.3} max={:.3} ms over16.67={} wall_ms={wall:.2} cpu_ms={used:.2} gtk_paints={}",
        q(50),
        q(95),
        q(99),
        q(100),
        values.iter().filter(|&&ms| ms > 1000. / 60.).count(),
        PAINTS.get() - paints
    );
}

fn control(key: &str) -> (Ptr, Kind, usize) {
    host(|h| {
        let i =
            h.ui.items
                .iter()
                .position(|item| item.action == key)
                .unwrap_or_else(|| panic!("missing benchmark control {key}"));
        (h.widgets[i], h.ui.items[i].kind.clone(), h.dispatched)
    })
}

unsafe fn press(window: Ptr, key: &str) -> f64 {
    let (widget, kind, before) = control(key);
    let start = Instant::now();
    activate(widget, &kind);
    let flushing = Instant::now();
    flush(window);
    let end = Instant::now();
    let elapsed = end.duration_since(start).as_secs_f64() * 1000.;
    crate::timing::submitted(start, flushing, end);
    assert_eq!(host(|h| h.dispatched), before + 1, "action {key}");
    elapsed
}

pub fn benchmark(model: impl Application + 'static, field: &str, sets: &[(&str, &str, &str)]) {
    unsafe {
        let window = open(model);
        gtk_widget_show_all(window);
        g_signal_connect_data(
            window,
            c"draw".as_ptr(),
            count_paint as *const c_void,
            null_mut(),
            null_mut(),
            0,
        );
        run_loop(300);
        assert_ne!(gtk_widget_get_mapped(window), 0, "GTK window is not mapped");
        let cpu = cpu_ms();
        let idle = Instant::now();
        run_loop(3000);
        println!(
            "idle_wall_ms={:.1} idle_cpu_ms={:.3}",
            idle.elapsed().as_secs_f64() * 1000.,
            cpu_ms() - cpu
        );
        let (entry, kind, _) = control(field);
        assert!(matches!(kind, Kind::Field(false)), "benchmark entry");
        gtk_widget_grab_focus(entry);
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
        let mut phases = Vec::with_capacity(200);
        series("committed-text", |i| {
            let str = stages[i % stages.len()];
            let value = c(str);
            let t = Instant::now();
            gtk_entry_set_text(entry, value.as_ptr());
            let edited = Instant::now();
            flush(window);
            let end = Instant::now();
            let elapsed = end.duration_since(t).as_secs_f64() * 1000.;
            phases.push([
                edited.duration_since(t).as_secs_f64() * 1000.,
                end.duration_since(edited).as_secs_f64() * 1000.,
            ]);
            assert!(string_equals(gtk_entry_get_text(entry), str));
            elapsed
        });
        crate::timing::input_phases(std::io::stdout().lock(), &phases).unwrap();
        println!("commit=ok submit_ms={:.3}", press(window, field));
        assert!(host(|h| h.model.value(field) == "한글"));
        for full in [true, false] {
            host_mut(|h| h.full_rebuild = full);
            println!("full_rebuild={full}");
            for &(name, a, b) in sets {
                for i in 0..10 {
                    press(window, if i % 2 == 0 { a } else { b });
                }
                let created = host(|h| h.created);
                crate::timing::begin(200);
                series(name, |i| press(window, if i % 2 == 0 { a } else { b }));
                crate::timing::report(std::io::stdout().lock(), name, 200).unwrap();
                println!("created={}", host(|h| h.created) - created);
            }
        }
        if let Some(&(_, dark, light)) = sets.iter().find(|s| s.0 == "mode") {
            // Also sample individual clicks with no pending previous transition.
            crate::timing::begin(40);
            for i in 0..40 {
                run_loop(200);
                let key = if i % 2 == 0 { dark } else { light };
                press(window, key);
            }
            crate::timing::report(std::io::stdout().lock(), "spaced_mode", 40).unwrap();
        }
        close(window);
    }
}

// Render the gallery widget tree with GTK's own draw path, without reading
// pixels from the desktop or relying on the window being unobstructed.
unsafe fn snapshot(window: Ptr, path: &std::path::Path) {
    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_widget_draw(widget: Ptr, cr: Ptr);
        fn gtk_widget_get_allocated_width(widget: Ptr) -> i32;
        fn gtk_widget_get_allocated_height(widget: Ptr) -> i32;
    }
    #[link(name = "cairo")]
    unsafe extern "C" {
        fn cairo_image_surface_create(format: i32, width: i32, height: i32) -> Ptr;
        fn cairo_create(surface: Ptr) -> Ptr;
        fn cairo_destroy(cr: Ptr);
        fn cairo_surface_write_to_png(surface: Ptr, path: Str) -> i32;
        fn cairo_surface_destroy(surface: Ptr);
    }
    run_loop(60);
    flush(window);
    let surface = cairo_image_surface_create(
        1,
        gtk_widget_get_allocated_width(window),
        gtk_widget_get_allocated_height(window),
    );
    let cr = cairo_create(surface);
    gtk_widget_draw(window, cr);
    cairo_destroy(cr);
    let status = cairo_surface_write_to_png(surface, c(&path.to_string_lossy()).as_ptr());
    cairo_surface_destroy(surface);
    assert_eq!(status, 0, "gallery PNG");
}
