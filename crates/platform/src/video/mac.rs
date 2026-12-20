use super::Position;
use objc2::{Encode, Encoding, MainThreadMarker, class, msg_send, runtime::AnyObject};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::{path::Path, ptr::null_mut, time::Duration};

#[link(name = "AVKit", kind = "framework")]
unsafe extern "C" {}
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}
#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMTimeMakeWithSeconds(seconds: f64, preferred_timescale: i32) -> CMTime;
    fn CMTimeGetSeconds(time: CMTime) -> f64;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CMTime {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}

unsafe impl Encode for CMTime {
    const ENCODING: Encoding = Encoding::Struct(
        "CMTime",
        &[
            Encoding::LongLong,
            Encoding::Int,
            Encoding::UInt,
            Encoding::LongLong,
        ],
    );
}

type Id = *mut AnyObject;

pub(super) struct Player {
    player: Id,
    window: Id,
}

impl Player {
    pub(super) fn open(path: &Path) -> Result<Self, String> {
        MainThreadMarker::new().ok_or("UI 스레드에서 영상 재생을 시작하십시오.")?;
        let path = path
            .to_str()
            .ok_or("영상 파일 경로의 문자를 확인하십시오.")?;
        unsafe {
            let path = NSString::from_str(path);
            let url: Id = msg_send![class!(NSURL), fileURLWithPath:&*path];
            let player: Id = msg_send![class!(AVPlayer), playerWithURL:url];
            if player.is_null() {
                return Err("영상을 열 수 없습니다.".into());
            }
            let rect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(640., 390.));
            let alloc: Id = msg_send![class!(NSWindow), alloc];
            let window: Id = msg_send![alloc, initWithContentRect:rect, styleMask:15_usize, backing:2_usize, defer:false];
            if window.is_null() {
                return Err("영상 재생 창을 열 수 없습니다.".into());
            }
            let _: () = msg_send![window, setReleasedWhenClosed:false];
            let title = NSString::from_str("영상 재생");
            let _: () = msg_send![window, setTitle:&*title];
            let alloc: Id = msg_send![class!(AVPlayerView), alloc];
            let view: Id = msg_send![alloc, initWithFrame:rect];
            let _: () = msg_send![view, setPlayer:player];
            let _: () = msg_send![view, setControlsStyle:1_isize];
            let _: () = msg_send![window, setContentView:view];
            let _: () = msg_send![view, release];
            let _: () = msg_send![window, center];
            let _: () = msg_send![window, makeKeyAndOrderFront:null_mut::<AnyObject>()];
            let player: Id = msg_send![player, retain];
            let result = Self { player, window };
            result.play()?;
            Ok(result)
        }
    }

    pub(super) fn is_open(&self) -> bool {
        unsafe { msg_send![self.window, isVisible] }
    }

    pub(super) fn play(&self) -> Result<(), String> {
        if let Some(pos) = self.position()?
            && pos.elapsed >= pos.duration
        {
            self.seek(Duration::ZERO)?;
        }
        unsafe {
            let _: () = msg_send![self.player, play];
        }
        Ok(())
    }

    pub(super) fn pause(&self) -> Result<(), String> {
        unsafe {
            let _: () = msg_send![self.player, pause];
        }
        Ok(())
    }

    pub(super) fn seek(&self, elapsed: Duration) -> Result<(), String> {
        unsafe {
            let time = CMTimeMakeWithSeconds(elapsed.as_secs_f64(), 600);
            // AVPlayer's default tolerance may land on the first key frame of a short clip.
            let zero = CMTimeMakeWithSeconds(0., 600);
            let _: () =
                msg_send![self.player,seekToTime:time,toleranceBefore:zero,toleranceAfter:zero];
        }
        Ok(())
    }

    pub(super) fn set_muted(&self, muted: bool) -> Result<(), String> {
        unsafe {
            let _: () = msg_send![self.player, setMuted:muted];
        }
        Ok(())
    }

    pub(super) fn position(&self) -> Result<Option<Position>, String> {
        unsafe {
            let status: isize = msg_send![self.player, status];
            if status == 2 {
                return Err("이 영상의 형식이나 코덱으로 재생할 수 없습니다.".into());
            }
            let item: Id = msg_send![self.player, currentItem];
            if item.is_null() {
                return Ok(None);
            }
            let status: isize = msg_send![item, status];
            if status == 2 {
                return Err("이 영상의 형식이나 코덱으로 재생할 수 없습니다.".into());
            }
            let duration: CMTime = msg_send![item, duration];
            let Some(duration) = time(duration) else {
                return Ok(None);
            };
            let elapsed: CMTime = msg_send![self.player, currentTime];
            let rate: f32 = msg_send![self.player, rate];
            Ok(Some(Position {
                elapsed: time(elapsed).unwrap_or_default(),
                duration,
                playing: rate != 0.,
            }))
        }
    }
}

fn time(value: CMTime) -> Option<Duration> {
    let seconds = unsafe { CMTimeGetSeconds(value) };
    Duration::try_from_secs_f64(seconds).ok()
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.pause();
        unsafe {
            let _: () = msg_send![self.window, close];
            let _: () = msg_send![self.window, release];
            let _: () = msg_send![self.player, release];
        }
    }
}
