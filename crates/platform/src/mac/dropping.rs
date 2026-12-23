//! The window is the dragging destination, so files reach it over every view
//! that does not accept drags itself, including native surfaces.
use super::*;
use objc2::runtime::{Bool, ClassBuilder};
use std::{ffi::CStr, path::PathBuf};

const COPY: usize = 1; // NSDragOperationCopy

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSPasteboardURLReadingFileURLsOnlyKey: Id;
}

pub(super) fn add_methods(class: &mut ClassBuilder) {
    unsafe {
        class.add_method(
            sel!(draggingEntered:),
            entered as extern "C" fn(Id, Sel, Id) -> usize,
        );
        class.add_method(
            sel!(draggingUpdated:),
            updated as extern "C" fn(Id, Sel, Id) -> usize,
        );
        class.add_method(sel!(draggingExited:), exited as extern "C" fn(Id, Sel, Id));
        class.add_method(sel!(draggingEnded:), exited as extern "C" fn(Id, Sel, Id));
        class.add_method(
            sel!(prepareForDragOperation:),
            prepare as extern "C" fn(Id, Sel, Id) -> Bool,
        );
        class.add_method(
            sel!(performDragOperation:),
            perform as extern "C" fn(Id, Sel, Id) -> Bool,
        );
    }
}

pub(super) unsafe fn register(window: Id) {
    let kind = ns("public.file-url");
    let types: Id = msg_send![class!(NSArray), arrayWithObject:&*kind];
    let _: () = msg_send![window,registerForDraggedTypes:types];
}

unsafe fn paths(info: Id) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let board: Id = msg_send![info, draggingPasteboard];
    let url: Id = msg_send![class!(NSURL), class];
    let classes: Id = msg_send![class!(NSArray), arrayWithObject:url];
    let yes: Id = msg_send![class!(NSNumber), numberWithBool:true];
    let options: Id = msg_send![class!(NSDictionary), dictionaryWithObject:yes,forKey:NSPasteboardURLReadingFileURLsOnlyKey];
    let urls: Id = msg_send![board, readObjectsForClasses:classes,options:options];
    if urls.is_null() {
        return Vec::new();
    }
    let count: usize = msg_send![urls, count];
    (0..count)
        .filter_map(|index| {
            let url: Id = msg_send![urls, objectAtIndex:index];
            let path: *const std::ffi::c_char = msg_send![url, fileSystemRepresentation];
            (!path.is_null())
                .then(|| std::ffi::OsStr::from_bytes(CStr::from_ptr(path).to_bytes()).into())
        })
        .collect()
}

/// Run one step with the model and the position, then render what changed.
fn deliver(
    window: Id,
    info: Id,
    step: impl FnOnce(&mut Host, (f64, f64)) -> crate::drag::Reply,
) -> bool {
    in_native(window, || {
        HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                return false;
            };
            let Some(host) = slot.as_mut() else {
                return false;
            };
            autoreleasepool(|_| unsafe {
                if host.root.is_null() {
                    return false;
                }
                let location: NSPoint = msg_send![info, draggingLocation];
                let point: NSPoint =
                    msg_send![host.root, convertPoint:location,fromView:null_mut::<Obj>()];
                let height = f64::from(host.app.size().1);
                host.commit_fields();
                let reply = step(host, (point.x, height - point.y));
                if reply.delivered {
                    host.render();
                }
                reply.accepted
            })
        })
    })
    .unwrap_or(false)
}

extern "C" fn entered(window: Id, _: Sel, info: Id) -> usize {
    let accepted = deliver(window, info, |host, at| {
        let paths = unsafe { paths(info) };
        crate::drag::enter(&mut *host.app, at, paths)
    });
    if accepted { COPY } else { 0 }
}
extern "C" fn updated(window: Id, _: Sel, info: Id) -> usize {
    let accepted = deliver(window, info, |host, at| {
        crate::drag::motion(&mut *host.app, at)
    });
    if accepted { COPY } else { 0 }
}
// Also the end of the session: a refused release reports no exit.
extern "C" fn exited(window: Id, _: Sel, info: Id) {
    deliver(window, info, |host, _| crate::drag::leave(&mut *host.app));
}
extern "C" fn prepare(_: Id, _: Sel, _: Id) -> Bool {
    Bool::YES
}
extern "C" fn perform(window: Id, _: Sel, info: Id) -> Bool {
    Bool::new(deliver(window, info, |host, at| {
        crate::drag::drop(&mut *host.app, at)
    }))
}
