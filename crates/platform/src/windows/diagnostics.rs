//! Development diagnostics for the actual Win32 window and controls.
use super::*;
use std::io::{self, Write};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SetActiveWindow, VK_BACK};
use windows_sys::core::BOOL;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> HANDLE;
    fn GetProcessTimes(
        process: HANDLE,
        created: *mut FILETIME,
        exited: *mut FILETIME,
        kernel: *mut FILETIME,
        user: *mut FILETIME,
    ) -> BOOL;
}

fn report(operation: impl FnOnce(&mut dyn Write) -> io::Result<bool>) {
    let result = (|| -> io::Result<bool> {
        let mut out: Box<dyn Write> = match std::env::var_os("ONBIT_REPORT") {
            Some(path) => Box::new(std::fs::File::create(path)?),
            None => Box::new(io::stdout()),
        };
        let passed = operation(&mut out)?;
        out.flush()?;
        Ok(passed)
    })();
    match result {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn cpu_ms() -> Option<f64> {
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    let units = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ok != 0).then(|| (units(kernel) + units(user)) as f64 / 10_000.)
}

fn read_host<T>(f: impl FnOnce(&Host) -> T) -> T {
    HOST.with(|host| f(host.borrow().as_ref().unwrap()))
}

fn update_host<T>(f: impl FnOnce(&mut Host) -> T) -> T {
    HOST.with(|host| f(host.borrow_mut().as_mut().unwrap()))
}

unsafe fn flush(hwnd: HWND) {
    RedrawWindow(hwnd, null(), null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN);
    GdiFlush();
}

unsafe fn drain() {
    let mut msg = MSG::default();
    // Pump the same thread queue as the app. UI Automation and COM use
    // hidden windows that are not descendants of the gallery HWND.
    while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
        process_message(&msg);
    }
}

unsafe fn settle_slides() {
    crate::slide::settle(
        || read_host(|h| h.clock.1.active()),
        || {
            std::thread::sleep(Duration::from_millis(10));
            unsafe { drain() }
        },
    );
}

unsafe fn field_text(hwnd: HWND) -> String {
    let cap = GetWindowTextLengthW(hwnd) + 1;
    let mut buf = vec![0; cap as usize];
    let used = GetWindowTextW(hwnd, buf.as_mut_ptr(), cap) as usize;
    String::from_utf16_lossy(&buf[..used])
}

fn control(index: usize) -> Option<HWND> {
    read_host(|host| {
        host.children
            .iter()
            .find(|c| c.index == index)
            .map(|c| c.hwnd)
    })
}

fn action_index(key: &str) -> io::Result<usize> {
    read_host(|host| host.ui.items.iter().position(|it| it.action == key))
        .ok_or_else(|| io::Error::other(format!("missing action {key}")))
}

unsafe fn press(hwnd: HWND, index: usize, field: bool) -> io::Result<f64> {
    let sender = control(index)
        .ok_or_else(|| io::Error::other(format!("missing native control at index {index}")))?;
    let before = read_host(|h| h.revision);
    let start = Instant::now();
    if field {
        SetFocus(sender);
        if GetFocus() != sender {
            return Err(io::Error::other("could not focus input control"));
        }
        let msg = MSG {
            hwnd: sender,
            message: WM_KEYDOWN,
            wParam: VK_RETURN as usize,
            ..Default::default()
        };
        process_message(&msg);
    } else {
        SendMessageW(sender, BM_CLICK, 0, 0);
    }
    drain();
    let flushing = Instant::now();
    flush(hwnd);
    let end = Instant::now();
    let elapsed = end.duration_since(start).as_secs_f64() * 1000.;
    crate::timing::submitted(start, flushing, end);
    if read_host(|h| h.revision) != before + 1 {
        return Err(io::Error::other(format!(
            "action not delivered exactly once at index {index}"
        )));
    }
    Ok(elapsed)
}

