use naru_ui::media::{FrameSequence, Playback, Raster, VectorImage};
use naru_ui::{Button, Fill, State, Style, Ui};
use std::{cell::RefCell, fs::File, io::Read, path::Path, sync::OnceLock, time::Duration};

mod video;

pub const PAGES: &[(&str, &str)] = &[
    ("ui.images", "이미지와 SVG"),
    ("ui.frames", "영상 프레임 재생"),
    ("ui.video", "동영상과 오디오"),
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
  <g transform="rotate(-15 32 18)">
    <path d="M 7 23 C 18 5 46 8 56 23 A 32 7 0 0 1 7 23 Z" fill="#517caa"/>
    <path d="M 11 26 Q 26 10 52 16" fill="none" stroke="#94c7ff" stroke-width="2"/>
  </g>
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
    (s.page == "ui.frames" && s.on("media.playing"))
        || (s.page == "ui.images" && s.on("media.loading"))
        || video::animating(s)
}

fn image(jpeg: bool) -> &'static Raster {
    static PNG: OnceLock<Raster> = OnceLock::new();
    static JPEG: OnceLock<Raster> = OnceLock::new();
    if jpeg {
        JPEG.get_or_init(|| Raster::decode(include_bytes!("../assets/landscape.jpg")).unwrap())
    } else {
        PNG.get_or_init(|| Raster::decode(include_bytes!("../assets/landscape.png")).unwrap())
    }
}

type ImageJob = std::sync::mpsc::Receiver<Result<(String, Raster), String>>;
thread_local! {
    static LOADING:RefCell<Option<ImageJob>>=const{RefCell::new(None)};
    static OPEN_IMAGE: RefCell<Option<Raster>> = const { RefCell::new(None) };
}

fn open_image(path: &Path) -> Result<Raster, String> {
    const LIMIT: u64 = 32 * 1024 * 1024;
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("이미지 파일을 읽을 수 없습니다. {error}"))?;
    if bytes.len() as u64 > LIMIT {
        return Err("32MB 이하의 이미지 파일을 선택하십시오.".into());
    }
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
    {
        let source =
            std::str::from_utf8(&bytes).map_err(|_| "SVG 파일의 인코딩을 확인하십시오.")?;
        return VectorImage::from_svg(source)
            .map(|image| image.raster().clone())
            .map_err(|e| e.to_string());
    }
    Raster::decode(&bytes).map_err(|e| e.to_string())
}

pub fn leaving_video(s: &mut State) {
    video::close(s);
}

