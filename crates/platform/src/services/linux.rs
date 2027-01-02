#![allow(unsafe_op_in_unsafe_fn)]

use onbit_core::media::Raster;
use std::ffi::{CStr, CString, c_char, c_void};
use std::{cell::Cell, ptr};

type Ptr = *mut c_void;

pub(super) unsafe fn focused_control(window: usize) -> Option<usize> {
    let focus = gtk_window_get_focus(window as Ptr);
    (!focus.is_null() && gtk_widget_has_focus(focus) != 0 && gtk_widget_is_sensitive(focus) != 0)
        .then_some(focus as usize)
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_widget_has_focus(widget: Ptr) -> i32;
    fn gtk_widget_is_sensitive(widget: Ptr) -> i32;
    fn gtk_clipboard_get(selection: Ptr) -> Ptr;
    #[cfg(feature = "diagnostics")]
    fn gtk_clipboard_wait_for_targets(
        clipboard: Ptr,
        targets: *mut *mut Ptr,
        count: *mut i32,
    ) -> i32;
    #[cfg(feature = "diagnostics")]
    fn gtk_clipboard_clear(clipboard: Ptr);
    fn gtk_clipboard_set_text(clipboard: Ptr, text: *const c_char, length: i32);
    fn gtk_clipboard_wait_for_text(clipboard: Ptr) -> *mut c_char;
    fn gtk_clipboard_set_image(clipboard: Ptr, pixbuf: Ptr);
    fn gtk_clipboard_wait_for_image(clipboard: Ptr) -> Ptr;
    fn gtk_menu_new() -> Ptr;
    fn gtk_menu_item_new_with_label(label: *const c_char) -> Ptr;
    fn gtk_menu_shell_append(menu: Ptr, item: Ptr);
    fn gtk_menu_popup_at_pointer(menu: Ptr, trigger_event: Ptr);
    fn gtk_menu_popdown(menu: Ptr);
    fn gtk_widget_show_all(widget: Ptr);
    fn gtk_widget_destroy(widget: Ptr);
    fn gtk_widget_get_mapped(widget: Ptr) -> i32;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_atom_intern(name: *const c_char, only_if_exists: i32) -> Ptr;
    fn gdk_event_free(event: Ptr);
    fn gdk_display_get_default() -> Ptr;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_free(memory: Ptr);
    fn g_bytes_new(data: *const c_void, size: usize) -> Ptr;
    fn g_bytes_unref(bytes: Ptr);
    fn g_main_loop_new(context: Ptr, running: i32) -> Ptr;
    fn g_main_loop_run(main_loop: Ptr);
    fn g_main_loop_quit(main_loop: Ptr);
    fn g_main_loop_unref(main_loop: Ptr);
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_connect_data(
        object: Ptr,
        signal: *const c_char,
        callback: *const c_void,
        data: Ptr,
        destroy: Ptr,
        flags: u32,
    ) -> std::ffi::c_ulong;
    fn g_signal_handler_disconnect(instance: Ptr, handler: std::ffi::c_ulong);
    fn g_signal_handler_is_connected(instance: Ptr, handler: std::ffi::c_ulong) -> i32;
    fn g_object_ref_sink(object: Ptr) -> Ptr;
    fn g_object_unref(object: Ptr);
}

unsafe fn clipboard() -> Result<Ptr, String> {
    if gdk_display_get_default().is_null() {
        return Err("GTK 화면에 연결할 수 없습니다.".into());
    }
    let clipboard = gtk_clipboard_get(gdk_atom_intern(c"CLIPBOARD".as_ptr(), 0));
    if clipboard.is_null() {
        Err("클립보드를 열 수 없습니다.".into())
    } else {
        Ok(clipboard)
    }
}

pub(super) fn copy_text(text: &str) -> Result<(), String> {
    let length = i32::try_from(text.len())
        .map_err(|_| "클립보드에 넣을 텍스트가 너무 깁니다.".to_owned())?;
    unsafe {
        gtk_clipboard_set_text(clipboard()?, text.as_ptr().cast(), length);
    }
    Ok(())
}

pub(super) fn paste_text() -> Result<String, String> {
    unsafe {
        let text = gtk_clipboard_wait_for_text(clipboard()?);
        if text.is_null() {
            return Err("클립보드에 텍스트가 없습니다.".into());
        }
        let copied = CStr::from_ptr(text).to_string_lossy().into_owned();
        g_free(text.cast());
        Ok(copied)
    }
}