fn series(
    out: &mut dyn Write,
    name: &str,
    mut operation: impl FnMut(usize) -> io::Result<f64>,
) -> io::Result<()> {
    const SAMPLES: usize = 200;
    let before = cpu_ms();
    let start = Instant::now();
    let mut times = (0..SAMPLES)
        .map(&mut operation)
        .collect::<io::Result<Vec<_>>>()?;
    let wall = start.elapsed().as_secs_f64() * 1000.;
    let cpu = before.zip(cpu_ms()).map(|(a, b)| b - a);
    times.sort_by(f64::total_cmp);
    let q = |percent: usize| times[(SAMPLES * percent).div_ceil(100) - 1];
    writeln!(
        out,
        "{name} n={SAMPLES} p50={:.3} p95={:.3} p99={:.3} max={:.3} ms over16.67={} wall_ms={wall:.2} cpu_ms={cpu:?}",
        q(50),
        q(95),
        q(99),
        q(100),
        times.iter().filter(|t| **t > 1000. / 60.).count()
    )?;
    out.flush()
}

unsafe fn pump_for(duration: Duration) {
    let start = Instant::now();
    while start.elapsed() < duration {
        drain();
        let remaining = duration.saturating_sub(start.elapsed());
        MsgWaitForMultipleObjects(
            0,
            null(),
            0,
            remaining.as_millis().clamp(1, u32::MAX as u128) as u32,
            QS_ALLINPUT,
        );
    }
}

/// Drive typed actions on a real window. The returned duration ends before paint.
pub fn measure_actions(
    model: impl Application + 'static,
    suite: impl FnOnce(&mut dyn FnMut(&onbit_core::Action) -> crate::ActionTiming),
) {
    with_window(model, false, |hwnd| unsafe {
        SetActiveWindow(hwnd);
        flush(hwnd);
        pump_for(Duration::from_millis(300));
        suite(&mut |event| {
            let elapsed = crate::timing::one(|| dispatch_event(hwnd, event));
            flush(hwnd);
            pump_for(Duration::from_millis(20));
            elapsed
        });
    });
}

pub fn benchmark(model: impl Application + 'static, field: &str, sets: &[(&str, &str, &str)]) {
    report(|out| {
        writeln!(
            out,
            "Win32 benchmark endpoint=RedrawWindow+GdiFlush pid={}",
            std::process::id()
        )?;
        let mut result = Ok(());
        with_window(model, false, |hwnd| unsafe {
            result = measure(hwnd, field, sets, out);
        });
        if let Err(error) = result {
            writeln!(out, "FAIL {error}")?;
            return Ok(false);
        }
        Ok(true)
    });
}

