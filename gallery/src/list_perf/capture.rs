//! The Gallery reads only a small strip through its row tag on the primary
//! display. No desktop images leave the GPU or get saved to disk.
#![allow(unsafe_op_in_unsafe_fn)]
use super::markers;
use std::{sync::mpsc, thread};
use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{Interface, Result},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT},
    Graphics::Gdi::ClientToScreen,
    System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

const WIDTH: u32 = 128;
const HEIGHT: u32 = 32;
pub(super) struct Sample {
    pub time: i64,
    pub row: usize,
    pub combined: u32,
}
/// Optional observer telemetry, separate from the stream of changed tags.
pub(super) struct Read {
    pub desktop: i64,
    pub acquired: i64,
    pub finished: i64,
    pub released: i64,
    pub row: Option<usize>,
    pub combined: u32,
}
impl Read {
    fn changed_tag(&self, previous: &mut Option<usize>) -> Option<Sample> {
        let row = self.row?;
        if previous.replace(row) == Some(row) {
            return None;
        }
        Some(Sample {
            time: self.desktop,
            row,
            combined: self.combined,
        })
    }
}

#[test]
fn delayed_reads_retain_their_own_desktop_time_and_do_not_interpolate() {
    let mut prior = None;
    let mut read = Read {
        desktop: 100,
        acquired: 200,
        released: 300,
        finished: 4500,
        row: Some(6),
        combined: 2,
    };
    let tag = read.changed_tag(&mut prior).unwrap();
    assert_eq!((tag.time, tag.row, tag.combined), (100, 6, 2));
    read.row = None;
    assert!(read.changed_tag(&mut prior).is_none());
    read.row = Some(6);
    assert!(read.changed_tag(&mut prior).is_none());
    read.row = Some(0);
    read.desktop = 8400;
    assert_eq!(read.changed_tag(&mut prior).unwrap().time, 8400);
}

pub(super) struct Capture {
    pub reads: mpsc::Receiver<Read>,
    pub samples: mpsc::Receiver<Sample>,
    pub origin: i64,
    stop: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}
