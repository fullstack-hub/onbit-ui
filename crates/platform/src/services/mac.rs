#![allow(unsafe_op_in_unsafe_fn)]

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_foundation::{NSPoint, NSString};
use std::{cell::Cell, ptr};

type Id = *mut AnyObject;

thread_local! {
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
    static SELECTION: Cell<Option<usize>> = const { Cell::new(None) };
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    struct ServiceMenuTarget;

    impl ServiceMenuTarget {
        #[unsafe(method(onbitSelectServiceMenuItem:))]
        fn select(&self, sender: &AnyObject) {
            let position: isize = unsafe { msg_send![sender, tag] };
            SELECTION.set(usize::try_from(position).ok());
        }
    }
);

pub(super) fn copy_text(text: &str) -> Result<(), String> {
    autoreleasepool(|_| unsafe {
        let pasteboard: Id = board();
        if pasteboard.is_null() {
            return Err("클립보드를 열 수 없습니다.".into());
        }
        let kind = NSString::from_str("public.utf8-plain-text");
        let _: isize = msg_send![pasteboard, clearContents];
        let copied: bool =
            msg_send![pasteboard, setString: &*NSString::from_str(text), forType: &*kind];
        if copied {
            Ok(())
        } else {
            Err("클립보드에 쓸 수 없습니다.".into())
        }
    })
}

pub(super) fn paste_text() -> Result<String, String> {
    autoreleasepool(|_| unsafe {
        let pasteboard: Id = board();
        let kind = NSString::from_str("public.utf8-plain-text");
        let result: *const NSString = msg_send![pasteboard, stringForType: &*kind];
        result
            .as_ref()
            .map(ToString::to_string)
            .ok_or_else(|| "클립보드에 텍스트가 없습니다.".into())
    })
}

pub(super) fn popup_menu(labels: &[&str]) -> Option<usize> {
    let main = MainThreadMarker::new()?;
    if MENU_OPEN.replace(true) {
        return None;
    }
    SELECTION.set(None);
    let selection = autoreleasepool(|_| unsafe {
        let target: Retained<ServiceMenuTarget> =
            msg_send![main.alloc::<ServiceMenuTarget>(), init];
        let menu: Retained<AnyObject> = msg_send![class!(NSMenu), new];
        let _: () = msg_send![&*menu, setAutoenablesItems: false];
        for (position, label) in labels.iter().enumerate() {
            let item: Retained<AnyObject> = msg_send![class!(NSMenuItem), new];
            let _: () = msg_send![&*item, setTitle: &*NSString::from_str(label)];
            let _: () = msg_send![&*item, setAction: sel!(onbitSelectServiceMenuItem:)];
            let _: () = msg_send![&*item, setTarget: &*target];
            let _: () = msg_send![&*item, setTag: position as isize];
            let _: () = msg_send![&*menu, addItem: &*item];
        }
        let point: NSPoint = msg_send![class!(NSEvent), mouseLocation];
        let _: bool = msg_send![&*menu, popUpMenuPositioningItem: ptr::null_mut::<AnyObject>(), atLocation: point, inView: ptr::null_mut::<AnyObject>()];
        SELECTION.get().filter(|&index| index < labels.len())
    });
    MENU_OPEN.set(false);
    selection
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSAccessibilityAnnouncementRequestedNotification: Id;
    static NSAccessibilityAnnouncementKey: Id;
    static NSAccessibilityPriorityKey: Id;
    fn NSAccessibilityPostNotificationWithUserInfo(element: Id, notification: Id, user_info: Id);
}

pub(super) fn announce(text: &str) -> Result<(), String> {
    let _main = MainThreadMarker::new()
        .ok_or_else(|| "UI 스레드에서 접근성 알림을 보내십시오.".to_owned())?;
    autoreleasepool(|_| unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let message = NSString::from_str(text);
        let priority: Id = msg_send![class!(NSNumber), numberWithInteger: 50_isize];
        let values = [
            std::ptr::from_ref(&*message).cast_mut().cast::<AnyObject>(),
            priority,
        ];
        let keys = [NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey];
        let dictionary: Id = msg_send![class!(NSDictionary), dictionaryWithObjects: values.as_ptr(), forKeys: keys.as_ptr(), count: values.len()];
        NSAccessibilityPostNotificationWithUserInfo(
            app,
            NSAccessibilityAnnouncementRequestedNotification,
            dictionary,
        );
    });
    Ok(())
}

pub(super) fn pick_file() -> Result<Option<std::path::PathBuf>, String> {
    MainThreadMarker::new().ok_or("기본 스레드에서 파일을 선택하십시오.")?;
    autoreleasepool(|_| unsafe {
        let panel: Id = msg_send![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![panel,setCanChooseDirectories:false];
        let _: () = msg_send![panel,setAllowsMultipleSelection:false];
        let response: isize = msg_send![panel, runModal];
        if response != 1 {
            return Ok(None);
        }
        let url: Id = msg_send![panel, URL];
        let path: *const NSString = msg_send![url, path];
        if path.is_null() {
            return Err("파일 경로를 가져올 수 없습니다.".into());
        }
        Ok(Some((*path).to_string().into()))
    })
}

#[cfg(feature = "diagnostics")]
thread_local! {static TEST_BOARD:Cell<Id>=const{Cell::new(ptr::null_mut())};}
unsafe fn board() -> Id {
    #[cfg(feature = "diagnostics")]
    if !TEST_BOARD.get().is_null() {
        return TEST_BOARD.get();
    }
    msg_send![class!(NSPasteboard), generalPasteboard]
}
#[cfg(feature = "diagnostics")]
pub(super) fn check_clipboard() -> Result<(), String> {
    autoreleasepool(|_| unsafe {
        let b: Id = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
        if b.is_null() {
            return Err("임시 클립보드를 열 수 없습니다.".into());
        }
        TEST_BOARD.set(b);
        let sample = "Onbit 한글 19";
        let result = copy_text(sample).and_then(|()| paste_text());
        TEST_BOARD.set(ptr::null_mut());
        let _: () = msg_send![b, releaseGlobally];
        if result? == sample {
            Ok(())
        } else {
            Err("클립보드 값 불일치".into())
        }
    })
}

pub(super) fn confirm(
    title: &str,
    message: &str,
    accept: &str,
    cancel: &str,
) -> Result<bool, String> {
    MainThreadMarker::new().ok_or("Dialog requires the main thread")?;
    autoreleasepool(|_| unsafe {
        let alert: Id = msg_send![class!(NSAlert), new];
        let _: () = msg_send![alert, setMessageText: &*NSString::from_str(title)];
        let _: () = msg_send![alert, setInformativeText: &*NSString::from_str(message)];
        let accept: Id = msg_send![alert, addButtonWithTitle: &*NSString::from_str(accept)];
        let cancel: Id = msg_send![alert, addButtonWithTitle: &*NSString::from_str(cancel)];
        let _: () = msg_send![accept,setKeyEquivalent:&*NSString::from_str("")];
        let _: () = msg_send![cancel,setKeyEquivalent:&*NSString::from_str("\u{1b}")];
        let result: isize = msg_send![alert, runModal];
        let _: () = msg_send![alert, release];
        Ok(result == 1000)
    })
}