unsafe fn measure(
    hwnd: HWND,
    field: &str,
    sets: &[(&str, &str, &str)],
    out: &mut dyn Write,
) -> io::Result<()> {
    SetActiveWindow(hwnd);
    flush(hwnd);
    let sample = |duration| pump_for(duration);
    sample(Duration::from_millis(300));
    let wall = Instant::now();
    let before = cpu_ms();
    sample(Duration::from_secs(3));
    let cpu = before.zip(cpu_ms()).map(|(a, b)| b - a);
    writeln!(
        out,
        "idle_wall_ms={:.1} idle_cpu_ms={cpu:?}",
        wall.elapsed().as_secs_f64() * 1000.
    )?;
    let index = action_index(field)?;
    let input = control(index).ok_or_else(|| io::Error::other("missing input"))?;
    SetFocus(input);
    // Send committed UTF-16 to the real edit control. Physical Korean IME
    // composition and its candidate window are exercised separately in GUI QA.
    for _ in 0..10 {
        SendMessageW(input, WM_CHAR, '한' as usize, 1);
        SendMessageW(input, WM_CHAR, VK_BACK as usize, 1);
        flush(hwnd);
    }
    let mut phases = Vec::with_capacity(200);
    series(out, "edit-char", |i| {
        let key = if i.is_multiple_of(2) {
            '한' as usize
        } else {
            VK_BACK as usize
        };
        let start = Instant::now();
        SendMessageW(input, WM_CHAR, key, 1);
        let edited = Instant::now();
        drain();
        flush(hwnd);
        let end = Instant::now();
        let elapsed = end.duration_since(start).as_secs_f64() * 1000.;
        phases.push([
            edited.duration_since(start).as_secs_f64() * 1000.,
            end.duration_since(edited).as_secs_f64() * 1000.,
        ]);
        let expected = if i.is_multiple_of(2) { "한" } else { "" };
        if field_text(input) != expected {
            return Err(io::Error::other("native editor changed unexpectedly"));
        }
        Ok(elapsed)
    })?;
    crate::timing::input_phases(&mut *out, &phases)?;
    SendMessageW(input, WM_CHAR, '한' as usize, 1);
    SendMessageW(input, WM_CHAR, '글' as usize, 1);
    let ms = press(hwnd, index, true)?;
    if !read_host(|host| host.app.borrow().value(field) == "한글") {
        return Err(io::Error::other(
            "submitted value was not transferred to the model",
        ));
    }
    writeln!(out, "commit=ok submit_ms={ms:.3}")?;
    for full in [true, false] {
        update_host(|host| host.full_rebuild = full);
        writeln!(out, "full_rebuild={full}")?;
        for &(name, first, second) in sets {
            let pair = |i: usize| if i.is_multiple_of(2) { first } else { second };
            for i in 0..10 {
                press(hwnd, action_index(pair(i))?, false)?;
            }
            let before = read_host(|host| host.created);
            crate::timing::begin(200);
            series(out, name, |i| press(hwnd, action_index(pair(i))?, false))?;
            crate::timing::report(&mut *out, name, 200)?;
            writeln!(out, "created={}", read_host(|host| host.created) - before)?;
        }
        if !full && let Some(&(_, dark, light)) = sets.iter().find(|s| s.0 == "mode") {
            // Also sample individual clicks with no pending previous transition.
            crate::timing::begin(40);
            for i in 0..40 {
                sample(Duration::from_millis(200));
                let key = if i % 2 == 0 { dark } else { light };
                press(hwnd, action_index(key)?, false)?;
            }
            crate::timing::report(&mut *out, "spaced_mode", 40)?;
        }
    }
    Ok(())
}

pub fn verify(model: impl Application + Clone + 'static, actions: &[String]) {
    report(|out| {
        let mut result = Ok(false);
        with_window(model.clone(), false, |hwnd| unsafe {
            result = verify_window(hwnd, model, actions, out);
        });
        result
    });
}

