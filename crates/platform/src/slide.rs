use onbit_core::{Kind, Ui, media::Raster};
use std::time::{Duration, Instant};

struct Transition {
    slot: usize,
    from: Raster,
    start: Instant,
    back: bool,
}

#[derive(Default)]
pub(crate) struct Slides {
    moving: Vec<Transition>,
    previous: Option<String>,
}

impl Slides {
    pub fn active(&self) -> bool {
        !self.moving.is_empty()
    }

    pub fn input(&mut self, ui: &Ui, key: &str) {
        self.previous = ui
            .slides
            .iter()
            .find(|s| s.previous == key)
            .map(|s| s.previous.clone());
    }

    pub fn paint(&mut self, old: &Ui, next: &mut Ui, reduced: bool) {
        self.paint_at(old, next, reduced, Instant::now());
    }

    fn paint_at(&mut self, old: &Ui, next: &mut Ui, reduced: bool, now: Instant) {
        let previous = self.previous.take();
        self.moving.retain(|t| t.slot < next.slides.len());
        for (slot, s) in next.slides.iter().enumerate() {
            let pair = old
                .slides
                .get(slot)
                .filter(|o| o.previous == s.previous && o.count == s.count)
                .and_then(|o| Some((o, old.items.get(o.item)?, next.items.get_mut(s.item)?)));
            let Some((o, src, dst)) =
                pair.filter(|(_, a, b)| !reduced && s.ms > 0 && a.rect == b.rect)
            else {
                self.moving.retain(|t| t.slot != slot);
                continue;
            };
            let (Kind::Image(from), Kind::Image(to)) = (&src.kind, &mut dst.kind) else {
                continue;
            };
            if o.index != s.index {
                self.moving.retain(|t| t.slot != slot);
                let back = previous.as_ref() == Some(&s.previous)
                    || (s.count > 2 && (s.index + 1) % s.count == o.index);
                self.moving.push(Transition {
                    slot,
                    from: from.clone(),
                    start: now,
                    back,
                });
            }
            self.moving.retain(|t| {
                if t.slot != slot {
                    return true;
                }
                let duration = Duration::from_millis(s.ms.into());
                let elapsed = now.saturating_duration_since(t.start);
                if elapsed >= duration {
                    return false;
                }
                let progress = 1.0 - (1.0 - elapsed.as_secs_f64() / duration.as_secs_f64()).powi(3);
                *to = frame(&t.from, to, progress, t.back, dst.rect[2] as usize);
                true
            });
        }
    }
}

/// The verification runs compare the mounted screen with the model's. A running
/// transition shows an in-between image, so they first pump the host's event
/// loop until it has drawn the last frame. `pump` must not hold the host.
#[cfg(any(feature = "diagnostics", test))]
pub(crate) fn settle(mut moving: impl FnMut() -> bool, mut pump: impl FnMut()) {
    let start = Instant::now();
    while moving() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "slide transition did not finish"
        );
        pump();
    }
}

// A single clipped strip keeps the same native hit targets throughout the transition.
fn frame(from: &Raster, to: &Raster, progress: f64, back: bool, viewport: usize) -> Raster {
    let (width, height) = to.dimensions();
    let w = width.min(viewport * 2).max(1);
    let h = (height * w / width).max(1);
    let shift = (progress * w as f64).round() as usize;
    let (left, right, cut) = if back {
        (to, from, shift)
    } else {
        (from, to, w - shift)
    };
    let mut buf = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for (image, start, end) in [(left, w - cut, w), (right, 0, w - cut)] {
            let (iw, ih) = image.dimensions();
            let row = &image.rgba()[y * ih / h * iw * 4..];
            if iw == w {
                buf.extend_from_slice(&row[start * 4..end * 4]);
            } else {
                for x in start..end {
                    let i = x * iw / w * 4;
                    buf.extend_from_slice(&row[i..i + 4]);
                }
            }
        }
    }
    Raster::from_rgba(w, h, buf).expect("bounded by destination image")
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, Carousel, widgets::CarouselSlide};
    fn scene(i: usize, ms: u32) -> Ui {
        let mut ui = Ui::default();
        let a = Raster::from_rgb(4, 1, vec![1, 2, 3, 4]).unwrap();
        let b = Raster::from_rgb(4, 1, vec![5, 6, 7, 8]).unwrap();
        let slides = [
            CarouselSlide {
                title: "A",
                image: &a,
            },
            CarouselSlide {
                title: "B",
                image: &b,
            },
        ];
        Carousel::new().slide_ms(ms).show(
            &mut ui,
            [0, 0, 400, 138],
            &slides,
            i,
            Action::none().id("back"),
            Action::none().id("forward"),
        );
        ui
    }
    fn pixels(ui: &Ui) -> Vec<u32> {
        let Kind::Image(r) = &ui.items[0].kind else {
            panic!()
        };
        (0..4).map(|x| r.pixel(x, 0).unwrap()).collect()
    }
    #[test]
    fn direction_and_interruption() {
        let mut motion = Slides::default();
        let now = Instant::now();
        for (key, expected) in [("back", vec![7, 8, 1, 2]), ("forward", vec![3, 4, 5, 6])] {
            let a = scene(0, 280);
            let mut b = scene(1, 280);
            motion.input(&a, key);
            motion.paint_at(&a, &mut b, false, now);
            assert_eq!(pixels(&a), pixels(&b));
            let mut mid = scene(1, 280);
            let t = now + Duration::from_millis(58);
            motion.paint_at(&b, &mut mid, false, t);
            assert_eq!(pixels(&mid), expected);
            let mut reverse = scene(0, 280);
            motion.paint_at(&mid, &mut reverse, false, t);
            assert_eq!(pixels(&reverse), expected);
            let mut end = scene(0, 280);
            motion.paint_at(&reverse, &mut end, false, t + Duration::from_millis(280));
            assert_eq!(pixels(&end), pixels(&a));
            assert!(!motion.active());
        }
    }
    #[test]
    fn instant_and_reduced_motion() {
        for (ms, reduced) in [(0, false), (280, true)] {
            let mut motion = Slides::default();
            let mut b = scene(1, ms);
            motion.paint(&scene(0, ms), &mut b, reduced);
            assert_eq!(pixels(&b), vec![5, 6, 7, 8]);
            assert!(!motion.active());
        }
    }
    // The desktop --verify runs compare the mounted screen with the model's.
    #[test]
    fn diagnostics_compare_the_screen_after_the_transition() {
        let mut motion = Slides::default();
        let before = scene(0, 280);
        motion.input(&before, "forward");
        let mut mounted = scene(1, 280);
        let mut now = Instant::now();
        motion.paint_at(&before, &mut mounted, false, now);
        assert!(mounted.items != scene(1, 280).items, "no in-between image");
        let motion = std::cell::RefCell::new(motion);
        settle(
            || motion.borrow().active(),
            || {
                now += Duration::from_millis(100);
                let mut next = scene(1, 280);
                motion
                    .borrow_mut()
                    .paint_at(&mounted, &mut next, false, now);
                mounted = next;
            },
        );
        assert!(mounted.items == scene(1, 280).items);
    }
}
