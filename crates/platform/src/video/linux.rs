#![allow(unsafe_op_in_unsafe_fn)]
use super::Position;
use std::{
    cell::Cell,
    ffi::{CStr, CString, c_char, c_void},
    os::unix::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
    sync::OnceLock,
    time::Duration,
};

type Ptr = *mut c_void;
type Str = *const c_char;
const NULL_STATE: i32 = 1;
const PAUSED: i32 = 3;
const PLAYING: i32 = 4;
const TIME: i32 = 3;
const EOS: u32 = 1;
const ERROR: u32 = 2;

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(path: Str, flags: i32) -> Ptr;
    fn dlsym(handle: Ptr, symbol: Str) -> Ptr;
}

struct Gst {
    init: unsafe extern "C" fn(Ptr, Ptr, Ptr) -> i32,
    create: unsafe extern "C" fn(Str, Str) -> Ptr,
    state: unsafe extern "C" fn(Ptr, i32) -> i32,
    get_state: unsafe extern "C" fn(Ptr, *mut i32, *mut i32, u64) -> i32,
    seek: unsafe extern "C" fn(Ptr, i32, u32, i64) -> i32,
    position: unsafe extern "C" fn(Ptr, i32, *mut i64) -> i32,
    duration: unsafe extern "C" fn(Ptr, i32, *mut i64) -> i32,
    bus: unsafe extern "C" fn(Ptr) -> Ptr,
    pop: unsafe extern "C" fn(Ptr, u32) -> Ptr,
    unref_message: unsafe extern "C" fn(Ptr),
    parse_error: unsafe extern "C" fn(Ptr, *mut *mut GError, *mut *mut c_char),
}

impl Gst {
    fn get() -> Result<&'static Self, String> {
        static LIBRARY: OnceLock<Result<Gst, String>> = OnceLock::new();
        LIBRARY
            .get_or_init(Self::load)
            .as_ref()
            .map_err(Clone::clone)
    }

    fn load() -> Result<Self, String> {
        unsafe {
            // Playback is an optional system feature. A desktop with no
            // GStreamer installation can still start and use the other controls.
            let lib = dlopen(c"libgstreamer-1.0.so.0".as_ptr(), 2);
            if lib.is_null() {
                return Err("GStreamer 영상 재생 라이브러리가 없습니다.".into());
            }
            macro_rules! symbol {
                ($name:literal) => {{
                    let name = concat!($name, "\0");
                    let f = dlsym(lib, name.as_ptr().cast());
                    if f.is_null() {
                        return Err("GStreamer 영상 재생 API를 불러올 수 없습니다.".into());
                    }
                    // Each destination is derived from the typed Gst field
                    // initialized at the invocation, matching the system ABI.
                    #[allow(clippy::missing_transmute_annotations)]
                    let function = std::mem::transmute::<Ptr, _>(f);
                    function
                }};
            }
            let api = Self {
                init: symbol!("gst_init_check"),
                create: symbol!("gst_element_factory_make"),
                state: symbol!("gst_element_set_state"),
                get_state: symbol!("gst_element_get_state"),
                seek: symbol!("gst_element_seek_simple"),
                position: symbol!("gst_element_query_position"),
                duration: symbol!("gst_element_query_duration"),
                bus: symbol!("gst_element_get_bus"),
                pop: symbol!("gst_bus_pop_filtered"),
                unref_message: symbol!("gst_mini_object_unref"),
                parse_error: symbol!("gst_message_parse_error"),
            };
            if (api.init)(null_mut(), null_mut(), null_mut()) == 0 {
                return Err("GStreamer 영상 재생을 초기화할 수 없습니다.".into());
            }
            Ok(api)
        }
    }
}

#[repr(C)]
struct GError {
    domain: u32,
    code: i32,
    message: Str,
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_ref_sink(ptr: Ptr) -> Ptr;
    fn g_object_unref(ptr: Ptr);
    fn g_object_set(ptr: Ptr, property: Str, ...);
    fn g_object_get(ptr: Ptr, property: Str, ...);
    fn g_signal_connect_data(
        instance: Ptr,
        name: Str,
        handler: *const c_void,
        data: Ptr,
        destroy: Ptr,
        flags: u32,
    ) -> std::ffi::c_ulong;
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_filename_to_uri(filename: Str, hostname: Str, error: Ptr) -> *mut c_char;
    fn g_free(ptr: Ptr);
    fn g_error_free(error: *mut GError);
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_window_new(kind: i32) -> Ptr;
    fn gtk_window_set_default_size(window: Ptr, width: i32, height: i32);
    fn gtk_window_set_title(window: Ptr, title: Str);
    fn gtk_container_add(container: Ptr, widget: Ptr);
    fn gtk_widget_show_all(widget: Ptr);
    fn gtk_widget_get_visible(widget: Ptr) -> i32;
    fn gtk_widget_destroy(widget: Ptr);
}

pub(super) struct Player {
    gst: &'static Gst,
    playback: Ptr,
    window: Ptr,
    bus: Ptr,
    last_error: std::cell::RefCell<Option<String>>,
    reached_end: Cell<bool>,
}

