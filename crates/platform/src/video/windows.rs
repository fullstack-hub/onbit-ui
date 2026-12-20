use super::Position;
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
    rc::Rc,
    sync::OnceLock,
    time::Duration,
};
use windows::{
    Win32::{
        Media::MediaFoundation::{
            IMFPMediaPlayer, MFP_MEDIAPLAYER_STATE_PLAYING,
            MFP_OPTION_NO_REMOTE_DESKTOP_OPTIMIZATION, MFP_POSITIONTYPE_100NS,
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
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::*,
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

#[path = "windows/software.rs"]
mod software;
use software::{Frame, Software};

const VIDEO_CLASS: *const u16 = w!("NaruVideoWindow");

#[derive(Default)]
struct WindowState {
    player: RefCell<Option<IMFPMediaPlayer>>,
    paint_updates: Cell<usize>,
    software_paints: Cell<usize>,
    frame: RefCell<Option<Frame>>,
    software_active: Cell<bool>,
}

fn state(hwnd: HWND) -> Option<Rc<WindowState>> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState;
        if ptr.is_null() {
            return None;
        }
        Rc::increment_strong_count(ptr);
        Some(Rc::from_raw(ptr))
    }
}

unsafe fn refresh(hwnd: HWND) -> bool {
    let Some(state) = state(hwnd) else {
        return false;
    };
    let player = state.player.borrow().clone();
    if let Some(player) = player
        && unsafe { player.UpdateVideo() }.is_ok()
    {
        state
            .paint_updates
            .set(state.paint_updates.get().saturating_add(1));
        return true;
    }
    false
}

unsafe extern "system" fn video_window(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                if let Some(context) = state(hwnd).filter(|context| context.software_active.get()) {
                    FillRect(dc, &paint.rcPaint, GetStockObject(BLACK_BRUSH));
                    let mut rect = RECT::default();
                    GetClientRect(hwnd, &mut rect);
                    if let Some(frame) = context.frame.borrow().as_ref()
                        && frame.paint(dc, rect)
                    {
                        context
                            .software_paints
                            .set(context.software_paints.get().saturating_add(1));
                    }
                } else if !refresh(hwnd) {
                    FillRect(dc, &paint.rcPaint, GetStockObject(BLACK_BRUSH));
                }
                EndPaint(hwnd, &paint);
                0
            }
            WM_ERASEBKGND => 1,
            WM_SIZE if wparam != SIZE_MINIMIZED as usize => {
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_CLOSE => {
                if let Some(context) = state(hwnd) {
                    let player = context.player.borrow_mut().take();
                    if let Some(player) = player {
                        let _ = player.Shutdown();
                    }
                }
                DestroyWindow(hwnd);
                0
            }
            WM_NCDESTROY => {
                let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *const WindowState;
                if !ptr.is_null() {
                    drop(Rc::from_raw(ptr));
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn open_window(context: &Rc<WindowState>) -> HWND {
    let hinstance = unsafe { GetModuleHandleW(null()) };
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    if !REGISTERED.get_or_init(|| unsafe {
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(video_window),
            hInstance: hinstance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: VIDEO_CLASS,
            ..Default::default()
        }) != 0
    }) {
        return null_mut();
    }
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            VIDEO_CLASS,
            w!("영상 재생"),
            WS_OVERLAPPED | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            656,
            412,
            GetActiveWindow(),
            null_mut(),
            hinstance,
            null(),
        );
        if !window.is_null() {
            SetWindowLongPtrW(
                window,
                GWLP_USERDATA,
                Rc::into_raw(context.clone()) as isize,
            );
            ShowWindow(window, SW_SHOWNOACTIVATE);
            UpdateWindow(window);
        }
        window
    }
}

fn probe_output(hwnd: HWND) -> Option<usize> {
    // Samples the visible client surface without capturing other windows.
    // Hardware overlays can prevent GDI read-back, even with working playback.
    unsafe {
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect) == 0 {
            return None;
        }
        let dc = GetDC(hwnd);
        if dc.is_null() {
            return None;
        }
        let mut colors = [0; 9];
        let mut count = 0;
        for y in 1..=3 {
            for x in 1..=3 {
                let color = GetPixel(dc, rect.right / 4 * x, rect.bottom / 4 * y);
                if color != u32::MAX && !colors[..count].contains(&color) {
                    colors[count] = color;
                    count += 1;
                }
            }
        }
        ReleaseDC(hwnd, dc);
        Some(count)
    }
}

pub(super) struct Player {
    window: HWND,
    player: IMFPMediaPlayer,
    context: Rc<WindowState>,
    trace: bool,
    path: Vec<u16>,
    forced_software: bool,
    renderer: RefCell<Option<Software>>,
    render_requested: Cell<Option<i64>>,
    renderer_started: Cell<bool>,
}

