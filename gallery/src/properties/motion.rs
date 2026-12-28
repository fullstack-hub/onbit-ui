fn animation(ui: &mut Ui, s: &State) {
    let milliseconds = if s.on("setting.0") { 1600 } else { 400 };
    let progress: i32 = s.get("motion.progress").parse().unwrap_or(0);
    let bar = if s.on("setting.1") { 4 } else { 12 };
    ui.panel([0, 0, 440, bar], Fill::Secondary, bar / 2);
    let filled = (440 * progress / 1000).max(bar);
    ui.panel([0, 0, filled, bar], Fill::Blue, bar / 2);
    let text = format!("{}% of {milliseconds} ms", progress / 10);
    ui.text([0, 24, 440, 24], text, Style::Muted);
    // Application::dispatch starts the animation, Application::animation_frame
    // moves it and renders, and RedrawHandle::wake reaches Application::woken.
    let play = Action::message(Request::Play { milliseconds }).id("play-animation");
    ui.button([0, 60, 100, 40], "Play", play, Button::Primary);
    let work = Action::message(Request::Work).id("start-work");
    ui.button([112, 60, 140, 40], "Run a thread", work, Button::Normal);
}