pub fn render(s: &State, u: &mut Ui) {
    match s.page.as_str() {
        "ui.images" => {
            let jpeg = s.on("media.jpeg");
            let loaded = s.get("media.loaded");
            let example_title = if jpeg {
                "JPEG 이미지"
            } else {
                "PNG 이미지"
            };
            let title = if loaded.is_empty() {
                example_title
            } else {
                loaded
            };
            u.text([62, 64, 465, 32], title, Style::Heading);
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
            let loaded_image = if loaded.is_empty() {
                None
            } else {
                OPEN_IMAGE.with_borrow(Clone::clone)
            };
            u.raster_image(
                image_rect,
                loaded_image.as_ref().unwrap_or_else(|| image(jpeg)),
            );
            u.vector_image(svg_rect, vector());
            u.button(
                [60, 474, 141, 42],
                if alternate { "원래 크기" } else { "확대" },
                "media:zoom",
                Button::Primary,
            );
            u.button(
                [217, 474, 90, 42],
                "PNG",
                "media:png",
                if jpeg {
                    Button::Normal
                } else {
                    Button::Selected
                },
            );
            u.button(
                [321, 474, 90, 42],
                "JPEG",
                "media:jpeg",
                if jpeg {
                    Button::Selected
                } else {
                    Button::Normal
                },
            );
            u.button(
                [427, 474, 155, 42],
                "이미지 파일 열기",
                "media:file",
                Button::Normal,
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
        "ui.video" => video::render(s, u),
        _ => {}
    }
}

pub fn action(s: &mut State, a: &str, interactive: bool) -> bool {
    if s.page == "ui.video" {
        return video::action(s, a, interactive);
    }
    if a == "@tick" && s.on("media.loading") && s.page == "ui.images" {
        LOADING.with_borrow_mut(|slot| {
            if let Some(job) = slot.as_ref() {
                match job.try_recv() {
                    Err(std::sync::mpsc::TryRecvError::Empty) => return,
                    Ok(Ok((name, image))) => {
                        OPEN_IMAGE.with_borrow_mut(|slot| *slot = Some(image));
                        s.set("media.loaded", name);
                        s.status = "이미지를 불러왔습니다.".into();
                    }
                    Ok(Err(error)) => s.status = error,
                    Err(_) => s.status = "이미지를 불러오지 못했습니다.".into(),
                }
            }
            s.set("media.loading", "0");
            *slot = None;
        });
        return true;
    }
    if a == "media:file" {
        if s.on("media.loading") {
            return true;
        }
        if !interactive {
            s.set("media.loaded", "예제 이미지");
            return true;
        }
        let result = naru_ui::services::pick_file().and_then(|path| {
            let Some(path) = path else { return Ok(()) };
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::Builder::new()
                .name("image-decode".into())
                .spawn(move || {
                    let name = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let _ = tx.send(open_image(&path).map(|image| (name, image)));
                })
                .map_err(|e| e.to_string())?;
            LOADING.with_borrow_mut(|slot| *slot = Some(rx));
            s.set("media.loading", "1");
            s.status = "이미지 불러오는 중".into();
            Ok(())
        });
        if let Err(error) = result {
            s.status = error;
        }
        return true;
    }
    if matches!(a, "media:png" | "media:jpeg") {
        s.set("media.loaded", "");
        if interactive {
            s.set("media.loading", "0");
            LOADING.with_borrow_mut(|slot| *slot = None);
            OPEN_IMAGE.with_borrow_mut(|slot| *slot = None);
        }
        s.set("media.jpeg", if a == "media:jpeg" { "1" } else { "0" });
        return true;
    }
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
        "@case:ui.images|media:jpeg",
        "@case:ui.frames|media:middle",
        "@case:ui.frames|media:seek:16>>media:play>>@tick",
        "@case:ui.frames|media:seek:4>>media:play",
        "@case:ui.video|video:open>>video:middle>>video:mute",
        "@case:ui.video|video:open>>video:pause",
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
        assert_eq!(
            before
                .items
                .iter()
                .filter(|i| matches!(i.kind, naru_ui::Kind::Image(_)))
                .count(),
            2
        );
        let png = image(false);
        let jpeg = image(true);
        assert_eq!(png.dimensions(), jpeg.dimensions());
        assert_eq!(png.rgba()[3], 0);
        assert_eq!(jpeg.rgba()[3], 255);
        let mut after = Ui::default();
        action(&mut s, "media:zoom", false);
        render(&s, &mut after);
        assert_ne!(before.items, after.items);
        assert!(after.items.len() < 260);
    }

    #[test]
    fn gallery_play_pause_seek_and_end_use_the_frame_sequence() {
        let mut s = State::default();
        s.go("ui.frames");
        action(&mut s, "media:play", false);
        assert!(animating(&s));
        assert!(action(&mut s, "@tick", false));
        assert_eq!(frame(&s), 1);
        assert_ne!(clip().frame(0), clip().frame(1));
        action(&mut s, "media:play", false);
        assert!(!action(&mut s, "@tick", false));
        action(&mut s, "media:seek:16", false);
        action(&mut s, "media:play", false);
        action(&mut s, "@tick", false);
        assert_eq!(frame(&s), 17);
        assert!(!animating(&s));
        action(&mut s, "media:play", false);
        assert_eq!(frame(&s), 0);
        action(&mut s, "media:stop", false);
        assert!(!animating(&s));
    }
}