impl Player {
    pub(super) fn open(path: &Path) -> Result<Self, String> {
        let factory = factory()?;
        let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let context = Rc::new(WindowState::default());
            let window = open_window(&context);
            if window.is_null() {
                return Err("영상 재생 창을 열 수 없습니다.".into());
            }
            let forced_software = std::env::var_os("NARU_VIDEO_SOFTWARE").is_some();
            context.software_active.set(forced_software);
            let mut player = null_mut();
            let result = factory(
                wide.as_ptr(),
                1,
                MFP_OPTION_NO_REMOTE_DESKTOP_OPTIMIZATION.0,
                null_mut(),
                if forced_software { null_mut() } else { window },
                &mut player,
            )
            .ok()
            .map_err(error);
            if result.is_err() || player.is_null() {
                DestroyWindow(window);
                return result.and(Err("영상 재생을 초기화할 수 없습니다.".into()));
            }
            let player = IMFPMediaPlayer::from_raw(player);
            let _ = player.SetBorderColor(windows::Win32::Foundation::COLORREF(0));
            context.player.replace(Some(player.clone()));
            InvalidateRect(window, null(), 0);
            Ok(Self {
                window,
                player,
                context,
                trace: std::env::var_os("NARU_VIDEO_TRACE").is_some(),
                path: wide,
                forced_software,
                renderer: RefCell::new(None),
                render_requested: Cell::new(None),
                renderer_started: Cell::new(false),
            })
        }
    }

    pub(super) fn is_open(&self) -> bool {
        state(self.window).is_some_and(|context| Rc::ptr_eq(&context, &self.context))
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
        let value = position_value(ticks);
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
            let Ok(duration) = self.player.GetDuration(&MFP_POSITIONTYPE_100NS) else {
                return Ok(None);
            };
            let duration = read_time(duration);
            let elapsed = self
                .player
                .GetPosition(&MFP_POSITIONTYPE_100NS)
                .map_or(Duration::ZERO, read_time);
            let playing = self.player.GetState().map_err(error)? == MFP_MEDIAPLAYER_STATE_PLAYING;
            if self.is_open() {
                if self.context.paint_updates.get() == 0 && !self.context.software_active.get() {
                    InvalidateRect(self.window, null(), 0);
                }
                if !self.renderer_started.get()
                    && (self.forced_software || self.native_video_failed(elapsed))
                {
                    self.renderer_started.set(true);
                    self.renderer
                        .replace(Some(Software::start(self.path.clone())?));
                    self.context.software_active.set(true);
                }
                self.update_software(elapsed)?;
                if self.trace {
                    let mut size = windows::Win32::Foundation::SIZE::default();
                    let native = self.player.GetNativeVideoSize(Some(&mut size), None);
                    let rendered = probe_output(self.window);
                    eprintln!(
                        "video_render position_ms={} native={}x{} video_ready={} paint_updates={} software_paints={} visible_colors={rendered:?}",
                        elapsed.as_millis(),
                        size.cx,
                        size.cy,
                        native.is_ok(),
                        self.context.paint_updates.get(),
                        self.context.software_paints.get(),
                    );
                }
            }
            Ok(Some(Position {
                elapsed,
                duration,
                playing,
            }))
        }
    }
    fn native_video_failed(&self, elapsed: Duration) -> bool {
        if elapsed < Duration::from_millis(800) || self.context.paint_updates.get() != 0 {
            return false;
        }
        unsafe {
            let mut video = windows::core::BOOL::default();
            let mut selected = windows::core::BOOL::default();
            self.player.GetMediaItem().is_ok_and(|item| {
                item.HasVideo(Some(&mut video), Some(&mut selected)).is_ok() && video.as_bool()
            }) && self.player.UpdateVideo().is_err()
        }
    }

    fn update_software(&self, elapsed: Duration) -> Result<(), String> {
        let holder = self.renderer.borrow();
        let Some(renderer) = holder.as_ref() else {
            return Ok(());
        };
        if let Ok(result) = renderer.frames.try_recv() {
            self.context.frame.replace(Some(result?));
            unsafe {
                InvalidateRect(self.window, null(), 0);
            }
        }
        let timestamp = (elapsed.as_nanos() / 100).min(i64::MAX as u128) as i64;
        if self.render_requested.get() != Some(timestamp)
            && renderer.request.try_send(timestamp).is_ok()
        {
            self.render_requested.set(Some(timestamp));
        }
        Ok(())
    }
}

fn position_value(ticks: i64) -> PROPVARIANT {
    PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_I8,
                Anonymous: PROPVARIANT_0_0_0 { hVal: ticks },
                ..Default::default()
            }),
        },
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
        self.renderer.get_mut().take();
        unsafe {
            self.context.player.replace(None);
            let _ = self.player.Shutdown();
            if self.is_open() {
                DestroyWindow(self.window);
            }
        }
    }
}
