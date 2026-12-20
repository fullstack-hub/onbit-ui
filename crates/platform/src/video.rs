//! Native playback from a local media file. Platform decoders deliver both video
//! and audio. The player and its window stay on the calling UI thread.

#[cfg(target_os = "linux")]
#[path = "video/linux.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "video/mac.rs"]
mod os;
#[cfg(windows)]
#[path = "video/windows.rs"]
mod os;

use std::{path::Path, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub elapsed: Duration,
    pub duration: Duration,
    pub playing: bool,
}

pub struct VideoPlayer(os::Player);

impl VideoPlayer {
    /// Opens a native playback window and starts playing a local file.
    /// Available containers and codecs are supplied by the operating system.
    pub fn open(path: &Path) -> Result<Self, String> {
        if !path.is_absolute() || !path.is_file() {
            return Err("재생할 로컬 파일의 절대 경로를 확인하십시오.".into());
        }
        os::Player::open(path).map(Self)
    }

    pub fn is_open(&self) -> bool {
        self.0.is_open()
    }

    pub fn play(&self) -> Result<(), String> {
        self.0.play()
    }

    pub fn pause(&self) -> Result<(), String> {
        self.0.pause()
    }

    pub fn seek(&self, elapsed: Duration) -> Result<(), String> {
        self.0.seek(elapsed)
    }

    pub fn set_muted(&self, muted: bool) -> Result<(), String> {
        self.0.set_muted(muted)
    }

    /// Returns None while the platform is still loading the media item.
    pub fn position(&self) -> Result<Option<Position>, String> {
        self.0.position()
    }
}
