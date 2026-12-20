use naru_ui::{Button, Fill, State, Style, Ui, media::Raster};
use std::sync::OnceLock;
pub const PAGES: &[(&str, &str)] = &[("ui.images", "이미지와 투명도")];

fn sample(alpha: bool) -> &'static Raster {
    static SAMPLES: [OnceLock<Raster>; 2] = [const { OnceLock::new() }; 2];
    SAMPLES[alpha as usize].get_or_init(|| {
        let mut pixels = Vec::with_capacity(64 * 40 * 4);
        for y in 0..40 {
            for x in 0..64 {
                let rgb = if (x - 45i32).pow(2) + (y - 12i32).pow(2) < 36 {
                    [255, 207, 98]
                } else if y > 13 + (x - 20i32).abs() / 2 {
                    [29, 109, 110]
                } else if y > 18 + (x - 48i32).abs() / 3 {
                    [64, 151, 140]
                } else {
                    [75, 142 + y * 2, 220]
                };
                pixels.extend(rgb.map(|c| c as u8));
                pixels.push(if alpha { (x * 255 / 63) as u8 } else { 255 });
            }
        }
        Raster::from_rgba(64, 40, pixels).unwrap()
    })
}

pub fn render(s: &State, u: &mut Ui) {
    u.panel([0, 0, 1120, 700], Fill::Canvas, 0);
    u.text([40, 22, 760, 42], PAGES[0].1, Style::Title);
    u.separator([40, 80, 1040, 1]);
    u.button(
        [40, 108, 160, 40],
        "투명도 전환",
        "image:alpha",
        Button::Normal,
    );
    u.button(
        [218, 108, 160, 40],
        "크기 전환",
        "image:size",
        Button::Normal,
    );
    u.button([396, 108, 160, 40], "배경 전환", "image:bg", Button::Normal);
    let color = if s.on("image:bg") {
        Fill::Dark
    } else {
        Fill::Tint
    };
    u.panel([40, 176, 1040, 448], color, 0);
    let rect = if s.on("image:size") {
        [400, 300, 320, 200]
    } else {
        [40, 176, 1040, 448]
    };
    u.raster_image(rect, sample(s.on("image:alpha")));
    u.text(
        [40, 638, 760, 30],
        if s.on("image:alpha") {
            "RGBA   64 × 40   투명도 적용"
        } else {
            "RGBA   64 × 40   불투명"
        },
        Style::Muted,
    );
}
pub fn action(s: &mut State, a: &str) -> bool {
    if s.page == "ui.images" && matches!(a, "image:alpha" | "image:size" | "image:bg") {
        s.toggle(a);
        true
    } else {
        false
    }
}
pub fn cases() -> Vec<String> {
    (1..8)
        .map(|mask| {
            format!(
                "@case:ui.images|{}",
                ["image:alpha", "image:size", "image:bg"]
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &a)| (mask & (1 << i) != 0).then_some(a))
                    .collect::<Vec<_>>()
                    .join(">>")
            )
        })
        .collect()
}
#[test]
fn each_toggle_changes_the_surface_and_reverses() {
    let mut s = State::default();
    s.go("ui.images");
    let scene = |s: &State| {
        let mut u = Ui::default();
        render(s, &mut u);
        u.items
    };
    let before = scene(&s);
    for event in ["image:alpha", "image:size", "image:bg"] {
        assert!(action(&mut s, event));
        assert_ne!(scene(&s), before);
        assert!(action(&mut s, event));
        assert_eq!(scene(&s), before);
    }
}
