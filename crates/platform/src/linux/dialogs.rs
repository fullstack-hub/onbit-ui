//! `GtkFileChooserNative` uses the desktop portal where one is configured.
//! Its response arrives on the main loop, so nothing blocks.
use super::*;
use crate::dialog::{self, Outcome};
use std::{
    cell::Cell,
    ffi::OsString,
    os::unix::ffi::{OsStrExt, OsStringExt},
};

const ACCEPT: i32 = -3; // GTK_RESPONSE_ACCEPT

#[repr(C)]
struct SList {
    data: *mut c_char,
    next: *mut SList,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_file_filter_new() -> Ptr;
    fn gtk_file_filter_set_name(filter: Ptr, name: Str);
    fn gtk_file_filter_add_pattern(filter: Ptr, pattern: Str);
    fn gtk_file_chooser_add_filter(chooser: Ptr, filter: Ptr);
    fn gtk_file_chooser_native_new(
        title: *const c_char,
        parent: Ptr,
        action: i32,
        accept: *const c_char,
        cancel: *const c_char,
    ) -> Ptr;
    fn gtk_native_dialog_set_modal(dialog: Ptr, modal: i32);
    fn gtk_native_dialog_show(dialog: Ptr);
    fn gtk_native_dialog_hide(dialog: Ptr);
    fn gtk_file_chooser_set_select_multiple(chooser: Ptr, multiple: i32);
    fn gtk_file_chooser_set_current_folder(chooser: Ptr, folder: *const c_char) -> i32;
    fn gtk_file_chooser_set_current_name(chooser: Ptr, name: *const c_char);
    fn gtk_file_chooser_set_do_overwrite_confirmation(chooser: Ptr, confirm: i32);
    fn gtk_file_chooser_get_filenames(chooser: Ptr) -> *mut SList;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_slist_free(list: *mut SList);
    fn g_free(memory: Ptr);
}

const PENDING: Field<Cell<usize>> = Field::new(|state| &state.chooser);

pub(super) unsafe fn schedule_open(id: WindowId) {
    g_timeout_add(0, open, id.0 as Ptr);
}

unsafe extern "C" fn open(data: Ptr) -> i32 {
    let id = WindowId(data as usize);
    in_window(id, || {
        let Some(request) = dialog::open() else {
            return 0;
        };
        let Some(window) =
            HOST.with(|slot| slot.try_borrow().ok()?.as_ref().map(|host| host.window))
        else {
            return 1;
        };
        let (files, folders, multiple) = request.kind.selects();
        // GTK has no chooser for files and folders together.
        let action = match request.kind {
            FileDialogKind::Save => 1,
            _ if folders && !files => 2,
            _ => 0,
        };
        let title = (!request.title.is_empty()).then(|| c(&request.title));
        let chooser = gtk_file_chooser_native_new(
            title.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
            window,
            action,
            std::ptr::null(),
            std::ptr::null(),
        );
        let types = request.file_types();
        if !types.is_empty() {
            let filter = gtk_file_filter_new();
            gtk_file_filter_set_name(filter, c(&format!("*.{}", types.join(", *."))).as_ptr());
            for ext in types {
                let mut pattern = String::from("*.");
                for ch in ext.chars() {
                    if ch.is_ascii_alphabetic() {
                        pattern.extend([
                            '[',
                            ch.to_ascii_lowercase(),
                            ch.to_ascii_uppercase(),
                            ']',
                        ]);
                    } else {
                        pattern.push(ch);
                    }
                }
                gtk_file_filter_add_pattern(filter, c(&pattern).as_ptr());
            }
            gtk_file_chooser_add_filter(chooser, filter);
        }
        gtk_file_chooser_set_select_multiple(chooser, i32::from(multiple));
        if let Some(directory) = &request.directory
            && let Ok(folder) = CString::new(directory.as_os_str().as_bytes())
        {
            gtk_file_chooser_set_current_folder(chooser, folder.as_ptr());
        }
        if request.kind == FileDialogKind::Save {
            gtk_file_chooser_set_do_overwrite_confirmation(chooser, 1);
            if !request.file_name.is_empty() {
                gtk_file_chooser_set_current_name(chooser, c(&request.file_name).as_ptr());
            }
        }
        PENDING.with(|pending| pending.set(chooser as usize));
        g_signal_connect_data(
            chooser,
            c"response".as_ptr(),
            responded as *const c_void,
            id.0 as Ptr,
            null_mut(),
            0,
        );
        gtk_native_dialog_set_modal(chooser, 1);
        gtk_native_dialog_show(chooser);
        0
    })
    .unwrap_or(0)
}

unsafe fn selection(chooser: Ptr) -> Outcome {
    let list = gtk_file_chooser_get_filenames(chooser);
    let mut paths = Vec::new();
    let mut node = list;
    while !node.is_null() {
        let name = (*node).data;
        if !name.is_null() {
            let bytes = CStr::from_ptr(name).to_bytes().to_vec();
            paths.push(OsString::from_vec(bytes).into());
            g_free(name.cast());
        }
        node = (*node).next;
    }
    g_slist_free(list);
    if paths.is_empty() {
        Err("파일 경로를 가져올 수 없습니다.".into())
    } else {
        Ok(Some(paths))
    }
}

unsafe extern "C" fn responded(chooser: Ptr, response: i32, data: Ptr) {
    let id = WindowId(data as usize);
    in_window(id, || {
        if PENDING.with(|pending| pending.replace(0)) != chooser as usize {
            return;
        }
        let outcome = if response == ACCEPT {
            selection(chooser)
        } else {
            Ok(None)
        };
        g_object_unref(chooser);
        // The model may be busy under a nested loop, so deliver on a later turn.
        let work = Box::new((id, outcome));
        g_timeout_add(0, finish, Box::into_raw(work).cast());
    });
}

unsafe extern "C" fn finish(data: Ptr) -> i32 {
    let id = (*data.cast::<(WindowId, Outcome)>()).0;
    let done = in_window(id, || {
        HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                return false;
            };
            let (_, outcome) = *Box::from_raw(data.cast::<(WindowId, Outcome)>());
            if let Some(host) = slot.as_mut() {
                host.commit_fields();
                if dialog::finish(&mut *host.model, outcome) {
                    host.render();
                }
            }
            true
        })
    });
    match done {
        Some(false) => 1,
        Some(true) => 0,
        None => {
            drop(Box::from_raw(data.cast::<(WindowId, Outcome)>()));
            0
        }
    }
}

/// While the window closes.
pub(super) unsafe fn close() {
    dialog::close();
    let chooser = PENDING.with(|pending| pending.replace(0)) as Ptr;
    if !chooser.is_null() {
        gtk_native_dialog_hide(chooser);
        g_object_unref(chooser);
    }
}
