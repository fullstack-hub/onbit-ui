use crate::Demo;
use onbit_ui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
const SOURCE: &str = include_str!("motion.rs");
pub const DEMOS: &[Demo] = &[demo!(
    "ui.animation",
    "Animation",
    "Move at the display rate and wake the window from a thread.",
    animation
)];

/// The requests of the preview's buttons.
#[derive(Clone, Copy)]
pub(super) enum Request {
    Play { milliseconds: u64 },
    Work,
}

/// The state that the window keeps for this example.
#[derive(Clone, Default)]
pub(super) struct Player {
    pub playing: bool,
    pub time: Duration,
    pub length: Duration,
    /// Counted by background threads.
    pub finished: Arc<AtomicU32>,
}

fn animation(ui: &mut Ui, s: &State) {
    let milliseconds = if s.on("setting.0") { 1600 } else { 400 };
    let progress: i32 = s.get("motion.progress").parse().unwrap_or(0);
    let bar = if s.on("setting.1") { 4 } else { 12 };
    // Application::wants_animation_frames and Application::animation_frame
    // move the bar. RedrawHandle::wake reaches Application::woken.
    ui.flow().w(440).h(132).center().gap(12).children(|col| {
        col.slot(440, 12, |ui, [x, y, w, _]| {
            ui.panel([x, y, w, bar], Fill::Secondary, bar / 2);
            let filled = (w * progress / 1000).max(bar);
            ui.panel([x, y, filled, bar], Fill::Blue, bar / 2);
        });
        col.slot(440, 24, |ui, rect| {
            let text = format!("{}% of {milliseconds} ms", progress / 10);
            ui.text(rect, text, Style::Muted);
        });
        col.slot(440, 40, |ui, [x, y, _, h]| {
            let play = Action::message(Request::Play { milliseconds }).id("play-animation");
            ui.button([x, y, 100, h], "Play", play, Button::Primary);
            let work = Action::message(Request::Work).id("start-work");
            ui.button([x + 112, y, 140, h], "Run a thread", work, Button::Normal);
        });
        col.slot(440, 20, |ui, rect| {
            let done = s.get("motion.done");
            let done = if done.is_empty() { "0" } else { done };
            ui.text(rect, format!("Finished threads: {done}"), Style::Muted);
        });
    });
}

/// Start the animation. Return `playing` from
/// `Application::wants_animation_frames` and render after this call.
pub(super) fn play(player: &mut Player, state: &mut State, milliseconds: u64) {
    player.playing = true;
    player.time = Duration::ZERO;
    player.length = Duration::from_millis(milliseconds);
    state.set("motion.progress", "0");
}

/// Call this from `Application::animation_frame` and return the result.
pub(super) fn play_frame(player: &mut Player, state: &mut State, frame: AnimationFrame) -> bool {
    // Add the time that passed, so a dropped frame does not slow the motion.
    player.time += frame.delta;
    let done = frame.reduced_motion || player.time >= player.length;
    let progress = if done {
        1000
    } else {
        player.time.as_millis() * 1000 / player.length.as_millis()
    };
    player.playing = !done;
    state.set("motion.progress", progress.to_string());
    true
}

/// Work on another thread. Keep the handle from `Application::window_ready`.
pub(super) fn start_work(player: &Player, redraw: RedrawHandle) {
    let finished = player.finished.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        finished.fetch_add(1, Ordering::Release);
        // Runs `Application::woken` without rendering.
        redraw.wake();
    });
}

/// Call this from `Application::woken`. It renders only when the count changed.
pub(super) fn work_woken(player: &Player, state: &mut State) -> bool {
    let finished = player.finished.load(Ordering::Acquire).to_string();
    let changed = state.get("motion.done") != finished;
    if changed {
        state.set("motion.done", finished);
    }
    changed
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.animation" => &["Slow", "Thin bar"],
        _ => &[],
    }
}
