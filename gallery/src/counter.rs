//! One process CPU sample per run, divided by completed counter updates.
use onbit_ui::*;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Counter {
    animate: bool,
    text: String,
    count: u64,
    start: Option<Instant>,
    sample: Option<(Duration, u64)>,
}

pub fn start(animate: bool) {
    run(Counter {
        animate,
        ..Default::default()
    })
}

#[cfg(windows)]
pub(crate) fn cpu_time() -> Duration {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentProcess, GetProcessTimes},
    };
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: the pseudo handle is valid and each output points to a distinct FILETIME.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    assert_ne!(ok, 0);
    let units =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    Duration::from_nanos((units(kernel) + units(user)) * 100)
}

#[cfg(unix)]
pub(crate) fn cpu_time() -> Duration {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: time is writable for the entire call.
    assert_eq!(
        unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut time) },
        0
    );
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

impl Application for Counter {
    fn title(&self) -> &str {
        "온빛 갤러리 | 카운터"
    }
    fn size(&self) -> (i32, i32) {
        (800, 600)
    }
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        ui.text([28, 28, 320, 28], "안녕하세요, 온빛입니다.", Style::Body);
        ui.button(
            [28, 68, 180, 36],
            format!("횟수 {}", self.count),
            Action::message(()),
            Button::Normal,
        );
        ui.field([28, 120, 320, 36], "여기에 입력하세요", "input", false);
        ui
    }
    fn value(&self, _: &str) -> &str {
        &self.text
    }
    fn edit(&mut self, _: &str, value: String) {
        self.text = value;
    }
    fn dispatch(&mut self, _: &Action) {
        if !self.animate {
            self.count += 1;
        }
    }
    fn wants_animation_frames(&self) -> bool {
        self.animate
    }
    fn animation_frame(&mut self, _: AnimationFrame) -> bool {
        let elapsed = self.start.get_or_insert_with(Instant::now).elapsed();
        if elapsed >= Duration::from_secs(2) {
            let &(cpu, first) = &*self.sample.get_or_insert_with(|| (cpu_time(), self.count));
            if elapsed >= Duration::from_secs(10) {
                let ms = (cpu_time() - cpu).as_secs_f64() * 1000.0;
                let frames = self.count - first;
                assert!(frames > 0);
                println!(
                    "frames={frames} cpu_ms={ms:.3} ms_per_frame={:.6}",
                    ms / frames as f64
                );
                std::process::exit(0);
            }
        }
        self.count += 1;
        true
    }
}

#[test]
fn counter_has_three_controls_and_starts_idle() {
    let counter = Counter::default();
    assert_eq!(counter.size(), (800, 600));
    assert!(!counter.wants_animation_frames());
    assert_eq!(counter.render().items.len(), 3);
}