thread_local! {
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
}

struct MenuResult {
    main_loop: Ptr,
    selected: Cell<Option<usize>>,
    done: Cell<bool>,
}

struct MenuChoice<'a> {
    result: &'a MenuResult,
    index: usize,
}

unsafe extern "C" fn selected(_item: Ptr, data: Ptr) {
    let choice = &*data.cast::<MenuChoice<'_>>();
    choice.result.selected.set(Some(choice.index));
    choice.result.done.set(true);
    g_main_loop_quit(choice.result.main_loop);
}

unsafe extern "C" fn dismissed(_menu: Ptr, data: Ptr) {
    let result = &*data.cast::<MenuResult>();
    result.done.set(true);
    g_main_loop_quit(result.main_loop);
}

#[link(name = "gdk_pixbuf-2.0")]
unsafe extern "C" {
    fn gdk_pixbuf_new_from_bytes(
        bytes: Ptr,
        colorspace: i32,
        has_alpha: i32,
        bits: i32,
        width: i32,
        height: i32,
        rowstride: i32,
    ) -> Ptr;
    fn gdk_pixbuf_get_width(pixbuf: Ptr) -> i32;
    fn gdk_pixbuf_get_height(pixbuf: Ptr) -> i32;
    fn gdk_pixbuf_get_rowstride(pixbuf: Ptr) -> i32;
    fn gdk_pixbuf_get_n_channels(pixbuf: Ptr) -> i32;
    fn gdk_pixbuf_get_bits_per_sample(pixbuf: Ptr) -> i32;
    fn gdk_pixbuf_read_pixels(pixbuf: Ptr) -> *const u8;
}

pub(super) fn copy_image(image: &Raster) -> Result<(), String> {
    let (width, height) = image.dimensions();
    let (width, height) = (width as i32, height as i32);
    unsafe {
        let clipboard = clipboard()?;
        let data = image.rgba();
        let bytes = g_bytes_new(data.as_ptr().cast(), data.len());
        let pixbuf = gdk_pixbuf_new_from_bytes(bytes, 0, 1, 8, width, height, width * 4);
        g_bytes_unref(bytes);
        if pixbuf.is_null() {
            return Err("클립보드에 그림을 쓸 수 없습니다.".into());
        }
        gtk_clipboard_set_image(clipboard, pixbuf);
        g_object_unref(pixbuf);
    }
    Ok(())
}

pub(super) fn paste_image() -> Result<Raster, String> {
    unsafe {
        let pixbuf = gtk_clipboard_wait_for_image(clipboard()?);
        if pixbuf.is_null() {
            return Err("클립보드에 그림이 없습니다.".into());
        }
        let read = (|| {
            let width = usize::try_from(gdk_pixbuf_get_width(pixbuf)).ok()?;
            let height = usize::try_from(gdk_pixbuf_get_height(pixbuf)).ok()?;
            let stride = usize::try_from(gdk_pixbuf_get_rowstride(pixbuf)).ok()?;
            let channels = usize::try_from(gdk_pixbuf_get_n_channels(pixbuf)).ok()?;
            let pixels = gdk_pixbuf_read_pixels(pixbuf);
            if gdk_pixbuf_get_bits_per_sample(pixbuf) != 8
                || !(3..=4).contains(&channels)
                || width == 0
                || height == 0
                || width > 8192
                || height > 8192
                || width * height > 8192 * 4320
                || pixels.is_null()
            {
                return None;
            }
            let mut rgba = Vec::with_capacity(width * height * 4);
            for y in 0..height {
                // The last row may end without the stride's padding.
                let row = std::slice::from_raw_parts(pixels.add(y * stride), width * channels);
                for pixel in row.chunks_exact(channels) {
                    rgba.extend_from_slice(&pixel[..3]);
                    rgba.push(pixel.get(3).copied().unwrap_or(255));
                }
            }
            Raster::from_rgba(width, height, rgba).ok()
        })();
        g_object_unref(pixbuf);
        read.ok_or_else(|| "클립보드의 그림을 읽을 수 없습니다.".into())
    }
}

pub(super) fn popup_menu(labels: &[&str]) -> Option<usize> {
    if MENU_OPEN.replace(true) {
        return None;
    }
    let answer = unsafe { show_menu(labels) };
    MENU_OPEN.set(false);
    answer
}

