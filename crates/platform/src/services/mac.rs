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
        #[unsafe(method(naruSelectServiceMenuItem:))]
        fn select(&self, sender: &AnyObject) {
            let position: isize = unsafe { msg_send![sender, tag] };
            SELECTION.set(usize::try_from(position).ok());
        }
    }
);

pub(super) fn copy_text(text: &str) -> Result<(), String> {
    autoreleasepool(|_| unsafe {
        let pasteboard: Id = msg_send![class!(NSPasteboard), generalPasteboard];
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
        let pasteboard: Id = msg_send![class!(NSPasteboard), generalPasteboard];
        let kind = NSString::from_str("public.utf8-plain-text");
        let result: *const NSString = msg_send![pasteboard, stringForType: &*kind];
        result
            .as_ref()
            .map(ToString::to_string)
            .ok_or_else(|| "클립보드에 텍스트가 없습니다.".into())
    })
}

pub(super) fn speak(text: &str) -> Result<(), String> {
    let mut command = std::process::Command::new("/usr/bin/say");
    command.args(["-f", "-"]);
    super::pipe_speech(command, text)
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
            let _: () = msg_send![&*item, setAction: sel!(naruSelectServiceMenuItem:)];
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