unsafe fn compare(hwnd: HWND, expected: &mut impl Application) -> io::Result<()> {
    settle_slides();
    // Focus and scroll requests can change the text or rows the app renders.
    read_host(|host| {
        for area in &host.ui.scrolls {
            expected.scrolled(&area.key, area.position());
        }
    });
    let ui = expected
        .render()
        .settled(&Ui::default(), expected.size(), &crate::fonts::label_width);
    #[cfg(any(feature = "svg", feature = "png"))]
    let ui = {
        let mut ui = ui;
        if ui
            .items
            .iter()
            .any(|i| matches!(&i.kind, Kind::Image(r) if r.fits_frame()))
        {
            // Compare the resolved pixels at the window's scale, then deliver
            // the worker's pending redraw to the native window.
            ui.resolve_snapshot_images(read_host(|host| host.scale));
            drain();
        }
        ui
    };
    read_host(|host| {
        if host.ui.items != ui.items || host.ui.dark != ui.dark || host.ui.theme != ui.theme {
            return Err(io::Error::other(
                "native event produced a different screen model",
            ));
        }
        let expected_count = ui
            .items
            .iter()
            .filter(|it| control_key(it).is_some())
            .count();
        if host.children.len() != expected_count {
            return Err(io::Error::other(
                "native control count differs from the screen model",
            ));
        }
        for child in &host.children {
            let item = &ui.items[child.index];
            if GetParent(child.hwnd) != host.native_parent(hwnd, child.index)
                || IsWindowVisible(child.hwnd) == 0
                || GetDlgCtrlID(child.hwnd) != (child.index + 100) as i32
            {
                return Err(io::Error::other(format!(
                    "invalid native handle at index {}",
                    child.index
                )));
            }
            let valid = match item.kind {
                Kind::Field(secret) => {
                    let masked =
                        GetWindowLongPtrW(child.hwnd, GWL_STYLE) & ES_PASSWORD as isize != 0;
                    masked == secret
                        && editing::check_line(child.hwnd, ui.dark, &item.text)
                        && field_text(child.hwnd) == expected.value(&item.action)
                }
                Kind::TextArea => {
                    editing::normalized(&field_text(child.hwnd)) == expected.value(&item.action)
                }
                Kind::Calendar(date) => calendar::value(child.hwnd) == Some(date),
                Kind::Range(range) => {
                    editing::range_pos(child.hwnd) == range.value(expected.value(&item.action))
                }
                Kind::Radio { on, .. } => {
                    let style = GetWindowLongPtrW(child.hwnd, GWL_STYLE) as i32;
                    style & BS_TYPEMASK == BS_AUTORADIOBUTTON
                        && style as u32 & WS_GROUP == native_group(&ui, child.index)
                        && SendMessageW(child.hwnd, BM_GETCHECK, 0, 0) == isize::from(on)
                }
                Kind::Switch(on) => {
                    let style = GetWindowLongPtrW(child.hwnd, GWL_STYLE) as i32;
                    style & BS_TYPEMASK == BS_AUTOCHECKBOX
                        && SendMessageW(child.hwnd, BM_GETCHECK, 0, 0) == isize::from(on)
                        && field_text(child.hwnd) == item.text
                }
                Kind::Tree(ref model) => {
                    let count = SendMessageW(child.hwnd, TVM_GETCOUNT, 0, 0) as usize;
                    count >= model.roots.len()
                }
                Kind::Check(on) => {
                    let wanted = if host.ui.is_mixed(child.index) {
                        BST_INDETERMINATE as isize
                    } else {
                        isize::from(on)
                    };
                    SendMessageW(child.hwnd, BM_GETCHECK, 0, 0) == wanted
                }
                Kind::Progress(value) => {
                    SendMessageW(child.hwnd, PBM_GETPOS, 0, 0) as usize == progress(value)
                }
                Kind::IndeterminateProgress => {
                    GetWindowLongPtrW(child.hwnd, GWL_STYLE) & PBS_MARQUEE as isize != 0
                }
                Kind::Btn(_) => {
                    field_text(child.hwnd) == control_label(&ui, child.index)
                        && (GetWindowLongPtrW(child.hwnd, GWL_STYLE) & BS_TYPEMASK as isize)
                            == BS_OWNERDRAW as isize
                }
                Kind::NativeSurface(_) => true,
                _ => false,
            };
            if !valid {
                return Err(io::Error::other(format!(
                    "invalid native property at index {}",
                    child.index
                )));
            }
        }
        Ok(())
    })
}