impl Capture {
    pub fn start() -> Option<Self> {
        if cfg!(test) || std::env::var_os("ONBIT_LIST_NO_CAPTURE").is_some() {
            return None;
        }
        let (tx, samples) = mpsc::channel();
        let (report, reads) = mpsc::channel();
        let trace = std::env::var_os("ONBIT_LIST_TRACE").is_some();
        let (stop, rx) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(0);
        let worker = thread::spawn(move || unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let Ok(screen) = Screen::open() else {
                eprintln!("Primary display duplication unavailable");
                return;
            };
            if ready.send(()).is_err() {
                return;
            }
            let early_release = trace && std::env::var_os("ONBIT_LIST_EARLY_RELEASE").is_some();
            let pipelined = std::env::var_os("ONBIT_LIST_PIPELINED").is_some();
            let mut pending: Option<(Read, bool)> = None;
            let mut window: HWND = std::ptr::null_mut();
            let mut positioned = false;
            let mut previous = None;
            let publish = |read: Read, previous: &mut Option<usize>| {
                if let Some(change) = read.changed_tag(previous) {
                    let _ = tx.send(change);
                }
                if trace {
                    let _ = report.send(read);
                }
            };
            let finish = |(mut read, diagnose): (Read, bool), previous: &mut Option<usize>| {
                read.row = screen.read(diagnose);
                if trace {
                    read.finished = now();
                }
                publish(read, previous);
            };
            let mut observations = 0;
            while matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                if window.is_null() {
                    EnumWindows(Some(find), (&raw mut window) as LPARAM);
                }
                // A shell launcher can keep the comparison window behind
                // another application. Place only our trial window, once,
                // before observing either renderer. Never activate it.
                if !positioned && !window.is_null() {
                    let mut rect = RECT::default();
                    if GetWindowRect(window, &mut rect) != 0 {
                        positioned = SetWindowPos(
                            window,
                            HWND_TOPMOST,
                            ((screen.size[0] - (rect.right - rect.left)) / 2).max(0),
                            ((screen.size[1] - (rect.bottom - rect.top)) / 2).max(0),
                            0,
                            0,
                            SWP_ASYNCWINDOWPOS | SWP_NOSIZE | SWP_NOACTIVATE,
                        ) != 0;
                    }
                }
                let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut resource = None;
                let result = screen.output.AcquireNextFrame(12, &mut info, &mut resource);
                let acquired = trace.then(now).unwrap_or_default();
                // The GPU has had the entire wait to copy the previous strip.
                // Drain before reusing it, even on idle, a pointer event, or
                // a timeout. Each tag keeps its own DXGI timestamp and count.
                if let Some(prior) = pending.take() {
                    finish(prior, &mut previous);
                }
                if let Err(e) = result {
                    if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                        continue;
                    }
                    eprintln!("Desktop duplication stopped: {e}");
                    break;
                }
                if info.LastPresentTime <= 0 {
                    if screen.output.ReleaseFrame().is_err() {
                        break;
                    }
                    continue;
                }
                observations += 1;
                if observations == 60 && previous.is_none() {
                    let mut origin = POINT::default();
                    let mut client = RECT::default();
                    ClientToScreen(window, &mut origin);
                    GetClientRect(window, &mut client);
                    eprintln!(
                        "No row tag yet. Client {}x{} at {},{} DPI {}",
                        client.right,
                        client.bottom,
                        origin.x,
                        origin.y,
                        GetDpiForWindow(window)
                    );
                }
                if window.is_null() {
                    EnumWindows(Some(find), (&raw mut window) as LPARAM);
                }
                // After CopySubresourceRegion, the small staging texture belongs
                // to us. Compare holding the desktop during Map with returning
                // it before waiting on the GPU. Keep the original DXGI time.
                let copied = resource
                    .and_then(|r| r.cast::<ID3D11Texture2D>().ok())
                    .is_some_and(|texture| screen.copy_strip(window, &texture));
                let diagnose = observations == 60 && previous.is_none();
                let mut read = Read {
                    desktop: micros(info.LastPresentTime),
                    combined: info.AccumulatedFrames,
                    acquired,
                    row: None,
                    finished: 0,
                    released: 0,
                };
                if copied && pipelined {
                    screen.context.Flush();
                } else if copied && !early_release {
                    read.row = screen.read(diagnose);
                }
                if trace {
                    read.finished = now();
                }
                if screen.output.ReleaseFrame().is_err() {
                    break;
                }
                if trace {
                    read.released = now();
                }
                if copied && pipelined {
                    pending = Some((read, diagnose));
                } else if copied && early_release {
                    finish((read, diagnose), &mut previous);
                } else {
                    publish(read, &mut previous);
                }
            }
            if let Some(prior) = pending {
                finish(prior, &mut previous);
            }
        });
        if started.recv().is_err() {
            let _ = worker.join();
            return None;
        }
        Some(Self {
            samples,
            reads,
            origin: now(),
            stop,
            worker: Some(worker),
        })
    }
}
pub(super) fn now() -> i64 {
    let mut ticks = 0;
    unsafe {
        QueryPerformanceCounter(&mut ticks);
    }
    micros(ticks)
}
fn micros(t: i64) -> i64 {
    let mut f = 0;
    unsafe {
        QueryPerformanceFrequency(&mut f);
    }
    (t as i128 * 1_000_000 / f as i128) as i64
}
unsafe extern "system" fn find(hwnd: HWND, out: LPARAM) -> i32 {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let mut rect = RECT::default();
    if pid == std::process::id()
        && IsWindowVisible(hwnd) != 0
        && GetClientRect(hwnd, &mut rect) != 0
        && rect.right >= 600
        && rect.bottom >= 400
    {
        *(out as *mut HWND) = hwnd;
        return 0;
    }
    1
}
/// Choose the very same physical output for input and readback.
unsafe fn primary() -> Result<(IDXGIAdapter1, IDXGIOutput, [i32; 2])> {
    let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
    for i in 0.. {
        let adapter = factory.EnumAdapters1(i)?;
        for j in 0.. {
            let Ok(out) = adapter.EnumOutputs(j) else {
                break;
            };
            let desc = out.GetDesc()?;
            let r = desc.DesktopCoordinates;
            if !desc.AttachedToDesktop.as_bool()
                || r.left != 0
                || r.top != 0
                || desc.Rotation != DXGI_MODE_ROTATION_IDENTITY
            {
                continue;
            }
            return Ok((adapter, out, [r.right, r.bottom]));
        }
    }
    unreachable!()
}

