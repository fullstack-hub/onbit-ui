use naru_ui::media::{FrameSequence, Playback, Raster, VectorImage};
use naru_ui::{Button, Fill, State, Style, Ui};
use std::{sync::OnceLock, time::Duration};

pub const PAGES: &[(&str, &str)] = &[
    ("ui.images", "이미지와 SVG"),
    ("ui.frames", "영상 프레임 재생"),
];

const FRAME_DURATION: Duration = Duration::from_millis(100);
const WIDTH: usize = 32;
const HEIGHT: usize = 18;
const COUNT: usize = 18;
const PPM_HEADER: &[u8; 13] = b"P6\n32 18\n255\n";

type EncodedFrame = [u8; PPM_HEADER.len() + WIDTH * HEIGHT * 3];

/// Precompute binary raster frames from the gallery's original landscape.
const fn encoded_frame(index: usize) -> EncodedFrame {
    let mut frame = [0; PPM_HEADER.len() + WIDTH * HEIGHT * 3];
    let mut byte = 0;
    while byte < PPM_HEADER.len() {
        frame[byte] = PPM_HEADER[byte];
        byte += 1;
    }
    let mut y = 0;
    while y < HEIGHT {
        let mut x = 0;
        while x < WIDTH {
            let sun_dx = x as i32 - (7 + index as i32);
            let sun_dy = y as i32 - (5 + index as i32 / 5);
            let ridge = x.abs_diff(24) / 2 + 9;
            let color = if y >= 14 {
                if (x + index / 2) % 15 < 4 && y == 15 {
                    [93, 201, 183]
                } else {
                    [21, 91, 123]
                }
            } else if y >= ridge || y >= x.abs_diff(8) / 2 + 10 {
                [38, 71, 100]
            } else if sun_dx * sun_dx + sun_dy * sun_dy <= 9 {
                [255, 220, 106]
            } else if y < 8 {
                [72, 116, 165]
            } else {
                [108, 161, 187]
            };
            frame[byte] = color[0];
            frame[byte + 1] = color[1];
            frame[byte + 2] = color[2];
            byte += 3;
            x += 1;
        }
        y += 1;
    }
    frame
}

static ENCODED_FRAMES: [EncodedFrame; COUNT] = {
    let mut frames = [encoded_frame(0); COUNT];
    let mut index = 1;
    while index < COUNT {
        frames[index] = encoded_frame(index);
        index += 1;
    }
    frames
};

const GALLERY_VECTOR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 36">
  <rect width="64" height="36" fill="#132741"/>
  <ellipse cx="32" cy="18" rx="23" ry="10" fill="#315d91"/>
  <line x1="11" y1="26" x2="52" y2="10" stroke="#94c7ff" stroke-width="2"/>
  <circle cx="33" cy="18" r="8" fill="#eac175"/>
  <circle cx="33" cy="18" r="3" fill="#f7e8be"/>
</svg>"##;

fn clip() -> &'static FrameSequence {
    static CLIP: OnceLock<FrameSequence> = OnceLock::new();
    CLIP.get_or_init(|| {
        let frames = ENCODED_FRAMES
            .iter()
            .map(|encoded| Raster::from_ppm(encoded).unwrap())
            .collect();
        FrameSequence::new(frames, FRAME_DURATION).unwrap()
    })
}

fn vector() -> &'static VectorImage {
    static VECTOR: OnceLock<VectorImage> = OnceLock::new();
    VECTOR.get_or_init(|| VectorImage::from_svg(GALLERY_VECTOR).unwrap())
}

fn frame(s: &State) -> usize {
    s.get("media.frame")
        .parse::<usize>()
        .unwrap_or(0)
        .min(COUNT - 1)
}

pub fn animating(s: &State) -> bool {
    s.page == "ui.frames" && s.on("media.playing")
}

