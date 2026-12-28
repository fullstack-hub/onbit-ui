//! Open and save panels as sheets. Their completion handlers run on the main
//! thread without a nested event loop.
use super::*;
use crate::dialog::{self, Outcome};
use objc2::encode::{Encode, Encoding};
use std::{collections::HashMap, ffi::c_void, path::PathBuf};

thread_local! {
    static PANELS: RefCell<HashMap<usize, Retained<Obj>>> = RefCell::default();
}

// The completion handler is a block that captures only the window ID, so
// AppKit can copy it without helpers.
#[repr(C)]
struct Block {
    isa: *const c_void,
    flags: i32,
    reserved: i32,
    invoke: extern "C" fn(*const Block, isize),
    descriptor: &'static Descriptor,
    window: usize,
}
#[repr(C)]
struct Descriptor {
    reserved: usize,
    size: usize,
}
static DESCRIPTOR: Descriptor = Descriptor {
    reserved: 0,
    size: std::mem::size_of::<Block>(),
};
#[repr(transparent)]
struct BlockRef(*const Block);
unsafe impl Encode for BlockRef {
    const ENCODING: Encoding = Encoding::Block;
}
unsafe extern "C" {
    static _NSConcreteStackBlock: c_void;
}

pub(super) fn schedule_open(id: WindowId) {
    events::schedule(id.0 as *mut c_void, open, false);
}

extern "C" fn open(data: *mut c_void) {
    let id = WindowId(data as usize);
    in_window(id, || {
        let Some(request) = dialog::open() else {
            return;
        };
        let Some(window) =
            HOST.with(|slot| slot.try_borrow().ok()?.as_ref().map(|host| host.window))
        else {
            events::schedule(data, open, true);
            return;
        };
        autoreleasepool(|_| unsafe { show(id, window, &request) });
    });
}

unsafe fn show(id: WindowId, window: Id, request: &FileDialog) {
    let save = request.kind == FileDialogKind::Save;
    let panel: Id = if save {
        msg_send![class!(NSSavePanel), savePanel]
    } else {
        msg_send![class!(NSOpenPanel), openPanel]
    };
    if !save {
        let (files, folders, multiple) = request.kind.selects();
        let _: () = msg_send![panel,setCanChooseFiles:files];
        let _: () = msg_send![panel,setCanChooseDirectories:folders];
        let _: () = msg_send![panel,setCanCreateDirectories:folders];
        let _: () = msg_send![panel,setAllowsMultipleSelection:multiple];
    }
    if !request.file_types().is_empty() {
        let types: Id = msg_send![class!(NSMutableArray), array];
        for ext in request.file_types() {
            let _: () = msg_send![types, addObject:&*ns(ext)];
        }
        let _: () = msg_send![panel, setAllowedFileTypes:types];
        let _: () = msg_send![panel, setAllowsOtherFileTypes:false];
        let _: () = msg_send![panel, setTreatsFilePackagesAsDirectories:false];
    }
    if !request.title.is_empty() {
        // A sheet has no title bar, so the message carries the title.
        let _: () = msg_send![panel,setMessage:&*ns(&request.title)];
    }
    if let Some(directory) = &request.directory {
        let url: Id = msg_send![class!(NSURL), fileURLWithPath:&*ns(&directory.to_string_lossy()),isDirectory:true];
        let _: () = msg_send![panel,setDirectoryURL:url];
    }
    if save && !request.file_name.is_empty() {
        let _: () = msg_send![panel,setNameFieldStringValue:&*ns(&request.file_name)];
    }
    let panel = Retained::retain(panel).expect("file panel");
    PANELS.with(|panels| panels.borrow_mut().insert(id.0, panel.clone()));
    let block = Block {
        isa: std::ptr::addr_of!(_NSConcreteStackBlock),
        flags: 0,
        reserved: 0,
        invoke: completed,
        descriptor: &DESCRIPTOR,
        window: id.0,
    };
    let visible: bool = msg_send![window, isVisible];
    if visible {
        let _: () =
            msg_send![&*panel, beginSheetModalForWindow:window,completionHandler:BlockRef(&block)];
    } else {
        let _: () = msg_send![&*panel, beginWithCompletionHandler:BlockRef(&block)];
    }
}

extern "C" fn completed(block: *const Block, response: isize) {
    let id = unsafe { (*block).window };
    let Some(panel) = PANELS.with(|panels| panels.borrow_mut().remove(&id)) else {
        return;
    };
    // NSModalResponseOK is 1. The model may be busy, so deliver on a later turn.
    let outcome = autoreleasepool(|_| unsafe {
        if response == 1 {
            selection(&panel)
        } else {
            Ok(None)
        }
    });
    let work = Box::new((WindowId(id), outcome));
    events::schedule(Box::into_raw(work).cast(), finish, false);
}

unsafe fn selection(panel: &Obj) -> Outcome {
    use std::os::unix::ffi::OsStrExt;
    let open: bool = msg_send![panel,isKindOfClass:class!(NSOpenPanel)];
    let urls: Id = if open {
        msg_send![panel, URLs]
    } else {
        let url: Id = msg_send![panel, URL];
        if url.is_null() {
            std::ptr::null_mut()
        } else {
            msg_send![class!(NSArray), arrayWithObject:url]
        }
    };
    let count: usize = if urls.is_null() {
        0
    } else {
        msg_send![urls, count]
    };
    let paths: Vec<PathBuf> = (0..count)
        .filter_map(|index| {
            let url: Id = msg_send![urls, objectAtIndex:index];
            let path: *const std::ffi::c_char = msg_send![url, fileSystemRepresentation];
            (!path.is_null()).then(|| {
                std::ffi::OsStr::from_bytes(std::ffi::CStr::from_ptr(path).to_bytes()).into()
            })
        })
        .collect();
    if paths.is_empty() {
        Err("파일 경로를 가져올 수 없습니다.".into())
    } else {
        Ok(Some(paths))
    }
}

extern "C" fn finish(data: *mut c_void) {
    let work = unsafe { Box::from_raw(data.cast::<(WindowId, Outcome)>()) };
    let mut work = Some(work);
    in_window(work.as_ref().expect("result").0, || {
        HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                let work = work.take().expect("result");
                events::schedule(Box::into_raw(work).cast(), finish, true);
                return;
            };
            let Some(host) = slot.as_mut() else { return };
            let (_, outcome) = *work.take().expect("result");
            autoreleasepool(|_| unsafe {
                host.commit_fields();
                if dialog::finish(&mut *host.app, outcome) {
                    host.render();
                }
            });
        })
    });
}

/// While the window closes. The completion handler then finds nothing to do.
pub(super) fn close() {
    dialog::close();
    let id = WINDOWS.with(Windows::current).0;
    if let Some(panel) = PANELS.with(|panels| panels.borrow_mut().remove(&id)) {
        let sender = null_mut::<Obj>();
        unsafe {
            let _: () = msg_send![&*panel,cancel:sender];
        }
    }
}
