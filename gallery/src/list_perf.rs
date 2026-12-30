//! One isolated invocation of the installed Gallery per workload and repetition.
use crate::counter::cpu_time;
use onbit_ui::*;
use std::io::Write;
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

#[cfg(windows)]
mod capture;
#[cfg(feature = "list-cpui")]
mod cpui;
#[cfg(any(windows, target_os = "linux", test))]
mod markers;
mod stats;
use stats::*;

struct Files(collections::RowList, Option<RedrawHandle>);

impl Files {
    fn new(rows: usize) -> Self {
        let mut list = collections::RowList::new("files")
            .label("Files")
            .multiple(false);
        list.set_uniform_rows(rows, 48);
        list.select(["1"]);
        list_position(0);
        Self(list, None)
    }
}
impl Application for Files {
    fn title(&self) -> &str {
        "Onbit List Comparison"
    }
    fn size(&self) -> (i32, i32) {
        (800, 600)
    }
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        self.0
            .show(&mut ui, [0, 12, 800, 576], |ui, [x, y, w, _], row| {
                let n = row.index + 1;
                #[cfg(windows)]
                for (i, color) in markers::colors(row.index).into_iter().enumerate() {
                    ui.panel([x + i as i32 * 5, y + 15, 5, 14], Fill::Rgb(color), 0);
                }
                ui.icon([x + 12, y + 13, 20, 20], Icon::Folder, Style::Accent);
                ui.text(
                    [x + 44, y + 2, w - 180, 22],
                    format!("File {n}"),
                    Style::Body,
                );
                ui.text(
                    [x + 44, y + 24, w - 180, 18],
                    format!("Document {n}"),
                    Style::Muted,
                );
                ui.text(
                    [x + w - 122, y + 12, 110, 22],
                    format!("{n} KB"),
                    Style::Body,
                );
                format!("File {n}, Document {n}, {n} KB")
            });
        ui
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn observes_window_events(&self) -> bool {
        true
    }
    fn window_ready(&mut self, handle: RedrawHandle) {
        self.1 = Some(handle);
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        let handled = self.0.window_event(&event).handled;
        if handled && let Some(handle) = &self.1 {
            handle.request();
        }
        handled
    }
    fn key_value(&mut self, value: Option<&str>) {
        self.0.key_value(value)
    }
    fn scrolled(&mut self, key: &str, p: ScrollPosition) -> bool {
        let changed = self.0.scrolled(key, p);
        list_position((self.0.offset() / 48.) as usize);
        changed
    }
    fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
        self.0.take_scroll_request()
    }
    fn dispatch(&mut self, a: &Action) {
        self.0.dispatch(a);
    }
}

/// Same window and marker position, no list, scroll controls or data model.
#[cfg(any(windows, target_os = "linux", test))]
struct Blank;
#[cfg(any(windows, target_os = "linux", test))]
impl Application for Blank {
    fn title(&self) -> &str {
        "Onbit List Comparison"
    }
    fn size(&self) -> (i32, i32) {
        (800, 600)
    }
    fn observes_window_events(&self) -> bool {
        true
    }
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        let tag = measured_list_position().unwrap_or(0);
        for (i, color) in markers::colors(tag).into_iter().enumerate() {
            ui.panel([i as i32 * 5, 29, 5, 14], Fill::Rgb(color), 0);
        }
        ui
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
}

const COUNTS: [usize; 3] = [1000, 10000, 100000];
const MODES: [&str; 3] = ["slow", "fast", "end"];

