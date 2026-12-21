//! Image navigation and optional playback. No worker thread or offscreen timer.
use crate::{
    Action, Button, Style, Ui,
    widgets::{CarouselSlide, Rect},
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Carousel {
    inside: bool,
    hide_page: bool,
    hide_caption: bool,
    interval_ms: u32,
    slide_ms: Option<u32>,
}

impl Carousel {
    pub fn new() -> Self {
        Self::default()
    }
    /// Horizontal slide duration in milliseconds. Defaults to 280. Use zero for instant changes.
    pub fn slide_ms(mut self, ms: u32) -> Self {
        self.slide_ms = Some(ms);
        self
    }
    pub fn arrows_inside(mut self, inside: bool) -> Self {
        self.inside = inside;
        self
    }
    pub fn show_page(mut self, visible: bool) -> Self {
        self.hide_page = !visible;
        self
    }
    pub fn show_caption(mut self, visible: bool) -> Self {
        self.hide_caption = !visible;
        self
    }
    /// Zero disables automatic navigation. The desktop event loop samples at 100 ms.
    pub fn autoplay_ms(mut self, ms: u32) -> Self {
        self.interval_ms = ms;
        self
    }

    pub fn show(
        self,
        ui: &mut Ui,
        [x, y, w, h]: Rect,
        slides: &[CarouselSlide<'_>],
        index: usize,
        previous: Action,
        next: Action,
    ) {
        if slides.is_empty() || w < 80 || h <= 0 {
            return;
        }
        let i = index % slides.len();
        let numbered = !self.hide_page;
        let compact = h < 55 || w < 140;
        let bar = if compact {
            h
        } else if h < 110 {
            28
        } else {
            38
        };
        let mut arrows = (
            [x, y + h - bar, 32, bar],
            [x + w - 32, y + h - bar, 32, bar],
        );
        let mut inset = 36;
        if compact {
            let width = (w / 3).min(62);
            arrows = ([x, y, width, h], [x + w - width, y, width, h]);
            inset = width;
        } else {
            let full = self.inside && !numbered && self.hide_caption;
            ui.raster_image([x, y, w, if full { h } else { h - bar }], slides[i].image);
            let [ix, iy, iw, ih] = ui.items.last().unwrap().rect;
            if self.inside && iw >= 88 && ih >= 40 {
                let top = iy + (ih - 32) / 2;
                arrows = ([ix + 8, top, 32, 32], [ix + iw - 40, top, 32, 32]);
                inset = 0;
            } else if full {
                // Reserve an external row when the fitted image is too narrow.
                ui.items.pop();
                ui.raster_image([x, y, w, h - bar], slides[i].image);
            }
        }
        let named = |a: Action, suffix: &str| {
            if a.key().is_empty() {
                a.id(format!("carousel:{x}:{y}:{suffix}"))
            } else {
                a
            }
        };
        let next = named(next, "next");
        let previous = named(previous, "previous");
        if !compact && slides.len() > 1 {
            ui.slides.push(Slide {
                item: ui.items.len() - 1,
                index: i,
                count: slides.len(),
                previous: previous.key().to_owned(),
                ms: self.slide_ms.unwrap_or(280),
            });
        }
        if self.interval_ms > 0 && slides.len() > 1 {
            ui.playback.push(Playback {
                interval_ms: self.interval_ms,
                slide: i,
                next: next.clone(),
            });
        }
        for (rect, action, symbol, name) in [
            (
                arrows.0,
                previous,
                if compact { "Prev" } else { "‹" },
                "Previous slide",
            ),
            (
                arrows.1,
                next,
                if compact { "Next" } else { "›" },
                "Next slide",
            ),
        ] {
            ui.label_action(action.key().to_owned(), name);
            ui.button(
                rect,
                symbol,
                action,
                if inset == 0 {
                    Button::Primary
                } else {
                    Button::Normal
                },
            );
        }
        let available = w - 2 * inset;
        let caption = !compact && !self.hide_caption && (!numbered || available >= 92);
        let page_w = if !numbered {
            0
        } else if caption {
            48
        } else {
            available
        };
        if caption {
            ui.centered_text(
                [x + inset, y + h - bar, available - page_w, bar],
                slides[i].title,
                Style::Body,
            );
        }
        if numbered {
            ui.centered_text(
                [x + w - inset - page_w, y + h - bar, page_w, bar],
                format!("{} / {}", i + 1, slides.len()),
                Style::Muted,
            );
        }
    }
}

#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct Slide {
    pub item: usize,
    pub index: usize,
    pub count: usize,
    pub previous: String,
    pub ms: u32,
}

#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct Playback {
    pub interval_ms: u32,
    pub slide: usize,
    pub next: Action,
}
