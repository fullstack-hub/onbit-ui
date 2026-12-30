use cpui::{App, IconName, Options, Style, Ui};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const TITLE: &str = "Onbit List Comparison";

struct Comparison {
    rows: usize,
    selected: usize,
    probe: Box<dyn onbit_ui::ListProbe>,
    ready: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    started: bool,
    interval: Duration,
}

impl App for Comparison {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // CPUI can update more than once while laying out a single frame.
        // Never inject two events during one refresh interval.
        if !self.started {
            #[cfg(target_os = "macos")]
            if ui.window_size() != (800., 600.) {
                eprintln!("unexpected CPUI measurement size: {:?}", ui.window_size());
                ui.quit();
                return;
            }
            #[cfg(target_os = "macos")]
            if !onbit_ui::prepare_comparison_window(TITLE, (800, 600)) {
                ui.quit();
                return;
            }
            self.started = true;
            let (ready, running) = (self.ready.clone(), self.running.clone());
            let interval = self.interval;
            let waker = ui.waker();
            #[cfg(windows)]
            let mut clock = self.probe.take_input_clock();
            #[cfg(not(windows))]
            let mut clock: Option<Box<dyn FnMut() + Send>> = None;
            std::thread::spawn(move || {
                let mut next = Instant::now();
                while running.load(Ordering::Relaxed) {
                    if let Some(wait) = &mut clock {
                        wait();
                    } else {
                        next += interval;
                        std::thread::sleep(next.saturating_duration_since(Instant::now()));
                    }
                    if !ready.swap(true, Ordering::AcqRel) {
                        waker.wake();
                    }
                    #[cfg(windows)]
                    if clock.is_none() {
                        next = onbit_ui::list_deadline(next, Instant::now(), interval);
                    }
                    #[cfg(not(windows))]
                    if next + interval < Instant::now() {
                        next = Instant::now();
                    }
                }
            });
        }
        if self.ready.swap(false, Ordering::AcqRel) {
            match self.probe.tick() {
                None => {
                    // Complete any final X11 button pair after the trial is saved.
                    #[cfg(target_os = "linux")]
                    super::cpui_wheel(0, self.rows);
                    self.running.store(false, Ordering::Release);
                    ui.quit();
                    return;
                }
                Some(0) => {}
                #[cfg(target_os = "linux")]
                Some(rows) => super::cpui_wheel(rows, self.rows),
                #[cfg(not(target_os = "linux"))]
                Some(rows) => super::cpui_wheel(if rows == i32::MAX {
                    self.rows as i32
                } else {
                    rows
                }),
            }
        }

        if ui.key_pressed(cpui::Key::Down) {
            self.selected = (self.selected + 1).min(self.rows - 1);
        }
        if ui.key_pressed(cpui::Key::Up) {
            self.selected = self.selected.saturating_sub(1);
        }
        let selected = &mut self.selected;
        ui.column()
            .style(Style::column().fill().py(12))
            .children(|ui| {
                // CPUI 0.1.2 starts at floor(offset / height) and overscans only below.
                let mut first = true;
                ui.list(self.rows).row_height(48).fill().show(|ui, index| {
                    if first {
                        onbit_ui::list_position(index);
                        first = false;
                    }
                    let number = index + 1;
                    ui.row()
                        .style(Style::row().w_fill().h(48).px(12).gap(12).items_center())
                        .when(*selected == index, |row| row.bg_muted())
                        .children(|ui| {
                            #[cfg(windows)]
                            ui.canvas(12, 18).paint(|p| {
                                for (cell, color) in
                                    super::markers::colors(index).into_iter().enumerate()
                                {
                                    p.rounded(
                                        cpui::Rect::new(6. * cell as f32, 0., 6., 18.),
                                        0.,
                                        cpui::Color::hex(color),
                                    );
                                }
                            });
                            ui.icon(IconName::Folder);
                            ui.column().style(Style::column().w_fill()).children(|ui| {
                                if ui
                                    .button(format!("File {number}"))
                                    .ghost()
                                    .small()
                                    .clicked()
                                {
                                    *selected = index;
                                }
                                ui.text(format!("Document {number}")).text_size(12);
                            });
                            ui.text(format!("{number} KB")).text_size(14);
                        });
                });
            });
    }
}

pub(super) fn run(rows: usize, probe: Box<dyn onbit_ui::ListProbe>) {
    let hz = std::env::var("ONBIT_LIST_HZ")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|hz| (1.0..=1000.).contains(hz))
        .expect("set ONBIT_LIST_HZ to the display refresh rate");
    let running = Arc::new(AtomicBool::new(true));
    let app = Comparison {
        rows,
        selected: 1,
        probe,
        ready: Arc::new(AtomicBool::new(false)),
        running: running.clone(),
        started: false,
        interval: Duration::from_secs_f64(1. / hz),
    };
    let options = Options::new(TITLE).size(800, 600);
    if let Err(error) = cpui::run(options, app) {
        eprintln!("CPUI: {error}");
    }
    running.store(false, Ordering::Release);
}