pub(super) fn start() {
    if let Err(e) = execute() {
        eprintln!("list-perf: {e}");
        std::process::exit(1);
    }
}
fn execute() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    if args.is_empty() || args.len() > 5 {
        return Err(
            "--list-perf DIR [onbit|cpui|blank [1000|10000|100000 [slow|fast|end [1|2|3]]]]".into(),
        );
    }
    let dir = PathBuf::from(&args[0]);
    std::fs::create_dir_all(&dir)?;
    let engine = args.get(1).map(String::as_str).unwrap_or("onbit");
    if !(engine == "onbit"
        || (engine == "blank" && cfg!(any(windows, target_os = "linux")))
        || (engine == "cpui" && cfg!(feature = "list-cpui")))
    {
        return Err("expected onbit, blank (Windows or Linux), or cpui (list-cpui feature)".into());
    }
    #[cfg(target_os = "linux")]
    if engine == "cpui"
        && (std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var_os("ONBIT_LIST_X11").as_deref() != Some(std::ffi::OsStr::new("1")))
    {
        return Err(
            "CPUI requires an isolated X11 session and ONBIT_LIST_X11=1 for native wheel input"
                .into(),
        );
    }
    if !std::env::var("ONBIT_LIST_HZ")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .is_some_and(|hz| (1.0..=1000.).contains(&hz))
    {
        return Err("set ONBIT_LIST_HZ to the display refresh rate".into());
    }
    #[cfg(windows)]
    if let Ok(value) = std::env::var("ONBIT_LIST_VBLANK_US") {
        let hz = std::env::var("ONBIT_LIST_HZ")?.parse::<f64>()?;
        if f64::from(value.parse::<u32>()?) >= 1_000_000. / hz {
            return Err("ONBIT_LIST_VBLANK_US must be shorter than one refresh".into());
        }
    }
    #[cfg(windows)]
    if std::env::var_os("ONBIT_LIST_PIPELINED").is_some()
        && std::env::var_os("ONBIT_LIST_EARLY_RELEASE").is_some()
    {
        return Err("select only one DXGI readback mode".into());
    }
    for key in ["ONBIT_LIST_MACHINE", "ONBIT_LIST_REV", "ONBIT_LIST_HZ"] {
        if let Ok(value) = std::env::var(key)
            && value.contains([',', '\n', '\r', '"'])
        {
            return Err(format!("invalid CSV metadata: {key}").into());
        }
    }
    let mut matched = false;
    for count in COUNTS {
        for mode in MODES {
            for run in 1..=3 {
                let params = [count.to_string(), mode.to_owned(), run.to_string()];
                if !params.starts_with(args.get(2..).unwrap_or_default()) {
                    continue;
                }
                matched = true;
                let path = dir.join(format!("{engine}-{count}-{mode}-{run}.csv"));
                if path.exists() {
                    return Err(format!("output already exists: {}", path.display()).into());
                }
                if args.len() == 5 {
                    trial(&path, engine, count, mode, run)?;
                } else {
                    let result = Command::new(std::env::current_exe()?)
                        .arg("--list-perf")
                        .arg(&dir)
                        .arg(engine)
                        .args(&params)
                        .status()?;
                    if !result.success() || !path.is_file() {
                        return Err(format!("incomplete trial: {}", path.display()).into());
                    }
                }
            }
        }
    }
    if !matched {
        return Err("unsupported count, mode or repetition".into());
    }
    Ok(())
}

fn trial(
    path: &Path,
    engine: &str,
    rows: usize,
    mode: &'static str,
    run: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let probe = Box::new(Recorder::new(path, engine, rows, mode, run));
    if engine == "onbit" {
        measure_list(Files::new(rows), probe);
    } else if engine == "blank" {
        #[cfg(any(windows, target_os = "linux"))]
        {
            list_position(0);
            measure_list(Blank, probe);
        }
    } else {
        #[cfg(feature = "list-cpui")]
        cpui::run(rows, probe);
    }
    if !path.is_file() {
        return Err("window closed or frame clock stalled".into());
    }
    Ok(())
}