pub fn render(s: &State, u: &mut Ui) {
    match s.page.as_str() {
        "ui.images" => {
            u.text([62, 64, 465, 32], "PPM 이미지", Style::Heading);
            u.text([578, 64, 465, 32], "SVG 이미지", Style::Heading);
            u.panel([60, 112, 482, 318], Fill::Dark, 8);
            u.panel([576, 112, 482, 318], Fill::Dark, 8);
            let alternate = s.on("media.preview");
            let image_rect = if alternate {
                [74, 127, 452, 288]
            } else {
                [131, 164, 338, 216]
            };
            let svg_rect = if alternate {
                [590, 127, 452, 288]
            } else {
                [647, 164, 338, 216]
            };
            u.raster_image(
                image_rect,
                clip().frame(if alternate { COUNT - 1 } else { 0 }).unwrap(),
            );
            u.vector_image(svg_rect, vector());
            u.button(
                [60, 474, 141, 42],
                if alternate { "원래 크기" } else { "확대" },
                "media:zoom",
                Button::Primary,
            );
        }
        "ui.frames" => {
            let clip = clip();
            let current = frame(s);
            u.panel([60, 59, 1000, 396], Fill::Dark, 8);
            u.raster_image([88, 75, 944, 366], clip.frame(current).unwrap());
            let playing = animating(s);
            u.button(
                [60, 471, 105, 38],
                if playing { "일시 정지" } else { "재생" },
                "media:play",
                Button::Primary,
            );
            u.button([179, 471, 97, 38], "정지", "media:stop", Button::Normal);
            u.button(
                [291, 471, 117, 38],
                "이전 프레임",
                "media:previous",
                Button::Normal,
            );
            u.button(
                [422, 471, 117, 38],
                "다음 프레임",
                "media:next",
                Button::Normal,
            );
            u.button(
                [553, 471, 118, 38],
                "가운데 이동",
                "media:middle",
                Button::Normal,
            );
            u.text(
                [698, 471, 362, 38],
                format!("프레임 {} / {} · 10 FPS", current + 1, COUNT),
                Style::Body,
            );
            u.progress([60, 536, 1000, 16], current as f64 / (COUNT - 1) as f64);
            for index in 0..COUNT {
                let pitch = 1000 / COUNT as i32;
                u.button(
                    [60 + pitch * index as i32, 572, pitch - 4, 37],
                    (index + 1).to_string(),
                    format!("media:seek:{index}"),
                    if index == current {
                        Button::Selected
                    } else {
                        Button::Plain
                    },
                );
            }
        }
        _ => {}
    }
}

pub fn action(s: &mut State, a: &str) -> bool {
    if a == "media:zoom" {
        s.toggle("media.preview");
        return true;
    }
    if (a == "@tick" && !animating(s)) || (a != "@tick" && !a.starts_with("media:")) {
        return false;
    }
    let clip = clip();
    let current = frame(s);
    let mut state = Playback::default();
    if animating(s) {
        state.start(clip);
    }
    state.seek(clip, current);
    match a {
        "@tick" => {
            state.advance(clip, FRAME_DURATION);
        }
        "media:play" => {
            if state.playing() {
                state.pause()
            } else {
                state.start(clip)
            }
        }
        "media:stop" => {
            state.pause();
            state.seek(clip, 0);
        }
        "media:previous" => {
            state.pause();
            state.seek(clip, current.saturating_sub(1));
        }
        "media:next" => {
            state.pause();
            state.seek(clip, current + 1);
        }
        "media:middle" => {
            state.pause();
            state.seek(clip, COUNT / 2);
        }
        _ => {
            let Some(index) = a.strip_prefix("media:seek:").and_then(|v| v.parse().ok()) else {
                return false;
            };
            state.pause();
            state.seek(clip, index);
        }
    }
    s.set("media.frame", state.position().to_string());
    s.set("media.playing", if state.playing() { "1" } else { "0" });
    true
}

pub fn cases() -> Vec<String> {
    [
        "@case:ui.images|media:zoom",
        "@case:ui.frames|media:middle",
        "@case:ui.frames|media:seek:16>>media:play>>@tick",
        "@case:ui.frames|media:seek:4>>media:play",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_media_example_decodes_and_changes_images() {
        let mut s = State::default();
        s.go("ui.images");
        let mut before = Ui::default();
        render(&s, &mut before);
        assert!(
            before
                .items
                .iter()
                .any(|i| i.kind == naru_ui::Kind::Box(Fill::Rgb(0xff_dc_6a), 0))
        );
        let mut after = Ui::default();
        action(&mut s, "media:zoom");
        render(&s, &mut after);
        assert_ne!(before.items, after.items);
        assert!(after.items.len() < 260);
    }

    #[test]
    fn gallery_play_pause_seek_and_end_use_the_frame_sequence() {
        let mut s = State::default();
        s.go("ui.frames");
        action(&mut s, "media:play");
        assert!(animating(&s));
        assert!(action(&mut s, "@tick"));
        assert_eq!(frame(&s), 1);
        assert_ne!(clip().frame(0), clip().frame(1));
        action(&mut s, "media:play");
        assert!(!action(&mut s, "@tick"));
        action(&mut s, "media:seek:16");
        action(&mut s, "media:play");
        action(&mut s, "@tick");
        assert_eq!(frame(&s), 17);
        assert!(!animating(&s));
        action(&mut s, "media:play");
        assert_eq!(frame(&s), 0);
        action(&mut s, "media:stop");
        assert!(!animating(&s));
    }
}
