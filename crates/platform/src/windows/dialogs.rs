//! File dialogs run on their own thread, so the window thread keeps its loop.
//! The result returns to the window thread as a posted message.
use super::*;
use crate::dialog::{self, Outcome};
use std::{
    cell::RefCell,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};
use windows::Win32::{
    Foundation::HWND as ComHwnd,
    System::Com::{CoTaskMemFree, IBindCtx},
    UI::Shell::{
        FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
        IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName,
        SIGDN_FILESYSPATH,
    },
};
use windows_core::{Interface, PCWSTR};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

pub(super) const RESULT: u32 = WM_APP + 34;
const OPEN: u32 = WM_APP + 35;
const RETRY: usize = 0x4e43;
const CANCELLED: i32 = 0x8007_04c7_u32 as i32; // HRESULT of ERROR_CANCELLED

#[derive(Default)]
pub(super) struct Shared {
    thread: AtomicU32,
    closed: AtomicBool,
    outcome: Mutex<Option<Outcome>>,
}

const PENDING: Field<RefCell<Option<Arc<Shared>>>> = Field::new(|state| &state.panel);

pub(super) unsafe fn schedule_open(hwnd: HWND) {
    PostMessageW(hwnd, OPEN, 0, 0);
}

/// Handles this module's messages for the current window.
pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM) -> Option<LRESULT> {
    match msg {
        OPEN => open(hwnd),
        RESULT => finish(hwnd),
        WM_TIMER if wp == RETRY => {
            KillTimer(hwnd, RETRY);
            finish(hwnd);
        }
        _ => return None,
    }
    Some(0)
}

unsafe fn open(hwnd: HWND) {
    let Some(request) = dialog::open() else {
        return;
    };
    let shared = Arc::new(Shared::default());
    PENDING.with(|pending| *pending.borrow_mut() = Some(shared.clone()));
    let owner = hwnd as usize;
    let spawned = std::thread::Builder::new()
        .name("file dialog".into())
        .spawn(move || unsafe {
            shared.thread.store(GetCurrentThreadId(), Ordering::SeqCst);
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let outcome = show(owner as HWND, &request, &shared);
            if com {
                CoUninitialize();
            }
            *shared.outcome.lock().unwrap_or_else(|e| e.into_inner()) = Some(outcome);
            if !shared.closed.load(Ordering::SeqCst) {
                PostMessageW(owner as HWND, RESULT, 0, 0);
            }
        });
    if let Err(error) = spawned {
        PENDING.with(|pending| pending.borrow_mut().take());
        deliver(hwnd, Err(error.to_string()));
    }
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

unsafe fn show(owner: HWND, request: &FileDialog, shared: &Shared) -> Outcome {
    let failure = |error: windows_core::Error| format!("파일 창을 열 수 없습니다. {error}");
    let save = request.kind == FileDialogKind::Save;
    let dialog: IFileDialog = if save {
        CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)
            .and_then(|dialog| dialog.cast())
            .map_err(failure)?
    } else {
        CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .and_then(|dialog| dialog.cast())
            .map_err(failure)?
    };
    let mut options = dialog.GetOptions().map_err(failure)? | FOS_FORCEFILESYSTEM;
    // There is no dialog for files and folders together: it takes files.
    let (files, folders, multiple) = request.kind.selects();
    if multiple {
        options |= FOS_ALLOWMULTISELECT;
    }
    if folders && !files {
        options |= FOS_PICKFOLDERS;
    }
    let types = request.file_types();
    if types.iter().any(|ext| ext.eq_ignore_ascii_case("lnk")) {
        options |= windows::Win32::UI::Shell::FOS_NODEREFERENCELINKS;
    }
    if let Some(first) = types.first() {
        use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
        let pattern = wide(&format!("*.{}", types.join(";*.")));
        let spec = PCWSTR(pattern.as_ptr());
        dialog
            .SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: spec,
                pszSpec: spec,
            }])
            .map_err(failure)?;
        if save {
            dialog
                .SetDefaultExtension(PCWSTR(wide(first).as_ptr()))
                .map_err(failure)?;
        }
    }
    dialog.SetOptions(options).map_err(failure)?;
    if !request.title.is_empty() {
        let title = wide(&request.title);
        dialog.SetTitle(PCWSTR(title.as_ptr())).map_err(failure)?;
    }
    if save && !request.file_name.is_empty() {
        let name = wide(&request.file_name);
        dialog.SetFileName(PCWSTR(name.as_ptr())).map_err(failure)?;
    }
    if let Some(directory) = &request.directory {
        let path = wide_path(directory);
        // A missing folder leaves the system's choice.
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
            PCWSTR(path.as_ptr()),
            None::<&IBindCtx>,
        ) {
            let _ = dialog.SetFolder(&item);
        }
    }
    if shared.closed.load(Ordering::SeqCst) {
        return Ok(None);
    }
    if let Err(error) = dialog.Show(Some(ComHwnd(owner))) {
        return if error.code().0 == CANCELLED {
            Ok(None)
        } else {
            Err(failure(error))
        };
    }
    let path = |item: IShellItem| -> Result<PathBuf, String> {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(failure)?;
        let path = std::ffi::OsString::from_wide(name.as_wide()).into();
        CoTaskMemFree(Some(name.0.cast()));
        Ok(path)
    };
    if save {
        return Ok(Some(vec![path(dialog.GetResult().map_err(failure)?)?]));
    }
    let items = dialog
        .cast::<IFileOpenDialog>()
        .and_then(|dialog| dialog.GetResults())
        .map_err(failure)?;
    let count = items.GetCount().map_err(failure)?;
    (0..count)
        .map(|index| path(items.GetItemAt(index).map_err(failure)?))
        .collect::<Result<_, _>>()
        .map(Some)
}

unsafe fn finish(hwnd: HWND) {
    let ready = PENDING.with(|pending| {
        pending.borrow().as_ref().is_some_and(|shared| {
            shared
                .outcome
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some()
        })
    });
    if !ready {
        return;
    }
    // A modal loop can dispatch this while an action is running.
    if HOST.with(|slot| slot.try_borrow_mut().is_err()) {
        SetTimer(hwnd, RETRY, 16, None);
        return;
    }
    let outcome = PENDING.with(|pending| {
        pending
            .borrow_mut()
            .take()?
            .outcome
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    });
    if let Some(outcome) = outcome {
        deliver(hwnd, outcome);
    }
}

unsafe fn deliver(hwnd: HWND, outcome: Outcome) {
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
            && dialog::finish(&mut **host.app.get_mut(), outcome)
        {
            host.render(hwnd);
        }
    });
}

/// While the window closes. Another thread's window cannot be destroyed, so
/// ask it to close.
pub(super) unsafe fn close() {
    dialog::close();
    let Some(shared) = PENDING.with(|pending| pending.borrow_mut().take()) else {
        return;
    };
    shared.closed.store(true, Ordering::SeqCst);
    let thread = shared.thread.load(Ordering::SeqCst);
    if thread != 0 {
        EnumThreadWindows(thread, Some(close_window), 0);
    }
}

unsafe extern "system" fn close_window(hwnd: HWND, _: LPARAM) -> i32 {
    PostMessageW(hwnd, WM_CLOSE, 0, 0);
    1
}