unsafe fn verify_window(
    hwnd: HWND,
    model: impl Application + Clone + 'static,
    actions: &[String],
    out: &mut dyn Write,
) -> io::Result<bool> {
    let start = Instant::now();
    let mut attempted = 0;
    let mut failures = 0;
    let mut no_change = 0;
    let missing = read_host(|host| host.icons.missing(hwnd));
    for icon in &missing {
        writeln!(out, "FAIL missing Win32 native icon {}", icon.as_str())?;
    }
    failures += missing.len();
    writeln!(
        out,
        "native_icons={}/{}",
        Icon::ALL.len() - missing.len(),
        Icon::ALL.len()
    )?;
    SetActiveWindow(hwnd);
    let trace = std::env::var_os("ONBIT_TRACE_ACTIONS").is_some();
    let snapshots = std::env::var_os("ONBIT_SNAPSHOTS").map(std::path::PathBuf::from);
    for (page_index, page) in actions.iter().enumerate() {
        let mut initial = model.clone();
        initial.scenario(page);
        let ui =
            initial
                .render()
                .settled(&Ui::default(), initial.size(), &crate::fonts::label_width);
        let restore = || {
            update_host(|host| {
                *host.app.get_mut() = Box::new(initial.clone());
                host.render(hwnd);
            });
            settle_slides();
        };
        restore();
        flush(hwnd);
        if let Some(delay) = crate::reader_delay() {
            if page_index == 0 {
                SetForegroundWindow(hwnd);
                let deadline = Instant::now() + Duration::from_secs(60);
                while GetForegroundWindow() != hwnd {
                    if Instant::now() >= deadline {
                        return Err(io::Error::other("reader needs foreground window"));
                    }
                    drain();
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            for ordinal in crate::reader_targets(&ui) {
                let index = crate::preview_controls(&ui)
                    .nth(ordinal)
                    .expect("missing reader target")
                    .0;
                let target = control(index).expect("missing native control");
                SetFocus(null_mut());
                drain();
                if GetForegroundWindow() != hwnd {
                    return Err(io::Error::other("reader lost foreground"));
                }
                writeln!(out, "READER {} {page} {ordinal}", crate::reader_stamp())?;
                out.flush()?;
                SetFocus(target);
                let until = Instant::now() + Duration::from_millis(u64::from(delay));
                while Instant::now() < until {
                    drain();
                    std::thread::sleep(Duration::from_millis(10));
                }
                writeln!(out, "READER_FOCUS {page} {}", GetFocus() == target)?;
            }
            continue;
        }
        if let Some(folder) = &snapshots {
            if std::env::var_os("ONBIT_FOCUS").is_some() {
                let target = crate::preview_controls(&ui).find_map(|(index, item)| {
                    let native = control(index)?;
                    (IsWindowVisible(native) != 0 && IsWindowEnabled(native) != 0)
                        .then_some((index, item, native))
                });
                if let Some((index, item, native)) = target {
                    // Show keyboard focus cues even if the last input was a mouse click.
                    SendMessageW(
                        hwnd,
                        WM_CHANGEUISTATE,
                        UIS_CLEAR as usize | ((UISF_HIDEFOCUS as usize) << 16),
                        0,
                    );
                    SetFocus(native);
                    read_host(|h| h.invalidate_choices(hwnd));
                    drain();
                    flush(hwnd);
                    writeln!(
                        out,
                        "FOCUS {page} [{index}] {} success={}",
                        item.action,
                        GetFocus() == native
                    )?;
                } else {
                    writeln!(out, "FOCUS {page} no eligible preview control")?;
                }
            }
            let path = folder.join(format!("{page_index:06}.bmp"));
            snapshot(hwnd, &path)?;
            writeln!(out, "SNAPSHOT {} {page}", path.display())?;
            continue;
        }
        if read_host(|host| {
            host.cache
                .iter()
                .flat_map(|scene| &scene.children)
                .any(|child| {
                    IsWindowVisible(child.hwnd) != 0
                        || GetWindowLongPtrW(child.hwnd, GWLP_USERDATA) != 0
                })
        }) {
            failures += 1;
            writeln!(
                out,
                "FAIL {page} cached HWND still visible or accepts events"
            )?;
        }
        if let Err(error) = compare(hwnd, &mut initial.clone()) {
            failures += 1;
            writeln!(out, "FAIL {page} initial: {error}")?;
        }
        if std::env::var_os("ONBIT_A11Y").is_some() {
            use windows::{
                Win32::{
                    System::Variant::VARIANT,
                    UI::Accessibility::{AccessibleObjectFromWindow, IAccessible},
                },
                core::Interface,
            };
            for (i, item) in ui
                .items
                .iter()
                .enumerate()
                .filter(|(_, t)| !t.action.is_empty())
            {
                let mut raw = null_mut();
                let mut role = None;
                let mut name = String::new();
                if let Some(child) = control(i)
                    && AccessibleObjectFromWindow(
                        ComWindow(child),
                        OBJID_CLIENT as u32,
                        &IAccessible::IID,
                        &mut raw,
                    )
                    .is_ok()
                    && !raw.is_null()
                {
                    let acc = IAccessible::from_raw(raw);
                    let id = VARIANT::from(0i32);
                    role = acc
                        .get_accRole(&id)
                        .ok()
                        .and_then(|x| i32::try_from(&x).ok());
                    name = acc.get_accName(&id).unwrap_or_default().to_string();
                }
                writeln!(
                    out,
                    "AX\t{page_index}\t{}\t{}\t{}",
                    item.action,
                    role.unwrap_or_default(),
                    name
                )?;
            }
        }
        if std::env::var_os("ONBIT_A11Y").is_some()
            && let Some(i) = ui.choice_key(onbit_core::forms::ChoiceKey::Dismiss, None)
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture;
            let outside = ui.items.iter().enumerate().find_map(|(j, t)| {
                (matches!(t.kind, Kind::Btn(_))
                    && ui.picker_part(j).is_none()
                    && !t.action.is_empty())
                .then(|| control(j).map(|child| (child, t.event())))
                .flatten()
            });
            let target = outside.as_ref().map_or(hwnd, |o| o.0);
            let mut msg = MSG {
                hwnd: target,
                message: WM_LBUTTONDOWN,
                pt: POINT { x: 5, y: 5 },
                lParam: 0x50005,
                wParam: 1,
                ..Default::default()
            };
            if ClientToScreen(target, &mut msg.pt) == 0 {
                return Err(io::Error::last_os_error());
            }
            let dismissed = pointer::message(hwnd, &msg);
            msg.message = WM_LBUTTONUP;
            pointer::message(hwnd, &msg);
            let mut closed = initial.clone();
            closed.dispatch(&ui.items[i].event());
            flush(hwnd);
            if !dismissed || GetCapture() == hwnd || compare(hwnd, &mut closed).is_err() {
                return Err(io::Error::other(format!(
                    "outside click failed to dismiss or release capture on {page}"
                )));
            }
            writeln!(out, "DISMISS {page} capture=released")?;
            if let Some((child, action)) = outside
                && IsWindow(child) != 0
            {
                msg.message = WM_LBUTTONDBLCLK;
                process_message(&msg);
                msg.message = WM_LBUTTONUP;
                msg.wParam = 0;
                process_message(&msg);
                drain();
                closed.dispatch(&action);
                compare(hwnd, &mut closed)?;
                writeln!(out, "SECOND_CLICK {page} {action}")?;
            }
            restore();
            flush(hwnd);
        }
        let mut tested = 0;
        for (index, item) in ui
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| !it.action.is_empty() && !matches!(it.kind, Kind::TextArea))
        {
            attempted += 1;
            let mut expected = initial.clone();
            restore();
            let field = matches!(item.kind, Kind::Field(_));
            let result = (|| -> io::Result<()> {
                if field {
                    let input = control(index).ok_or_else(|| io::Error::other("missing editor"))?;
                    SetWindowTextW(input, wide("한글 테스트").as_ptr());
                    expected.edit(&item.action, "한글 테스트".into());
                }
                if matches!(item.kind, Kind::Btn(onbit_core::Button::Primary))
                    && let Some((editor, area)) = ui
                        .items
                        .iter()
                        .enumerate()
                        .find(|(_, candidate)| matches!(candidate.kind, Kind::TextArea))
                {
                    let native = control(editor)
                        .ok_or_else(|| io::Error::other("missing multiline editor"))?;
                    let key = &area.action;
                    let sample = "한글 테스트\n둘째 줄";
                    editing::set_multiline(native, sample);
                    expected.edit(key, sample.into());
                }
                let slider = if let Kind::Range(range) = item.kind {
                    let value = range.sample(expected.value(&item.action));
                    expected.edit(&item.action, value.to_string());
                    Some((range.min() == value, value))
                } else {
                    None
                };
                let date = if let Kind::Calendar(date) = item.kind {
                    let next = crate::adjacent_calendar_date(date);
                    expected.edit(&item.action, next.to_string());
                    Some((date, next))
                } else {
                    None
                };
                let tree_selection = if let Kind::Tree(model) = &item.kind {
                    let native = control(index).ok_or_else(|| io::Error::other("missing tree"))?;
                    let root = SendMessageW(native, TVM_GETNEXTITEM, TVGN_ROOT as usize, 0);
                    let current = SendMessageW(native, TVM_GETNEXTITEM, TVGN_CARET as usize, 0);
                    if root == 0 {
                        return Ok(());
                    }
                    let (handle, node) = if root == current {
                        let next = SendMessageW(native, TVM_GETNEXTITEM, TVGN_NEXT as usize, root);
                        if next == 0 {
                            return Ok(());
                        }
                        (next, &model.roots[1])
                    } else {
                        (root, &model.roots[0])
                    };
                    expected.dispatch(
                        &item
                            .event()
                            .with(onbit_core::Input::Tree(node.key.clone(), None)),
                    );
                    Some((native, handle))
                } else {
                    expected.dispatch(&item.event());
                    None
                };
                let unchanged = !field && {
                    let next = expected.render();
                    next.settled(&ui, expected.size(), &crate::fonts::label_width)
                        .items
                        == ui.items
                };
                if unchanged {
                    no_change += 1;
                    writeln!(out, "NO_VISIBLE_CHANGE {page} [{index}] {}", item.action)?;
                }
                let elapsed = if let Some((native, handle)) = tree_selection {
                    let revision = read_host(|host| host.revision);
                    let started = Instant::now();
                    SendMessageW(native, TVM_SELECTITEM, TVGN_CARET as usize, handle);
                    drain();
                    flush(hwnd);
                    if read_host(|host| host.revision) != revision + 1 {
                        return Err(io::Error::other(
                            "tree row selection not delivered exactly once",
                        ));
                    }
                    started.elapsed().as_secs_f64() * 1000.
                } else if let Some((use_home, value)) = slider {
                    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_END, VK_HOME};
                    let native =
                        control(index).ok_or_else(|| io::Error::other("missing slider"))?;
                    let key = if use_home { VK_HOME } else { VK_END } as usize;
                    let revision = read_host(|host| host.revision);
                    let started = Instant::now();
                    SendMessageW(native, WM_KEYDOWN, key, 0);
                    SendMessageW(native, WM_KEYUP, key, 0);
                    drain();
                    flush(hwnd);
                    if editing::range_pos(native) != value
                        || read_host(|host| host.revision) != revision + 1
                    {
                        return Err(io::Error::other(
                            "slider did not move or dispatch exactly once",
                        ));
                    }
                    started.elapsed().as_secs_f64() * 1000.
                } else if let Some((previous, sample)) = date {
                    let native =
                        control(index).ok_or_else(|| io::Error::other("missing calendar"))?;
                    // Show keyboard focus cues even if the last input was a mouse click.
                    SendMessageW(
                        hwnd,
                        WM_CHANGEUISTATE,
                        UIS_CLEAR as usize | ((UISF_HIDEFOCUS as usize) << 16),
                        0,
                    );
                    SetFocus(native);
                    read_host(|h| h.invalidate_choices(hwnd));
                    let key = if sample > previous { VK_RIGHT } else { VK_LEFT } as usize;
                    let revision = read_host(|host| host.revision);
                    let started = Instant::now();
                    SendMessageW(native, WM_KEYDOWN, key, 0);
                    SendMessageW(native, WM_KEYUP, key, 0);
                    drain();
                    flush(hwnd);
                    if calendar::value(native) != Some(sample)
                        || read_host(|host| host.revision) != revision + 1
                    {
                        return Err(io::Error::other("calendar did not select adjacent day"));
                    }
                    started.elapsed().as_secs_f64() * 1000.
                } else {
                    press(hwnd, index, field)?
                };
                if page.contains("ui.") {
                    writeln!(out, "TIME {page} {index} {elapsed:.4} {}", item.event())?;
                }
                compare(hwnd, &mut expected)?;
                if trace {
                    writeln!(
                        out,
                        "CHECK {page} [{index}] {} {}",
                        if unchanged { "same" } else { "changed" },
                        item.action
                    )?;
                }
                Ok(())
            })();
            match result {
                Ok(()) => tested += 1,
                Err(error) => {
                    failures += 1;
                    writeln!(out, "FAIL {page} [{index}] {}: {error}", item.action)?;
                    drain();
                }
            }
        }
        writeln!(out, "page={page} items={} tested={tested}", ui.items.len())?;
        out.flush()?;
    }
    writeln!(
        out,
        "Win32 screens={} attempted={attempted} failures={failures} no_visible_change={no_change} elapsed_ms={:.0}",
        actions.len(),
        start.elapsed().as_secs_f64() * 1000.,
    )?;
    Ok(failures == 0 && !actions.is_empty())
}

