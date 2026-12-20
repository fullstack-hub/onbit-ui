use super::Position;
use std::{
    ffi::c_void,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
    sync::OnceLock,
    time::Duration,
};
use windows::{
    Win32::{
        Media::MediaFoundation::{
            IMFPMediaPlayer, MFP_MEDIAPLAYER_STATE_PLAYING, MFP_POSITIONTYPE_100NS,
        },
        System::{
            Com::StructuredStorage::{
                PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0, PropVariantClear,
                PropVariantToInt64,
            },
            Variant::VT_I8,
        },
    },
    core::{HRESULT, Interface},
};
use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW},
        UI::{Input::KeyboardAndMouse::GetActiveWindow, WindowsAndMessaging::*},
    },
    w,
};

type Factory =
    unsafe extern "system" fn(*const u16, i32, i32, *mut c_void, HWND, *mut *mut c_void) -> HRESULT;

fn factory() -> Result<Factory, String> {
    static FACTORY: OnceLock<Option<Factory>> = OnceLock::new();
    // Windows N may not have the Media Feature Pack. Preserve access to the
    // rest of the gallery on those installations.
    FACTORY
        .get_or_init(|| unsafe {
            let module = LoadLibraryW(w!("mfplay.dll"));
            if module.is_null() {
                return None;
            }
            GetProcAddress(module, c"MFPCreateMediaPlayer".as_ptr().cast())
                .map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Factory>(f))
        })
        .ok_or_else(|| "Windows Media Foundation 영상 재생 기능이 없습니다.".into())
}

pub(super) struct Player {
    window: HWND,
    player: IMFPMediaPlayer,
}

impl Player {
    pub(super) fn open(path: &Path) -> Result<Self, String> {
        let factory = factory()?;
        let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("영상 재생"),
                WS_OVERLAPPED | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                656,
                412,
                GetActiveWindow(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if window.is_null() {
                return Err("영상 재생 창을 열 수 없습니다.".into());
            }
            let mut player = null_mut();
            let result = factory(wide.as_ptr(), 1, 0, null_mut(), window, &mut player)
                .ok()
                .map_err(error);
            if result.is_err() || player.is_null() {
                DestroyWindow(window);
                return result.and(Err("영상 재생을 초기화할 수 없습니다.".into()));
            }
            let player = IMFPMediaPlayer::from_raw(player);
            ShowWindow(window, SW_SHOW);
            let instance = Self { window, player };
            Ok(instance)
        }
    }

    pub(super) fn is_open(&self) -> bool {
        unsafe { IsWindow(self.window) != 0 }
    }

    pub(super) fn play(&self) -> Result<(), String> {
        if let Some(pos) = self.position()?
            && pos.elapsed >= pos.duration
        {
            self.seek(Duration::ZERO)?;
        }
        unsafe { self.player.Play().map_err(error) }
    }

    pub(super) fn pause(&self) -> Result<(), String> {
        unsafe { self.player.Pause().map_err(error) }
    }

    pub(super) fn seek(&self, elapsed: Duration) -> Result<(), String> {
        let ticks = (elapsed.as_nanos() / 100).min(i64::MAX as u128) as i64;
        let value = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_I8,
                    Anonymous: PROPVARIANT_0_0_0 { hVal: ticks },
                    ..Default::default()
                }),
            },
        };
        unsafe {
            self.player
                .SetPosition(&MFP_POSITIONTYPE_100NS, &value)
                .map_err(error)
        }
    }

    pub(super) fn set_muted(&self, muted: bool) -> Result<(), String> {
        unsafe { self.player.SetMute(muted).map_err(error) }
    }

    pub(super) fn position(&self) -> Result<Option<Position>, String> {
        unsafe {
            let _ = self.player.UpdateVideo();
            let Ok(duration) = self.player.GetDuration(&MFP_POSITIONTYPE_100NS) else {
                return Ok(None);
            };
            let duration = read_time(duration);
            let elapsed = self
                .player
                .GetPosition(&MFP_POSITIONTYPE_100NS)
                .map_or(Duration::ZERO, read_time);
            let playing = self.player.GetState().map_err(error)? == MFP_MEDIAPLAYER_STATE_PLAYING;
            Ok(Some(Position {
                elapsed,
                duration,
                playing,
            }))
        }
    }
}

fn read_time(mut value: PROPVARIANT) -> Duration {
    let ticks = unsafe {
        let ticks = PropVariantToInt64(&value).unwrap_or_default();
        let _ = PropVariantClear(&mut value);
        ticks
    };
    Duration::from_nanos((ticks.max(0) as u64).saturating_mul(100))
}

fn error(error: windows::core::Error) -> String {
    format!("영상을 재생할 수 없습니다. {error}")
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            let _ = self.player.Shutdown();
            if self.is_open() {
                DestroyWindow(self.window);
            }
        }
    }
}
