use super::*;
use std::collections::BTreeMap;
const WARMUP: Duration = Duration::from_secs(1);
const WINDOW: Duration = Duration::from_secs(10);
const DRAIN: Duration = Duration::from_millis(250);
const NA: &str = "N/A";

#[derive(Clone, Copy)]
struct Frame {
    timestamp: i64,
    refresh: i64,
    elapsed: i64,
}
struct Run {
    start: Duration,
    cpu: Duration,
    end: Option<(Duration, Duration)>,
    position: usize,
    changed: usize,
    max_row: usize,
    inputs: usize,
    slot: usize,
    target: i32,
    distance: u64,
}

pub(super) struct Recorder {
    path: PathBuf,
    engine: String,
    rows: usize,
    mode: &'static str,
    run: usize,
    hz: f64,
    #[cfg(windows)]
    clock: Option<Box<dyn FnMut() + Send>>,
    #[cfg(windows)]
    screen: Option<capture::Capture>,
    #[cfg(windows)]
    tags: Vec<capture::Sample>,
    #[cfg(windows)]
    origin: i64,
    #[cfg(windows)]
    milestones: Vec<(&'static str, i64, usize)>,
    launch: Instant,
    active: Option<Run>,
    saved: bool,
    frames: Vec<Frame>,
    compositor: Vec<(i64, i64)>,
    updates: Vec<(i64, usize)>,
    spans: BTreeMap<&'static str, (u64, Duration)>,
    memory: Option<u64>,
}

// Coalesce input only up to the next turn. Jumping over an endpoint
// would silently shorten the trial. Catch up on the following tick.
pub(super) fn route(previous: u64, requested: u64, rows: usize) -> (u64, i32) {
    let last = (rows - 12) as u64;
    let distance = requested.min((previous / last + 1) * last);
    let phase = distance % (2 * last);
    (distance, (last - phase.abs_diff(last)) as i32)
}
fn reached_end(rows: usize, furthest: usize, last: usize) -> bool {
    furthest == rows - 12 && last == rows - 12
}

fn stride(mode: &str) -> u64 {
    if mode == "slow" { 1 } else { 6 }
}

fn ms(t: Duration) -> f64 {
    t.as_secs_f64() * 1000.
}
fn number(n: Option<f64>) -> String {
    n.filter(|x| x.is_finite())
        .map_or_else(|| NA.into(), |x| format!("{x:.6}"))
}
fn summary(frames: &[Frame]) -> [Option<f64>; 5] {
    let mut intervals: Vec<_> = frames
        .windows(2)
        .map(|w| w[1].timestamp - w[0].timestamp)
        .collect();
    if intervals.is_empty() {
        return [None; 5];
    }
    let mut missed = 0i64;
    let mut known = true;
    for (&dt, frame) in intervals.iter().zip(frames) {
        if frame.refresh <= 0 {
            known = false;
        } else {
            missed += ((dt + frame.refresh / 2) / frame.refresh - 1).max(0);
        }
    }
    intervals.sort_unstable();
    let q = |p: usize| Some(intervals[(p * intervals.len()).div_ceil(100) - 1] as f64 / 1000.);
    [
        q(50),
        q(95),
        q(99),
        q(100),
        known.then(|| 100. * missed as f64 / (intervals.len() as f64 + missed as f64)),
    ]
}

impl Recorder {
    pub(super) fn new(
        path: &Path,
        engine: &str,
        rows: usize,
        mode: &'static str,
        run: usize,
    ) -> Self {
        #[cfg(windows)]
        let clock = capture::input_clock();
        #[cfg(windows)]
        let screen = capture::Capture::start();
        Self {
            path: path.into(),
            engine: engine.into(),
            rows,
            mode,
            run,
            hz: std::env::var("ONBIT_LIST_HZ")
                .ok()
                .and_then(|s| s.parse().ok())
                .filter(|hz| (1.0..=1000.).contains(hz))
                .unwrap_or(60.),
            #[cfg(windows)]
            tags: Vec::with_capacity(3200),
            #[cfg(windows)]
            origin: screen.as_ref().map_or_else(capture::now, |c| c.origin),
            #[cfg(windows)]
            screen,
            #[cfg(windows)]
            clock,
            #[cfg(windows)]
            milestones: Vec::new(),
            launch: Instant::now(),
            active: None,
            saved: false,
            frames: Vec::with_capacity(3200),
            compositor: Vec::with_capacity(3200),
            updates: Vec::with_capacity(3200),
            spans: BTreeMap::new(),
            memory: None,
        }
    }
    fn save(&self) -> std::io::Result<()> {
        let a = self.active.as_ref().unwrap();
        let (elapsed, cpu) = a.end.unwrap();
        let start = a.start.as_micros() as i64;
        let end = start + WINDOW.as_micros() as i64;
        let valid = if self.mode == "end" {
            reached_end(self.rows, a.max_row, a.position)
        } else {
            a.changed >= 2
                && a.changed * 2 >= a.inputs
                && a.distance == (WINDOW.as_secs_f64() * self.hz).round() as u64 * stride(self.mode)
                && a.position == a.target as usize
        };
        let frames: Vec<_> = self
            .frames
            .iter()
            .copied()
            .filter(|f| f.elapsed >= start && f.elapsed < end)
            .collect();
        let [p50, p95, p99, max, miss] = if valid && self.mode != "end" {
            summary(&frames)
        } else {
            [None; 5]
        };
        let first = self
            .frames
            .first()
            .filter(|f| f.elapsed >= 0 && f.elapsed < start)
            .map(|f| f.elapsed as f64 / 1000.);
        let cpu_frame = (valid && !frames.is_empty() && self.mode != "end")
            .then(|| ms(cpu) / frames.len() as f64);
        let cpu_update = (valid && a.changed > 0).then(|| ms(cpu) / a.changed as f64);
        let raw = self.path.with_extension("samples.csv");
        let mut data = std::io::BufWriter::new(std::fs::File::create_new(raw)?);
        writeln!(data, "source,timestamp_us,refresh_us,elapsed_us,first_row")?;
        for f in &self.frames {
            writeln!(data, "window,{},{},{},", f.timestamp, f.refresh, f.elapsed)?;
        }
        #[cfg(windows)]
        if let Some(capture) = &self.screen {
            let mut reads = capture.reads.try_iter().peekable();
            if reads.peek().is_some() {
                let mut out = std::io::BufWriter::new(std::fs::File::create_new(
                    self.path.with_extension("reads.csv"),
                )?);
                writeln!(
                    out,
                    "desktop_us,acquired_us,read_done_us,first_row,accumulated,released_us"
                )?;
                for read in reads {
                    let row = read.row.map(|r| r.to_string()).unwrap_or_default();
                    writeln!(
                        out,
                        "{},{},{},{row},{},{}",
                        read.desktop, read.acquired, read.finished, read.combined, read.released
                    )?;
                }
                out.flush()?;
            }
            for tag in &self.tags {
                writeln!(
                    data,
                    "scanline,{},,{},{}",
                    tag.time,
                    tag.time - capture.origin,
                    tag.row
                )?;
                if tag.combined > 1 {
                    writeln!(
                        data,
                        "accumulated_{},{},,{},",
                        tag.combined,
                        tag.time,
                        tag.time - capture.origin
                    )?;
                }
            }
        }
        #[cfg(windows)]
        for (name, time, row) in &self.milestones {
            writeln!(data, "{name},{time},,{},{}", time - self.origin, row)?;
        }
        for (t, refresh) in &self.compositor {
            writeln!(data, "desktop,{t},{refresh},,")?;
        }
        for (t, row) in &self.updates {
            writeln!(data, "position,,,{t},{row}")?;
        }
        data.flush()?;
        if !self.spans.is_empty() {
            let mut out = std::fs::File::create_new(self.path.with_extension("trace.csv"))?;
            writeln!(
                out,
                "stage,calls,total_ms,ms_per_call,ms_per_changed_position"
            )?;
            for (stage, (calls, wall)) in &self.spans {
                writeln!(
                    out,
                    "{stage},{calls},{:.6},{:.6},{}",
                    ms(*wall),
                    ms(*wall) / *calls as f64,
                    number((a.changed != 0).then(|| ms(*wall) / a.changed as f64))
                )?;
            }
        }
        let mut file = std::fs::File::create_new(&self.path)?;
        writeln!(
            file,
            "os,arch,engine,rows,mode,run,status,elapsed_ms,wheel_or_jump_inputs,changed_positions,max_first_row,presentations,p50_ms,p95_ms,p99_ms,max_ms,missed_pct,first_visible_ms,cpu_ms_per_frame,cpu_ms_per_changed_position,cpu_ms,resident_bytes,refresh_us,profile,machine,declared_hz,commit,unix_s,requested_rows,final_target,final_row,vblank_phase_us,readback"
        )?;
        let status = if valid { "ok" } else { "input_not_verified" };
        let memory = self.memory.map_or_else(|| NA.to_owned(), |b| b.to_string());
        let refresh = frames
            .first()
            .filter(|f| f.refresh > 0)
            .map_or_else(|| NA.to_owned(), |f| f.refresh.to_string());
        let meta = |key| std::env::var(key).unwrap_or_else(|_| NA.to_owned());
        let machine = meta("ONBIT_LIST_MACHINE");
        let hz = meta("ONBIT_LIST_HZ");
        let rev = meta("ONBIT_LIST_REV");
        let phase = meta("ONBIT_LIST_VBLANK_US");
        let readback = if !cfg!(windows) || std::env::var_os("ONBIT_LIST_NO_CAPTURE").is_some() {
            NA
        } else if std::env::var_os("ONBIT_LIST_PIPELINED").is_some() {
            "pipelined"
        } else if std::env::var_os("ONBIT_LIST_EARLY_RELEASE").is_some()
            && std::env::var_os("ONBIT_LIST_TRACE").is_some()
        {
            "early"
        } else {
            "immediate"
        };
        let date = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let profile = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        writeln!(
            file,
            "{},{},{},{},{},{},{status},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{:.6},{memory},{refresh},{profile},{machine},{hz},{rev},{date},{},{},{},{phase},{readback}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            self.engine,
            self.rows,
            self.mode,
            self.run,
            ms(elapsed),
            a.inputs,
            a.changed,
            a.max_row,
            if frames.is_empty() {
                NA.to_owned()
            } else {
                frames.len().to_string()
            },
            number(p50),
            number(p95),
            number(p99),
            number(max),
            number(miss),
            number(first),
            number(cpu_frame),
            number(cpu_update),
            ms(cpu),
            a.distance,
            a.target,
            a.position
        )
    }
}
impl ListProbe for Recorder {
    fn tick(&mut self) -> Option<i32> {
        // Some backends can dispatch a redraw already queued before quit.
        // Never reopen a completed trial or overwrite another run's files.
        if self.saved {
            return None;
        }
        #[cfg(windows)]
        if let Some(capture) = &self.screen {
            for tag in capture.samples.try_iter() {
                let elapsed = tag.time - capture.origin;
                if elapsed >= 0
                    && tag.row < self.rows
                    && self.frames.last().is_none_or(|f| tag.time > f.timestamp)
                {
                    self.frames.push(Frame {
                        timestamp: tag.time,
                        refresh: (1_000_000. / self.hz).round() as i64,
                        elapsed,
                    });
                    self.tags.push(tag);
                }
            }
        }
        let now = self.launch.elapsed();
        if now < WARMUP {
            return Some(0);
        }
        let position = measured_list_position().unwrap_or(0);
        let a = self.active.get_or_insert_with(|| Run {
            start: now,
            cpu: cpu_time(),
            end: None,
            position,
            changed: 0,
            max_row: position,
            inputs: 0,
            slot: 0,
            target: 0,
            distance: 0,
        });
        let time = now - a.start;
        if a.end.is_none() && position != a.position {
            a.changed += 1;
            a.position = position;
            a.max_row = a.max_row.max(position);
            self.updates.push((now.as_micros() as i64, position));
        }
        if time >= WINDOW {
            if a.end.is_none() {
                a.end = Some((time, cpu_time() - a.cpu));
                self.memory = resident();
            }
            if time < WINDOW + DRAIN {
                return Some(0);
            }
            self.save().expect("save list trial");
            self.saved = true;
            return None;
        }
        if self.mode == "end" {
            if a.inputs > 0 {
                return Some(0);
            }
            a.inputs = 1;
            a.target = (self.rows - 12) as i32;
            a.distance = a.target as u64;
            return Some(i32::MAX);
        }
        // The route follows elapsed display slots, not the number of completed
        // updates. A delayed consumer gets one combined wheel event.
        let slot = (1 + (time.as_secs_f64() * self.hz).round() as usize)
            .min((WINDOW.as_secs_f64() * self.hz).round() as usize);
        if slot <= a.slot {
            return Some(0);
        }
        a.slot = slot;
        let (distance, next) = route(a.distance, slot as u64 * stride(self.mode), self.rows);
        let delta = next - a.target;
        a.target = next;
        debug_assert_eq!(distance - a.distance, u64::from(delta.unsigned_abs()));
        a.distance = distance;
        a.inputs += usize::from(delta != 0);
        Some(delta)
    }
    fn presented(&mut self, t: i64, refresh: i64, now: i64) {
        if t <= 0 || t > now || self.frames.last().is_some_and(|f| f.timestamp >= t) {
            return;
        }
        let elapsed = self.launch.elapsed().as_micros() as i64 - (now - t);
        if elapsed >= 0 {
            self.frames.push(Frame {
                timestamp: t,
                refresh,
                elapsed,
            });
        }
    }
    #[cfg(windows)]
    fn take_input_clock(&mut self) -> Option<Box<dyn FnMut() + Send>> {
        self.clock.take()
    }
    #[cfg(any(windows, target_os = "linux"))]
    fn marker_target(&self) -> Option<usize> {
        (self.engine == "blank").then(|| self.active.as_ref().map_or(0, |a| a.target as usize))
    }
    #[cfg(windows)]
    fn milestone(&mut self, name: &'static str, t: i64, row: usize) {
        self.milestones.push((name, t, row));
    }
    fn composition(&mut self, t: i64, refresh: i64) {
        self.compositor.push((t, refresh));
    }
    fn stage(&mut self, name: &'static str, calls: u64, time: Duration) {
        if self.active.as_ref().is_some_and(|a| a.end.is_none()) {
            let entry = self.spans.entry(name).or_default();
            entry.0 += calls;
            entry.1 += time;
        }
    }
}

#[cfg(target_os = "linux")]
fn resident() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}
#[cfg(target_os = "macos")]
fn resident() -> Option<u64> {
    unsafe {
        let mut info: libc::mach_task_basic_info = std::mem::zeroed();
        let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
        #[allow(deprecated)]
        let task = libc::mach_task_self();
        let result = libc::task_info(
            task,
            libc::MACH_TASK_BASIC_INFO,
            (&raw mut info).cast(),
            &mut count,
        );
        (result == 0).then_some(info.resident_size)
    }
}
#[cfg(windows)]
fn resident() -> Option<u64> {
    use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    unsafe {
        let mut counts = PROCESS_MEMORY_COUNTERS::default();
        let ok = GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counts,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        );
        (ok != 0).then_some(counts.WorkingSetSize as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skipped_ticks_follow_the_same_path_and_turn_at_the_last_page() {
        assert_eq!(route(9984, 9990, 10000), (9988, 9988));
        assert_eq!(route(9988, 9996, 10000), (9996, 9980));
        assert_eq!(route(980, 997, 1000), (988, 988));
        assert_eq!(route(1972, 1980, 1000), (1976, 0));
        for rows in COUNTS {
            for step in [1, 6] {
                for skip in [1, 2, 3, 4, 5, 8] {
                    let (mut distance, mut at, mut traveled) = (0, 0, 0);
                    for slot in (skip..=2400).step_by(skip as usize) {
                        let (d, target) = route(distance, slot * step, rows);
                        traveled += u64::from(target.abs_diff(at));
                        distance = d;
                        at = target;
                    }
                    assert_eq!(traveled, 2400 * step);
                    if rows == 10000 {
                        assert_eq!(at, if step == 6 { 5576 } else { 2400 });
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    #[test]
    fn a_queued_redraw_during_quit_cannot_save_twice() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!(
            "onbit-list-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("run.csv");
        let mut r = Recorder::new(&path, "cpui", 1000, "fast", 1);
        r.launch = Instant::now() - WARMUP;
        assert!(r.tick().is_some());
        r.launch -= WINDOW + DRAIN;
        assert_eq!(r.tick(), None);
        let first = fs::read(&path).unwrap();
        assert!(path.with_extension("samples.csv").exists());
        assert_eq!(r.tick(), None);
        assert_eq!(r.tick(), None);
        assert_eq!(fs::read(&path).unwrap(), first);
        assert_eq!(
            r.save().unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reaching_the_end_then_scrolling_back_is_not_a_completed_jump() {
        assert!(reached_end(10_000, 9988, 9988));
        assert!(!reached_end(10_000, 9988, 9984));
        assert!(!reached_end(10_000, 9987, 9987));
    }

    #[test]
    fn nearest_rank_and_missed_slots() {
        let data = [1, 11, 21, 51].map(|t| Frame {
            timestamp: t * 1000,
            elapsed: 0,
            refresh: 10000,
        });
        assert_eq!(
            summary(&data),
            [Some(10.), Some(30.), Some(30.), Some(30.), Some(40.)]
        );
        assert_eq!(summary(&data[..1]), [None; 5]);
        let unknown = data.map(|f| Frame { refresh: 0, ..f });
        assert_eq!(summary(&unknown)[4], None);
    }
    #[test]
    fn desktop_frames_and_duplicates_never_inflate_presentations() {
        let mut r = Recorder::new(Path::new("unused"), "onbit", 1000, "slow", 1);
        r.composition(8, 10);
        r.presented(0, 10, 0);
        r.presented(12, 10, 11);
        assert!(r.frames.is_empty());
        r.presented(11, 10, 11);
        r.presented(11, 10, 11);
        assert_eq!(r.frames.len(), 1);
    }
    #[test]
    fn baseline_has_only_the_two_row_markers() {
        for row in [0, 6, 9988, 5576, 99988] {
            list_position(row);
            let ui = Blank.render();
            assert!(ui.scrolls.is_empty());
            assert_eq!(ui.items.len(), 2);
            for (i, color) in markers::colors(row).into_iter().enumerate() {
                assert_eq!(ui.items[i].rect, [i as i32 * 5, 29, 5, 14]);
                assert!(matches!(ui.items[i].kind,Kind::Box(Fill::Rgb(c),0) if c==color));
            }
        }
        list_position(0);
    }

    #[test]
    fn list_keeps_native_selection_and_bounds_work() {
        for count in COUNTS {
            let files = Files::new(count);
            assert!(files.0.is_selected("1"));
            let ui = files.render();
            assert_eq!(ui.scrolls.len(), 1);
            assert!(ui.items.len() < 150);
        }
    }
}