unsafe fn show_menu(labels: &[&str]) -> Option<usize> {
    // A synthetic action with no GTK event cannot position a pointer menu.
    let trigger = crate::linux::trigger_event();
    if trigger.is_null() {
        return None;
    }
    let menu = g_object_ref_sink(gtk_menu_new());
    crate::linux::dress_menu(menu);
    let main_loop = g_main_loop_new(ptr::null_mut(), 0);
    let result = MenuResult {
        main_loop,
        selected: Cell::new(None),
        done: Cell::new(false),
    };
    let choices: Vec<_> = (0..labels.len())
        .map(|index| MenuChoice {
            result: &result,
            index,
        })
        .collect();
    let mut connections = Vec::with_capacity(labels.len() + 2);
    for (label, choice) in labels.iter().zip(&choices) {
        let title = CString::new(*label).expect("menu labels were validated");
        let item = g_object_ref_sink(gtk_menu_item_new_with_label(title.as_ptr()));
        let handler = g_signal_connect_data(
            item,
            c"activate".as_ptr(),
            selected as *const c_void,
            ptr::from_ref(choice).cast_mut().cast(),
            ptr::null_mut(),
            0,
        );
        gtk_menu_shell_append(menu, item);
        connections.push((item, handler));
    }
    for signal in [c"deactivate", c"destroy"] {
        let handler = g_signal_connect_data(
            menu,
            signal.as_ptr(),
            dismissed as *const c_void,
            ptr::from_ref(&result).cast_mut().cast(),
            ptr::null_mut(),
            0,
        );
        connections.push((menu, handler));
    }
    gtk_widget_show_all(menu);
    gtk_menu_popup_at_pointer(menu, trigger);
    gdk_event_free(trigger);
    if !result.done.get() && gtk_widget_get_mapped(menu) != 0 {
        g_main_loop_run(main_loop);
    }
    // Disconnect callbacks borrowing stack data before the loop and menu go away.
    for (object, handler) in connections {
        if g_signal_handler_is_connected(object, handler) != 0 {
            g_signal_handler_disconnect(object, handler);
        }
        if object != menu {
            g_object_unref(object);
        }
    }
    gtk_menu_popdown(menu);
    gtk_widget_destroy(menu);
    g_object_unref(menu);
    g_main_loop_unref(main_loop);
    result.selected.get()
}

#[repr(C)]
struct List {
    data: Ptr,
    next: *mut List,
    previous: *mut List,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_window_list_toplevels() -> *mut List;
    fn gtk_window_is_active(window: Ptr) -> i32;
    fn gtk_widget_get_accessible(widget: Ptr) -> Ptr;
}

#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_object_get_type() -> usize;
}

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_lookup(name: *const c_char, object_type: usize) -> u32;
    fn g_signal_emit_by_name(object: Ptr, detailed_signal: *const c_char, ...);
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_list_free(list: *mut List);
}

pub(super) fn announce(text: &str) -> Result<(), String> {
    let message = CString::new(text).expect("announcement was validated");
    unsafe {
        if gdk_display_get_default().is_null() {
            return Err("GTK 화면에 연결할 수 없습니다.".into());
        }
        if g_signal_lookup(c"announcement".as_ptr(), atk_object_get_type()) == 0 {
            return Err("현재 ATK 버전은 접근성 알림을 지원하지 않습니다.".into());
        }
        let windows = gtk_window_list_toplevels();
        let mut item = windows;
        let mut active = ptr::null_mut();
        let mut mapped = ptr::null_mut();
        let mut visible = 0;
        while let Some(entry) = item.as_ref() {
            if gtk_window_is_active(entry.data) != 0 {
                active = entry.data;
                break;
            }
            if gtk_widget_get_mapped(entry.data) != 0 {
                mapped = entry.data;
                visible += 1;
            }
            item = entry.next;
        }
        g_list_free(windows);
        // Some compositors deny keyboard focus to programmatically opened windows.
        if active.is_null() && visible == 1 {
            active = mapped;
        }
        if active.is_null() {
            return Err("활성 GTK 창이 없습니다.".into());
        }
        let accessible = gtk_widget_get_accessible(active);
        if accessible.is_null() {
            return Err("GTK 창의 접근성 객체를 찾을 수 없습니다.".into());
        }
        g_signal_emit_by_name(accessible, c"announcement".as_ptr(), message.as_ptr());
    }
    Ok(())
}