/// Optional diagnostic clock. Wait on the primary monitor without changing
/// display settings, animation policy or the route requested by Recorder.
pub(super) fn input_clock() -> Option<Box<dyn FnMut() + Send>> {
    let us = std::env::var("ONBIT_LIST_VBLANK_US")
        .ok()?
        .parse::<u32>()
        .ok()?;
    let (_, output, _) = unsafe { primary() }.expect("primary display");
    let phase = std::time::Duration::from_micros(u64::from(us));
    Some(Box::new(move || {
        unsafe { output.WaitForVBlank() }.expect("primary vblank");
        if !phase.is_zero() {
            std::thread::sleep(phase);
        }
    }))
}

struct Screen {
    output: IDXGIOutputDuplication,
    context: ID3D11DeviceContext,
    strip: ID3D11Texture2D,
    size: [i32; 2],
}
impl Screen {
    unsafe fn open() -> Result<Self> {
        let (adapter, out, size) = primary()?;
        let mut device = None;
        let mut context = None;
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
        let device = device.unwrap();
        let output = out.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
        let mut strip = None;
        device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: WIDTH,
                Height: HEIGHT,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut strip),
        )?;
        Ok(Self {
            output,
            context: context.unwrap(),
            strip: strip.unwrap(),
            size,
        })
    }
    unsafe fn copy_strip(&self, hwnd: HWND, frame: &ID3D11Texture2D) -> bool {
        if hwnd.is_null() || IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
            return false;
        }
        let mut pt = POINT {
            x: 0,
            y: (36 * GetDpiForWindow(hwnd) as i32 + 48) / 96 - HEIGHT as i32 / 2,
        };
        if ClientToScreen(hwnd, &mut pt) == 0
            || pt.x < 0
            || pt.x + WIDTH as i32 > self.size[0]
            || pt.y < 0
            || pt.y + HEIGHT as i32 > self.size[1]
        {
            return false;
        }
        let (x, y) = (pt.x as u32, pt.y as u32);
        let part = D3D11_BOX {
            left: x,
            top: y,
            right: x + WIDTH,
            bottom: y + HEIGHT,
            front: 0,
            back: 1,
        };
        self.context
            .CopySubresourceRegion(&self.strip, 0, 0, 0, 0, frame, 0, Some(&part));
        true
    }

    unsafe fn read(&self, diagnose: bool) -> Option<usize> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        self.context
            .Map(&self.strip, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .ok()?;
        let result = (0..HEIGHT)
            .map(|n| (n + HEIGHT / 2) % HEIGHT)
            .find_map(|line| {
                let start = mapped
                    .pData
                    .cast::<u8>()
                    .add((line * mapped.RowPitch) as usize);
                markers::decode(std::slice::from_raw_parts(
                    start.cast::<u32>(),
                    WIDTH as usize,
                ))
            });
        if diagnose && result.is_none() {
            let mut counts = [0; 3];
            for y in 0..HEIGHT {
                let start = mapped
                    .pData
                    .cast::<u8>()
                    .add((y * mapped.RowPitch) as usize);
                for &pixel in std::slice::from_raw_parts(start.cast::<u32>(), WIDTH as usize) {
                    counts[0] += ((pixel >> 16) & 255 == 0xe7) as usize;
                    counts[1] += (pixel & 255 == 0x17) as usize;
                    counts[2] += (pixel & 255 == 0xe7) as usize;
                }
            }
            eprintln!("Tag channel matches R231 B23 B231: {counts:?}");
        }
        self.context.Unmap(&self.strip, 0);
        result
    }
}
