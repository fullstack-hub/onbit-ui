use onbit_core::{Application, Ui};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Clock(Vec<Instant>, pub crate::slide::Slides);
impl Clock {
    pub fn sync(&mut self, old: &Ui, next: &Ui) {
        let timers = &next.playback;
        if timers.is_empty() {
            self.0.clear();
            return;
        }
        let now = Instant::now();
        self.0.resize(timers.len(), now);
        for (i, t) in timers.iter().enumerate() {
            if !old.playback.get(i).is_some_and(|o| {
                o.next.key() == t.next.key() && o.slide == t.slide && o.interval_ms == t.interval_ms
            }) {
                self.0[i] = now;
            }
        }
    }
    pub fn active(&self) -> bool {
        !self.0.is_empty() || self.1.active()
    }
    pub fn advance(&mut self, ui: &Ui, model: &mut dyn Application) -> bool {
        self.advance_at(ui, model, Instant::now())
    }
    fn advance_at(&mut self, ui: &Ui, model: &mut dyn Application, now: Instant) -> bool {
        let mut changed = self.1.active();
        for (start, t) in self.0.iter_mut().zip(&ui.playback) {
            if now.duration_since(*start) >= Duration::from_millis(t.interval_ms.into()) {
                model.dispatch(&t.next);
                *start = now;
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, Playback};
    #[derive(Default)]
    struct Model(usize);
    impl Application for Model {
        fn title(&self) -> &str {
            "Example"
        }
        fn size(&self) -> (i32, i32) {
            (400, 240)
        }
        fn render(&self) -> Ui {
            Ui::default()
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {
            self.0 += 1;
        }
    }
    #[test]
    fn redraw_preserves_deadline_and_leaving_cancels_it() {
        let mut clock = Clock::default();
        let mut model = Model::default();
        let empty = Ui::default();
        let mut ui = Ui::default();
        ui.playback.push(Playback {
            interval_ms: 3000,
            slide: 0,
            next: Action::none().id("next"),
        });
        clock.sync(&empty, &ui);
        let start = clock.0[0];
        clock.sync(&ui, &ui);
        assert!(!clock.advance_at(&ui, &mut model, start + Duration::from_millis(2999)));
        assert!(clock.advance_at(&ui, &mut model, start + Duration::from_secs(3)));
        assert!(!clock.advance_at(&ui, &mut model, start + Duration::from_secs(3)));
        assert_eq!(model.0, 1);
        clock.sync(&ui, &empty);
        assert!(!clock.active());
    }
}