#[cfg(all(feature = "list-cpui", windows))]
fn cpui_wheel(rows: i32) {
    use windows_sys::Win32::{
        Foundation::*, Graphics::Gdi::ClientToScreen, UI::WindowsAndMessaging::*,
    };
    // Keep the trial pointer inside this one comparison window. When
    // the physical mouse is elsewhere, tracking otherwise posts a leave
    // between the injected wheel and CPUI's next layout pass. Never move
    // the system cursor or capture input from another window.
    unsafe extern "system" fn trial_pointer(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
        id: usize,
        _: usize,
    ) -> LRESULT {
        use windows_sys::Win32::UI::{Controls::WM_MOUSELEAVE, Shell::*};
        if msg == WM_MOUSELEAVE {
            return 0;
        }
        unsafe {
            if msg == WM_NCDESTROY {
                RemoveWindowSubclass(hwnd, Some(trial_pointer), id);
            }
            DefSubclassProc(hwnd, msg, wp, lp)
        }
    }
    // Foreground activation can be denied when launched from a shell.
    // Address only the comparison window on this UI thread.
    unsafe extern "system" fn find(hwnd: HWND, out: LPARAM) -> i32 {
        let mut title = [0u16; 64];
        unsafe {
            let n = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
            if IsWindowVisible(hwnd) != 0
                && title[..n as usize]
                    .iter()
                    .copied()
                    .eq("Onbit List Comparison".encode_utf16())
            {
                *(out as *mut HWND) = hwnd;
                return 0;
            }
        }
        1
    }
    unsafe {
        thread_local! { static TARGET: std::cell::Cell<HWND> = const { std::cell::Cell::new(std::ptr::null_mut()) }; }
        let mut window = TARGET.get();
        if window.is_null() {
            EnumThreadWindows(
                windows_sys::Win32::System::Threading::GetCurrentThreadId(),
                Some(find),
                (&raw mut window) as LPARAM,
            );
            if window.is_null()
                || windows_sys::Win32::UI::Shell::SetWindowSubclass(
                    window,
                    Some(trial_pointer),
                    1,
                    0,
                ) == 0
            {
                return;
            }
            TARGET.set(window);
        }
        let mut client = RECT::default();
        GetClientRect(window, &mut client);
        let mut pt = POINT {
            x: client.right / 2,
            y: client.bottom / 2,
        };
        ClientToScreen(window, &mut pt);
        // CPUI 0.1.2 consumes 40 logical px per wheel detent. Include a
        // pointer move so winit routes the wheel to the list even at startup.
        // winit deduplicates equal moves even after WM_MOUSELEAVE.
        thread_local! { static SIDE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }; }
        let x = client.right / 2 + SIDE.replace(1 - SIDE.get());
        let center = (x as u16 as usize) | (((client.bottom / 2) as u16 as usize) << 16);
        PostMessageW(window, WM_MOUSEMOVE, 0, center as isize);
        let mut units = rows.saturating_mul(-144);
        let lp = (pt.x as u16 as usize) | ((pt.y as u16 as usize) << 16);
        while units != 0 {
            let delta = units.clamp(-32760, 32760);
            if PostMessageW(
                window,
                WM_MOUSEWHEEL,
                (delta as u16 as usize) << 16,
                lp as isize,
            ) == 0
            {
                break;
            }
            units -= delta;
        }
    }
}
#[cfg(all(feature = "list-cpui", target_os = "macos"))]
use onbit_ui::comparison_wheel as cpui_wheel;
#[cfg(all(feature = "list-cpui", target_os = "linux"))]
mod x11;
#[cfg(all(feature = "list-cpui", target_os = "linux"))]
use x11::wheel as cpui_wheel;

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires GTK display"]
fn native_wheel_moves_the_list() {
    struct Steps(u32);
    impl ListProbe for Steps {
        fn tick(&mut self) -> Option<i32> {
            self.0 += 1;
            match self.0 {
                1..=4 => Some(0),
                5..=12 => Some(1),
                13..=24 => Some(6),
                25..=52 => Some(0),
                _ => None,
            }
        }
        fn presented(&mut self, _: i64, _: i64, _: i64) {}
    }
    measure_list(Files::new(10000), Box::new(Steps(0)));
    assert!((79..=80).contains(&measured_list_position().unwrap()));
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires GTK display"]
fn native_wheel_stays_at_end() {
    struct Jump(u32);
    impl ListProbe for Jump {
        fn tick(&mut self) -> Option<i32> {
            self.0 += 1;
            match self.0 {
                1..=4 => Some(0),
                5 => Some(i32::MAX),
                6..=46 => Some(0),
                _ => None,
            }
        }
        fn presented(&mut self, _: i64, _: i64, _: i64) {}
    }
    measure_list(Files::new(10_000), Box::new(Jump(0)));
    assert_eq!(measured_list_position(), Some(9_988));
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires GTK display"]
fn native_blank_advances_only_the_marker() {
    struct Markers(usize);
    impl ListProbe for Markers {
        fn tick(&mut self) -> Option<i32> {
            self.0 += 1;
            (self.0 <= 7).then_some(6)
        }
        fn marker_target(&self) -> Option<usize> {
            Some(self.0 * 6)
        }
        fn presented(&mut self, _: i64, _: i64, _: i64) {}
    }
    list_position(0);
    measure_list(Blank, Box::new(Markers(0)));
    assert_eq!(measured_list_position(), Some(42));
}