impl Player {
    pub(super) fn open(path: &Path) -> Result<Self, String> {
        let gst = Gst::get()?;
        let name =
            CString::new(path.as_os_str().as_bytes()).map_err(|_| "영상 경로를 확인하십시오.")?;
        unsafe {
            let playback = (gst.create)(c"playbin".as_ptr(), null());
            if playback.is_null() {
                return Err("GStreamer에 playbin 플러그인이 없습니다.".into());
            }
            g_object_ref_sink(playback);
            let window = g_object_ref_sink(gtk_window_new(0));
            let player = Self {
                gst,
                playback,
                window,
                bus: (gst.bus)(playback),
                last_error: Default::default(),
                reached_end: Cell::new(false),
            };

            let uri = g_filename_to_uri(name.as_ptr(), null(), null_mut());
            if uri.is_null() {
                return Err("영상 파일 URI를 만들 수 없습니다.".into());
            }
            g_object_set(playback, c"uri".as_ptr(), uri, null::<c_char>());
            g_free(uri.cast());
            let sink = (gst.create)(c"gtksink".as_ptr(), null());
            if sink.is_null() {
                return Err("GStreamer에 GTK 영상 출력 플러그인(gtksink)이 없습니다.".into());
            }
            g_object_ref_sink(sink);
            let mut widget: Ptr = null_mut();
            g_object_get(sink, c"widget".as_ptr(), &mut widget, null::<c_char>());
            if !widget.is_null() {
                g_object_set(playback, c"video-sink".as_ptr(), sink, null::<c_char>());
                gtk_container_add(window, widget);
                g_object_unref(widget);
            }
            g_object_unref(sink);
            if widget.is_null() {
                return Err("GTK 영상 출력을 초기화할 수 없습니다.".into());
            }
            gtk_window_set_default_size(window, 640, 360);
            gtk_window_set_title(window, c"영상 재생".as_ptr());
            g_signal_connect_data(
                window,
                c"destroy".as_ptr(),
                closed as *const c_void,
                playback,
                null_mut(),
                0,
            );
            gtk_widget_show_all(window);
            player.play()?;
            Ok(player)
        }
    }

    pub(super) fn is_open(&self) -> bool {
        unsafe { gtk_widget_get_visible(self.window) != 0 }
    }

    pub(super) fn play(&self) -> Result<(), String> {
        if self.reached_end.get() {
            self.seek(Duration::ZERO)?;
        }
        self.set_state(PLAYING)
    }

    pub(super) fn pause(&self) -> Result<(), String> {
        self.set_state(PAUSED)
    }

    pub(super) fn seek(&self, elapsed: Duration) -> Result<(), String> {
        let nanos = elapsed.as_nanos().min(i64::MAX as u128) as i64;
        // Flush old frames and seek to the requested timestamp.
        if unsafe { (self.gst.seek)(self.playback, TIME, 3, nanos) } == 0 {
            return Err("현재 영상 위치를 변경할 수 없습니다.".into());
        }
        self.reached_end.set(false);
        Ok(())
    }

    pub(super) fn set_muted(&self, muted: bool) -> Result<(), String> {
        unsafe {
            g_object_set(
                self.playback,
                c"mute".as_ptr(),
                i32::from(muted),
                null::<c_char>(),
            );
        }
        Ok(())
    }

    pub(super) fn position(&self) -> Result<Option<Position>, String> {
        unsafe {
            // gst_bus_pop_filtered discards unmatched messages, so include both
            // terminal message types in every pop.
            loop {
                let message = (self.gst.pop)(self.bus, EOS | ERROR);
                if message.is_null() {
                    break;
                }
                // GstMessage starts with a GstMiniObject, whose ABI is stable.
                // Parse the public message type through the exported message
                // structure's GStreamer type tag rather than parsing EOS as an error.
                let kind = (*(message.cast::<GstMessageHeader>())).kind;
                if kind == ERROR {
                    let mut error = null_mut();
                    (self.gst.parse_error)(message, &mut error, null_mut());
                    if !error.is_null() {
                        let text = CStr::from_ptr((*error).message).to_string_lossy();
                        *self.last_error.borrow_mut() =
                            Some(format!("영상을 재생할 수 없습니다. {text}"));
                        g_error_free(error);
                    }
                } else if kind == EOS {
                    self.reached_end.set(true);
                }
                (self.gst.unref_message)(message);
            }
            if let Some(error) = self.last_error.borrow().as_ref() {
                return Err(error.clone());
            }
            let mut duration = 0;
            if (self.gst.duration)(self.playback, TIME, &mut duration) == 0 || duration <= 0 {
                return Ok(None);
            }
            let mut position = 0;
            (self.gst.position)(self.playback, TIME, &mut position);
            let mut state = 0;
            (self.gst.get_state)(self.playback, &mut state, null_mut(), 0);
            Ok(Some(Position {
                elapsed: Duration::from_nanos(position.max(0) as u64),
                duration: Duration::from_nanos(duration as u64),
                playing: state == PLAYING && !self.reached_end.get(),
            }))
        }
    }

    fn set_state(&self, state: i32) -> Result<(), String> {
        if unsafe { (self.gst.state)(self.playback, state) } == 0 {
            return Err("영상 재생 상태를 변경할 수 없습니다.".into());
        }
        Ok(())
    }
}

// Subset of gstreamer-1.0/gst/{gstminiobject,gstmessage}.h up to GstMessage.type.
#[repr(C)]
struct GstMessageHeader {
    gtype: usize,
    refcount: i32,
    lockstate: i32,
    flags: u32,
    copy: Ptr,
    dispose: Ptr,
    free: Ptr,
    priv_uint: u32,
    priv_pointer: Ptr,
    kind: u32,
}

extern "C" fn closed(_window: Ptr, playback: Ptr) {
    if let Ok(gst) = Gst::get() {
        unsafe {
            (gst.state)(playback, NULL_STATE);
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        unsafe {
            (self.gst.state)(self.playback, NULL_STATE);
            gtk_widget_destroy(self.window);
            g_object_unref(self.window);
            g_object_unref(self.bus);
            g_object_unref(self.playback);
        }
    }
}