#[cfg(all(test, feature = "svg"))]
#[test]
fn verifies_resolved_images_marquees_and_scroll_feedback() {
    use onbit_core::media::{Image, ImageFit};

    #[derive(Clone)]
    struct Model {
        page: String,
        art: Image,
        request: Option<ScrollRequest>,
        top: i32,
    }
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn title(&self) -> &str {
            "Verification"
        }
        fn size(&self) -> (i32, i32) {
            (320, 240)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn scenario(&mut self, page: &str) {
            self.page = page.into();
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            match self.page.as_str() {
                "picture" => ui.image([0, 0, 80, 80], &self.art, ImageFit::Contain, "Art"),
                "busy" => ui.indeterminate_progress([0, 0, 150, 20]),
                "scroll" => {
                    ui.text([0, 0, 80, 24], self.top.to_string(), Style::Body);
                    ui.button(
                        [90, 0, 80, 24],
                        "Down",
                        Action::none().id("down"),
                        Button::Normal,
                    );
                    ui.scroll_area(
                        [0, 40, 200, 80],
                        "list",
                        ScrollAxes::Vertical,
                        [0, 300],
                        |_, _| {},
                    );
                }
                _ => {}
            }
            ui
        }
        fn dispatch(&mut self, _: &Action) {
            self.request = Some(ScrollRequest::to("list", 0., 120.));
        }
        fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
            self.request.take()
        }
        fn scrolled(&mut self, _: &str, position: ScrollPosition) -> bool {
            let next = position.visible()[1];
            std::mem::replace(&mut self.top, next) != next
        }
    }
    let model = Model {
        page: String::new(),
        art: Image::from_svg(r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><circle cx="4" cy="4" r="4"/></svg>"#).unwrap(),
        request: None,
        top: 0,
    };
    let pages = ["picture", "picture", "busy", "scroll"].map(String::from);
    let mut report = Vec::new();
    with_window(model.clone(), false, |hwnd| unsafe {
        let ok = verify_window(hwnd, model, &pages, &mut report).unwrap();
        assert_eq!(read_host(|h| h.ui.scrolls[0].position().visible()[1]), 120);
        assert!(ok, "{}", String::from_utf8_lossy(&report));
    });
}

