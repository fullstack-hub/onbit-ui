use super::{error, position_value};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::{
        OnceLock,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
    },
    core::{GUID, HRESULT, Interface},
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
use windows_sys::w;

pub(super) struct Frame {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Frame {
    pub(super) unsafe fn paint(&self, dc: HDC, rect: RECT) -> bool {
        let bitmap = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: self.width,
                biHeight: -self.height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let scale =
            (rect.right as f64 / self.width as f64).min(rect.bottom as f64 / self.height as f64);
        let width = (self.width as f64 * scale).round() as i32;
        let height = (self.height as f64 * scale).round() as i32;
        unsafe {
            StretchDIBits(
                dc,
                (rect.right - width) / 2,
                (rect.bottom - height) / 2,
                width,
                height,
                0,
                0,
                self.width,
                self.height,
                self.pixels.as_ptr().cast(),
                &bitmap,
                DIB_RGB_COLORS,
                SRCCOPY,
            ) > 0
        }
    }
}

pub(super) struct Software {
    pub request: SyncSender<i64>,
    pub frames: Receiver<Result<Frame, String>>,
}

impl Software {
    pub(super) fn start(path: Vec<u16>) -> Result<Self, String> {
        let (request, positions) = sync_channel(1);
        let (output, frames) = sync_channel(1);
        std::thread::Builder::new()
            .name("naru-win-video".into())
            .spawn(move || {
                if let Err(e) = decode(&path, positions, &output) {
                    let _ = output.send(Err(error(e)));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { request, frames })
    }
}

type Read = unsafe extern "system" fn(*const u16, *mut c_void, *mut *mut c_void) -> HRESULT;
type Attributes = unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT;
type MediaType = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;

struct Api {
    read: Read,
    attributes: Attributes,
    media_type: MediaType,
    startup: Startup,
    shutdown: Shutdown,
}

impl Api {
    fn get() -> windows::core::Result<&'static Self> {
        static API: OnceLock<Option<Api>> = OnceLock::new();
        API.get_or_init(|| unsafe {
            let readwrite = LoadLibraryW(w!("mfreadwrite.dll"));
            let platform = LoadLibraryW(w!("mfplat.dll"));
            if readwrite.is_null() || platform.is_null() {
                return None;
            }
            macro_rules! function {
                ($dll:expr, $name:literal, $type:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $type>(
                        GetProcAddress($dll, $name.as_ptr().cast())?,
                    )
                };
            }
            Some(Self {
                read: function!(readwrite, c"MFCreateSourceReaderFromURL", Read),
                attributes: function!(platform, c"MFCreateAttributes", Attributes),
                media_type: function!(platform, c"MFCreateMediaType", MediaType),
                startup: function!(platform, c"MFStartup", Startup),
                shutdown: function!(platform, c"MFShutdown", Shutdown),
            })
        })
        .as_ref()
        .ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_NOTIMPL))
    }
}

struct Reader(IMFSourceReader);

impl Reader {
    unsafe fn create(api: &Api, path: &[u16]) -> windows::core::Result<Self> {
        unsafe {
            let mut raw = null_mut();
            (api.attributes)(&mut raw, 1).ok()?;
            let attributes = IMFAttributes::from_raw(raw);
            attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            raw = null_mut();
            (api.read)(path.as_ptr(), attributes.as_raw(), &mut raw).ok()?;
            let reader = IMFSourceReader::from_raw(raw);
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            reader.SetStreamSelection(stream, true)?;

            raw = null_mut();
            (api.media_type)(&mut raw).ok()?;
            let kind = IMFMediaType::from_raw(raw);
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            kind.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            reader.SetCurrentMediaType(stream, None, &kind)?;
            Ok(Self(reader))
        }
    }

    fn sample(&self) -> windows::core::Result<Option<(i64, IMFSample)>> {
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        for _ in 0..64 {
            let mut timestamp = 0;
            let mut flags = 0;
            let mut sample = None;
            unsafe {
                self.0.ReadSample(
                    stream,
                    0,
                    None,
                    Some(&mut flags),
                    Some(&mut timestamp),
                    Some(&mut sample),
                )?;
            }
            if let Some(sample) = sample {
                return Ok(Some((timestamp, sample)));
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                break;
            }
        }
        Ok(None)
    }

    fn frame(&self, sample: IMFSample) -> windows::core::Result<Frame> {
        unsafe {
            let media_type = self
                .0
                .GetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32)?;
            let size = media_type.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let width = (size >> 32) as usize;
            let height = (size & 0xffffffff) as usize;
            if width == 0 || height == 0 || width > 4096 || height > 4096 {
                return Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_INVALIDARG,
                ));
            }
            let row = width * 4;
            let buffer = sample.ConvertToContiguousBuffer()?;
            let mut bytes = null_mut();
            let mut length = 0;
            buffer.Lock(&mut bytes, None, Some(&mut length))?;
            let strip = media_type
                .GetUINT32(&MF_MT_DEFAULT_STRIDE)
                .unwrap_or((-(row as i32)) as u32) as i32;
            let stride = strip.unsigned_abs() as usize;
            let mut pixels = Vec::new();
            if stride >= row
                && stride
                    .checked_mul(height)
                    .is_some_and(|needed| needed <= length as usize)
                && !bytes.is_null()
            {
                for y in 0..height {
                    let line = if strip < 0 { height - 1 - y } else { y };
                    pixels.extend_from_slice(std::slice::from_raw_parts(
                        bytes.add(stride * line),
                        row,
                    ));
                }
            }
            buffer.Unlock()?;
            if pixels.is_empty() {
                return Err(windows::core::Error::from_hresult(
                    windows::Win32::Foundation::E_FAIL,
                ));
            }
            Ok(Frame {
                width: width as i32,
                height: height as i32,
                pixels,
            })
        }
    }
}

fn decode(
    path: &[u16],
    positions: Receiver<i64>,
    output: &SyncSender<Result<Frame, String>>,
) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(Some(null()), COINIT_MULTITHREADED).ok()?;
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    let _apartment = Apartment;
    let api = Api::get()?;
    unsafe {
        (api.startup)(MF_VERSION, 0).ok()?;
    }
    struct Foundation(Shutdown);
    impl Drop for Foundation {
        fn drop(&mut self) {
            let _ = unsafe { (self.0)() };
        }
    }
    let _foundation = Foundation(api.shutdown);
    let reader = unsafe { Reader::create(api, path)? };
    let mut last = None;
    while let Ok(target) = positions.recv() {
        let target = positions.try_iter().last().unwrap_or(target);
        if last.is_none_or(|pos| target + 330_000 < pos || target > pos + 10_000_000) {
            unsafe {
                reader
                    .0
                    .SetCurrentPosition(&GUID::zeroed(), &position_value(target))?;
            }
            last = None;
        }
        if last.is_some_and(|pos| pos >= target) {
            continue;
        }
        let mut candidate = None;
        while let Some((at, sample)) = reader.sample()? {
            candidate = Some(sample);
            last = Some(at);
            if at >= target {
                break;
            }
        }
        if let Some(sample) = candidate
            && output.send(Ok(reader.frame(sample)?)).is_err()
        {
            break;
        }
    }
    Ok(())
}
