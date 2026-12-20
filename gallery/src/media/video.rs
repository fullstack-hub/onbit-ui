use naru_ui::{Button, Fill, State, Style, Ui, services, video::VideoPlayer};
use std::{
    cell::RefCell,
    fs::OpenOptions,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(target_os = "linux")]
const CLIP: (&str, &[u8]) = ("webm", include_bytes!("../../assets/landscape.webm"));
#[cfg(not(target_os = "linux"))]
const CLIP: (&str, &[u8]) = ("mp4", include_bytes!("../../assets/landscape.mp4"));

thread_local! {
    static ACTIVE: RefCell<Option<Example>> = const { RefCell::new(None) };
}

struct Asset(PathBuf);

impl Asset {
    fn create() -> Result<Self, String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = format!("naru-gallery-video-{}-{now}.{}", std::process::id(), CLIP.0);
        let path = std::env::temp_dir().join(name);
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|error| format!("예제 영상 파일을 만들 수 없습니다. {error}"))?;
        let asset = Self(path);
        let result = file.write_all(CLIP.1);
        drop(file);
        result.map_err(|error| format!("예제 영상 파일을 쓸 수 없습니다. {error}"))?;
        Ok(asset)
    }
}

impl Drop for Asset {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct Example {
    // Drop the player before unlinking the sample, including on Windows.
    player: VideoPlayer,
    _asset: Option<Asset>,
    started: Instant,
}

impl Example {
    fn open_file(path: &std::path::Path) -> Result<Self, String> {
        let player = VideoPlayer::open(path)?;
        Ok(Self {
            player,
            _asset: None,
            started: Instant::now(),
        })
    }

    fn open() -> Result<Self, String> {
        let asset = Asset::create()?;
        let player = VideoPlayer::open(&asset.0)?;
        Ok(Self {
            player,
            _asset: Some(asset),
            started: Instant::now(),
        })
    }
}

pub(super) fn render(s: &State, u: &mut Ui) {
    let active = s.on("video.active");
    let ready = s.on("video.ready");
    let duration = s.get("video.duration").parse::<f64>().unwrap_or_default();
    let elapsed = s.get("video.elapsed").parse::<f64>().unwrap_or_default();
    u.panel([60, 80, 1000, 440], Fill::Card, 8);
    u.text([92, 112, 926, 42], "동영상과 오디오", Style::Heading);
    u.text(
        [92, 168, 926, 38],
        format!("{} 예제 · 영상과 음성 트랙", CLIP.0.to_uppercase()),
        Style::Body,
    );
    if active {
        let status = if ready {
            if s.on("video.playing") {
                "재생 중"
            } else {
                "일시 정지"
            }
        } else {
            "영상을 불러오는 중"
        };
        u.text(
            [92, 224, 926, 38],
            format!("{status}   {elapsed:.1} / {duration:.1}초"),
            Style::Body,
        );
        u.progress(
            [92, 397, 926, 16],
            if duration > 0. {
                elapsed / duration
            } else {
                0.
            },
        );
        if ready {
            for (x, label, command) in [
                (92, "재생", "video:play"),
                (234, "일시 정지", "video:pause"),
                (376, "처음으로", "video:start"),
                (518, "가운데 이동", "video:middle"),
                (
                    660,
                    if s.on("video.muted") {
                        "음소거 해제"
                    } else {
                        "음소거"
                    },
                    "video:mute",
                ),
            ] {
                u.button([x, 314, 122, 40], label, command, Button::Normal);
            }
        }
        u.button(
            [92, 443, 166, 40],
            "재생 창 닫기",
            "video:close",
            Button::Normal,
        );
    } else {
        u.button(
            [92, 224, 166, 40],
            "예제 영상 재생",
            "video:open",
            Button::Primary,
        );
    }
    let message = s.get("video.error");
    if !message.is_empty() {
        u.text([92, 546, 926, 68], message, Style::Body);
    }
}

pub(super) fn animating(s: &State) -> bool {
    s.page == "ui.video" && s.on("video.active")
}

pub(super) fn close(s: &mut State) {
    ACTIVE.with_borrow_mut(|slot| *slot = None);
    s.set("video.active", "0");
    s.set("video.ready", "0");
    s.set("video.playing", "0");
    s.set("video.muted", "0");
    s.set("video.elapsed", "");
    s.set("video.duration", "");
}

pub(super) fn action(s: &mut State, command: &str, interactive: bool) -> bool {
    if !command.starts_with("video:") && command != "@tick" {
        return false;
    }
    if !interactive {
        // Model verification does not make sound or open a second native window.
        match command {
            "video:open" | "video:file" => {
                s.set("video.active", "1");
                s.set("video.ready", "1");
                s.set("video.playing", "1");
                s.set("video.duration", "6");
            }
            "video:close" => s.set("video.active", "0"),
            "video:play" => s.set("video.playing", "1"),
            "video:pause" => s.set("video.playing", "0"),
            "video:start" => s.set("video.elapsed", "0"),
            "video:middle" => s.set("video.elapsed", "3"),
            "video:mute" => s.toggle("video.muted"),
            "@tick" => {}
            _ => return false,
        }
        return true;
    }
    if command == "video:close" {
        close(s);
        return true;
    }
    let result: Result<bool, String> = ACTIVE.with_borrow_mut(|slot| {
        if matches!(command, "video:open" | "video:file") {
            if slot.is_none() {
                let opened = if command == "video:file" {
                    let Some(path) = services::pick_file()? else {
                        return Ok(true);
                    };
                    Example::open_file(&path)?
                } else {
                    Example::open()?
                };
                *slot = Some(opened);
                s.set("video.error", "");
                s.set("video.active", "1");
            }
            return Ok(true);
        }
        let Some(example) = slot.as_ref() else {
            return Ok(false);
        };
        let player = &example.player;
        match command {
            "@tick" => {
                if !player.is_open() {
                    return Ok(false);
                }
                if let Some(pos) = player.position()? {
                    s.set("video.ready", "1");
                    s.set("video.playing", if pos.playing { "1" } else { "0" });
                    s.set("video.elapsed", format!("{:.1}", pos.elapsed.as_secs_f64()));
                    s.set(
                        "video.duration",
                        format!("{:.3}", pos.duration.as_secs_f64()),
                    );
                } else if example.started.elapsed() > Duration::from_secs(12) {
                    return Err(
                        "영상 정보를 읽지 못했습니다. 시스템 미디어 코덱을 확인하십시오.".into(),
                    );
                }
            }
            "video:play" => player.play()?,
            "video:pause" => player.pause()?,
            "video:start" => player.seek(Duration::ZERO)?,
            "video:middle" => {
                let Some(pos) = player.position()? else {
                    return Ok(true);
                };
                player.seek(pos.duration / 2)?;
            }
            "video:mute" => {
                let muted = !s.on("video.muted");
                player.set_muted(muted)?;
                s.set("video.muted", if muted { "1" } else { "0" });
            }
            _ => return Ok(false),
        }
        Ok(true)
    });
    match result {
        Ok(false) => close(s),
        Err(error) => {
            // A failed seek must leave the running player and its progress intact.
            if matches!(command, "@tick" | "video:open" | "video:file") {
                close(s);
            }
            s.set("video.error", error);
        }
        Ok(true) => {}
    }
    true
}