// Capture only this gallery's client area, including native HWND children.
unsafe fn snapshot(hwnd: HWND, path: &std::path::Path) -> io::Result<()> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> BOOL;
    }
    let mut r = RECT::default();
    if GetClientRect(hwnd, &mut r) == 0 {
        return Err(io::Error::last_os_error());
    }
    let (w, h) = (r.right, r.bottom);
    let size = (w * h * 4) as u32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: 40,
            biWidth: w,
            biHeight: h,
            biPlanes: 1,
            biBitCount: 32,
            biSizeImage: size,
            ..Default::default()
        },
        ..Default::default()
    };
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        return Err(io::Error::last_os_error());
    }
    let old = SelectObject(dc, bitmap);
    let result = (|| {
        // PW_CLIENTONLY | PW_RENDERFULLCONTENT
        if PrintWindow(hwnd, dc, 3) == 0 {
            return Err(io::Error::last_os_error());
        }
        GdiFlush();
        let mut file = std::fs::File::create_new(path)?;
        file.write_all(b"BM")?;
        for n in [
            54 + size,
            0,
            54,
            40,
            w as u32,
            h as u32,
            0x00200001,
            0,
            size,
            0,
            0,
            0,
            0,
        ] {
            file.write_all(&n.to_le_bytes())?;
        }
        file.write_all(std::slice::from_raw_parts(bits.cast::<u8>(), size as usize))
    })();
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteDC(dc);
    result
}