pub(super) fn pick_file() -> Result<Option<std::path::PathBuf>, String> {
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn gtk_file_chooser_native_new(
            title: *const c_char,
            parent: Ptr,
            action: i32,
            accept: *const c_char,
            cancel: *const c_char,
        ) -> Ptr;
        fn gtk_native_dialog_run(dialog: Ptr) -> i32;
        fn gtk_file_chooser_get_filename(chooser: Ptr) -> *mut c_char;
    }
    unsafe {
        let dialog = gtk_file_chooser_native_new(
            // No title keeps the system's own, in the user's language.
            ptr::null(),
            ptr::null_mut(),
            0,
            ptr::null(),
            ptr::null(),
        );
        if dialog.is_null() {
            return Err("파일 선택 창을 열 수 없습니다.".into());
        }
        let accepted = gtk_native_dialog_run(dialog) == -3;
        let path = if accepted {
            gtk_file_chooser_get_filename(dialog)
        } else {
            ptr::null_mut()
        };
        g_object_unref(dialog);
        if !accepted {
            return Ok(None);
        }
        if path.is_null() {
            return Err("로컬 파일을 선택하십시오.".into());
        }
        let result = std::ffi::OsStr::from_bytes(CStr::from_ptr(path).to_bytes()).to_owned();
        g_free(path.cast());
        Ok(Some(result.into()))
    }
}

#[cfg(feature = "diagnostics")]
pub(super) fn check_clipboard() -> Result<(), String> {
    unsafe {
        let board = clipboard()?;
        let mut targets = ptr::null_mut();
        let mut count = 0;
        gtk_clipboard_wait_for_targets(board, &mut targets, &mut count);
        g_free(targets.cast());
        if count > 0 {
            return Err("비어 있는 테스트 클립보드가 필요합니다.".into());
        }
        let sample = "Onbit 한글 19";
        copy_text(sample)?;
        let result = paste_text();
        gtk_clipboard_clear(board);
        if result? == sample {
            Ok(())
        } else {
            Err("클립보드 값 불일치".into())
        }
    }
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_message_dialog_new(
        parent: Ptr,
        flags: i32,
        kind: i32,
        buttons: i32,
        format: *const c_char,
        ...
    ) -> Ptr;
    fn gtk_dialog_add_button(dialog: Ptr, label: *const c_char, response: i32) -> Ptr;
    fn gtk_dialog_set_default_response(dialog: Ptr, response: i32);
    fn gtk_dialog_run(dialog: Ptr) -> i32;
    fn gtk_window_set_title(window: Ptr, title: *const c_char);
}
pub(super) fn confirm(
    title: &str,
    message: &str,
    accept: &str,
    cancel: &str,
) -> Result<bool, String> {
    let title = CString::new(title).map_err(|e| e.to_string())?;
    let message = CString::new(message).map_err(|e| e.to_string())?;
    let accept = CString::new(accept).map_err(|e| e.to_string())?;
    let cancel = CString::new(cancel).map_err(|e| e.to_string())?;
    unsafe {
        let windows = gtk_window_list_toplevels();
        let mut item = windows;
        let mut parent = ptr::null_mut();
        let mut mapped = ptr::null_mut();
        let mut visible = 0;
        while let Some(entry) = item.as_ref() {
            if gtk_window_is_active(entry.data) != 0 {
                parent = entry.data;
                break;
            }
            if gtk_widget_get_mapped(entry.data) != 0 {
                mapped = entry.data;
                visible += 1;
            }
            item = entry.next;
        }
        g_list_free(windows);
        if parent.is_null() && visible == 1 {
            parent = mapped;
        }
        if parent.is_null() {
            return Err("No active GTK window".into());
        }
        let dialog = gtk_message_dialog_new(parent, 1, 1, 0, c"%s".as_ptr(), message.as_ptr());
        if dialog.is_null() {
            return Err("Unable to open dialog".into());
        }
        gtk_window_set_title(dialog, title.as_ptr());
        gtk_dialog_add_button(dialog, cancel.as_ptr(), -6);
        gtk_dialog_add_button(dialog, accept.as_ptr(), -5);
        gtk_dialog_set_default_response(dialog, -6);
        let response = gtk_dialog_run(dialog);
        gtk_widget_destroy(dialog);
        Ok(response == -5)
    }
}
