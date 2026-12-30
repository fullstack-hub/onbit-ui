//! One process CPU sample per run, divided by completed counter updates.
use onbit_ui::*;
use std::time::{Duration, Instant};

const GREETING: &str = "안녕하세요, 온빛입니다.";
const PLACEHOLDER: &str = "여기에 입력하세요";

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
        ui.text([28, 28, 320, 28], GREETING, Style::Body);
        ui.button(
            [28, 68, 180, 36],
            format!("횟수 {}", self.count),
            Action::message(()),
            Button::Normal,
        );
        ui.field([28, 120, 320, 36], PLACEHOLDER, "input", false);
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
        self.advance();
        true
    }
}

impl Counter {
    fn advance(&mut self) {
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
    }
}

#[cfg(feature = "list-cpui")]
struct Comparison {
    counter: Counter,
    last_frame: Option<Duration>,
}

#[cfg(feature = "list-cpui")]
impl Comparison {
    // CPUI may run multiple layout passes within a single frame.
    fn tick(&mut self, frame: Duration) {
        if self.last_frame.replace(frame) != Some(frame) {
            self.counter.advance();
        }
    }
}

#[cfg(feature = "list-cpui")]
impl cpui::App for Comparison {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        if self.counter.animate {
            self.tick(ui.elapsed());
            ui.request_repaint();
        }
        ui.column()
            .style(cpui::Style::column().fill().p(28).gap(12))
            .children(|ui| {
                ui.text(GREETING).w(320);
                if ui
                    .button(format!("횟수 {}", self.counter.count))
                    .w(180)
                    .clicked()
                    && !self.counter.animate
                {
                    self.counter.count += 1;
                }
                ui.text_input(&mut self.counter.text)
                    .w(320)
                    .placeholder(PLACEHOLDER);
            });
    }
}

#[cfg(feature = "list-cpui")]
pub fn comparison(animate: bool) {
    let counter = Counter {
        animate,
        ..Default::default()
    };
    let (width, height) = counter.size();
    let options = cpui::Options::new(counter.title()).size(width, height);
    cpui::run(
        options,
        Comparison {
            counter,
            last_frame: None,
        },
    )
    .expect("CPUI counter");
}

#[test]
#[cfg(feature = "list-cpui")]
fn comparison_counts_one_update_per_frame() {
    let mut app = Comparison {
        counter: Counter {
            animate: true,
            ..Default::default()
        },
        last_frame: None,
    };
    for ms in [0, 0, 4, 4, 8] {
        app.tick(Duration::from_millis(ms));
    }
    assert_eq!(app.counter.count, 3);
}

#[test]
fn counter_has_three_controls_and_starts_idle() {
    let counter = Counter::default();
    assert_eq!(counter.size(), (800, 600));
    assert!(!counter.wants_animation_frames());
    assert_eq!(counter.render().items.len(), 3);
}
