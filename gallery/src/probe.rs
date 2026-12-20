//! Explicit desktop integration run. No service effects in --verify.
use super::*;
use std::{fs::File, io::Write, path::PathBuf, time::Duration};

struct Probe {
    gallery: Gallery,
    step: u32,
    out: File,
    path: PathBuf,
    player: Option<video::VideoPlayer>,
    paused: Option<Duration>,
    target: Option<Duration>,
    failed: bool,
}
pub fn start() {
    let mut args = std::env::args_os().skip(2);
    let out = File::create_new(args.next().expect("report path")).expect("new report");
    let path = PathBuf::from(args.next().expect("video path"));
    let mut gallery = Gallery::open("ui.system");
    gallery.interactive = true;
    gallery.edit("clip", "Naru accessibility test 19".into());
    run(Probe {
        gallery,
        step: 0,
        out,
        path,
        player: None,
        paused: None,
        target: None,
        failed: false,
    })
}
impl Probe {
    fn log(&mut self, name: &str, ok: bool, detail: impl std::fmt::Debug) {
        self.failed |= !ok;
        writeln!(self.out, "{name} ok={ok} {detail:?}").unwrap();
        self.out.flush().unwrap();
    }
    fn position(&self) -> Option<video::Position> {
        self.player.as_ref()?.position().ok()?
    }
}
impl Application for Probe {
    fn title(&self) -> &str {
        "Naru Gallery Dev"
    }
    fn size(&self) -> (i32, i32) {
        self.gallery.size()
    }
    fn render(&self) -> Ui {
        self.gallery.render()
    }
    fn value(&self, key: &str) -> &str {
        self.gallery.value(key)
    }
    fn edit(&mut self, key: &str, value: String) {
        self.gallery.edit(key, value)
    }
    fn animating(&self) -> bool {
        true
    }
    fn dispatch(&mut self, event: &str) {
        self.gallery.dispatch(event)
    }
    fn tick(&mut self) {
        self.step += 1;
        match self.step {
            12 => {
                let result = services::check_clipboard();
                self.log("clipboard", result.is_ok(), result);
            }
            25 => {
                let result = services::announce("Naru accessibility test 19");
                self.log("announcement_request", result.is_ok(), result);
            }
            75 => {
                let result = services::speak("Naru speech test number nineteen.");
                self.log("speech_request", result.is_ok(), result);
            }
            135 => {
                self.gallery.dispatch("go:ui.frames");
                match video::VideoPlayer::open(&self.path) {
                    Ok(player) => {
                        self.log("video_open", player.is_open(), ());
                        self.player = Some(player);
                    }
                    Err(error) => self.log("video_open", false, error),
                }
            }
            155 => {
                let p = self.position();
                self.log(
                    "video_progress",
                    p.as_ref()
                        .is_some_and(|v| v.playing && !v.elapsed.is_zero()),
                    p,
                );
                if let Some(v) = &self.player {
                    let result = v.pause();
                    self.log("pause", result.is_ok(), result);
                }
            }
            160 => self.paused = self.position().map(|v| v.elapsed),
            165 => {
                let p = self.position();
                self.log(
                    "paused",
                    p.as_ref()
                        .is_some_and(|v| !v.playing && Some(v.elapsed) == self.paused),
                    p,
                );
                if let Some(v) = &self.player
                    && let Some(p) = p
                {
                    let t = if p.elapsed > p.duration / 2 {
                        p.duration / 5
                    } else {
                        p.duration * 3 / 4
                    };
                    self.target = Some(t);
                    let result = v.seek(t);
                    self.log("seek", result.is_ok(), (t, result));
                }
            }
            172 => {
                let p = self.position();
                self.log(
                    "seek_result",
                    p.as_ref().is_some_and(|v| {
                        self.target
                            .is_some_and(|t| v.elapsed.abs_diff(t) < Duration::from_millis(350))
                    }),
                    p,
                );
                if let Some(v) = &self.player {
                    let result = v
                        .set_muted(true)
                        .and_then(|()| v.set_muted(false))
                        .and_then(|()| v.play());
                    self.log("mute_resume", result.is_ok(), result);
                }
            }
            176 => {
                let p = self.position();
                self.log(
                    "resumed",
                    p.as_ref()
                        .is_some_and(|v| self.target.is_some_and(|t| v.elapsed > t)),
                    p,
                );
            }
            192 => {
                self.player.take();
                self.log("finished", !self.failed, ());
                std::process::exit(i32::from(self.failed))
            }
            _ => {
                if self.player.is_some() {
                    let _ = self.position();
                }
            }
        }
    }
}
