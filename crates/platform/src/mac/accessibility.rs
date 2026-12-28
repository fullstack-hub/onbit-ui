//! NSAccessibility attributes of surfaces, and spoken live regions.
use super::*;
use objc2_foundation::NSString;
use onbit_core::{Politeness, SurfaceRole};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSAccessibilityValueChangedNotification: Id;
    static NSAccessibilityAnnouncementRequestedNotification: Id;
    static NSAccessibilityAnnouncementKey: Id;
    static NSAccessibilityPriorityKey: Id;
    fn NSAccessibilityPostNotification(element: Id, notification: Id);
    fn NSAccessibilityPostNotificationWithUserInfo(element: Id, notification: Id, user_info: Id);
}

pub(super) unsafe fn sync(ui: &Ui) {
    let (surfaces, regions) = crate::accessibility::plan(ui);
    for surface in surfaces {
        let NativeHandle::AppKit(view) = surface.handle else {
            continue;
        };
        let view: Id = view.as_ptr().cast();
        let description = surface.description.as_ref();
        let role = match description.map(|d| d.role) {
            Some(SurfaceRole::Image) => "AXImage",
            Some(SurfaceRole::Group) => "AXGroup",
            Some(SurfaceRole::TextArea) => "AXTextArea",
            None => "AXUnknown",
        };
        let text = |text: Option<&String>| text.filter(|s| !s.is_empty()).map(|s| ns(s));
        let label = text(description.map(|d| &d.label));
        let value = text(description.map(|d| &d.value));
        let pointer =
            |s: &Option<Retained<NSString>>| s.as_ref().map_or(std::ptr::null(), Retained::as_ptr);
        let _: () = msg_send![view,setAccessibilityElement:description.is_some()];
        let _: () = msg_send![view,setAccessibilityRole:&*ns(role)];
        let _: () = msg_send![view,setAccessibilityLabel:pointer(&label)];
        let _: () = msg_send![view,setAccessibilityValue:pointer(&value)];
        if surface.value_changed {
            #[cfg(test)]
            tests::VALUE_CHANGES.set(tests::VALUE_CHANGES.get() + 1);
            NSAccessibilityPostNotification(view, NSAccessibilityValueChangedNotification);
        }
    }
    // VoiceOver replaces an announcement with the next one, so one render
    // makes one.
    let spoken: Vec<_> = regions
        .current
        .iter()
        .filter(|live| live.speak)
        .map(|live| &live.region)
        .collect();
    if spoken.is_empty() {
        return;
    }
    let urgent = spoken
        .iter()
        .any(|region| region.politeness == Politeness::Assertive);
    let text: Vec<_> = spoken.iter().map(|region| region.text.as_str()).collect();
    // NSAccessibilityPriorityMedium and High.
    announce(&text.join("\n"), if urgent { 90 } else { 50 });
}

unsafe fn announce(text: &str, priority: isize) {
    // Tests count announcements instead of speaking them.
    #[cfg(test)]
    tests::SPOKEN.with_borrow_mut(|spoken| spoken.push((text.to_owned(), priority)));
    let message = ns(text);
    let level: Id = msg_send![class!(NSNumber), numberWithInteger: priority];
    let values = [Retained::as_ptr(&message).cast_mut().cast::<Obj>(), level];
    let keys = [NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey];
    let info: Id = msg_send![class!(NSDictionary), dictionaryWithObjects: values.as_ptr(), forKeys: keys.as_ptr(), count: values.len()];
    if cfg!(test) {
        return;
    }
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    NSAccessibilityPostNotificationWithUserInfo(
        app,
        NSAccessibilityAnnouncementRequestedNotification,
        info,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    thread_local! {
        pub(super) static SPOKEN: RefCell<Vec<(String, isize)>> = const { RefCell::new(Vec::new()) };
        pub(super) static VALUE_CHANGES: Cell<usize> = const { Cell::new(0) };
    }

    unsafe fn read(value: *const NSString) -> String {
        value.as_ref().map_or_else(String::new, ToString::to_string)
    }

    /// Role, name and value of the elements that the parent offers.
    unsafe fn elements(parent: Id) -> Vec<[String; 3]> {
        let children: Id = msg_send![parent, accessibilityChildren];
        let count: usize = msg_send![children, count];
        (0..count)
            .map(|index| {
                let child: Id = msg_send![children, objectAtIndex:index];
                let role: *const NSString = msg_send![child, accessibilityRole];
                let name: *const NSString = msg_send![child, accessibilityLabel];
                let value: *const NSString = msg_send![child, accessibilityValue];
                [read(role), read(name), read(value)]
            })
            .collect()
    }

    #[test]
    fn a_surface_is_read_and_a_live_region_speaks_once() {
        let id = WINDOWS.with(|windows| windows.insert());
        autoreleasepool(|_| {
            in_window(id, || unsafe {
                let parent = make(class!(NSView), frame(0., 0., 400., 300.));
                let view = make(class!(NSView), frame(0., 0., 200., 100.));
                let _: () = msg_send![parent, addSubview: view];
                let handle = std::ptr::NonNull::new(view.cast()).unwrap();
                surface::created("grid", NativeHandle::AppKit(handle));
                let screen = |value: &str, status: &str, politeness| {
                    let mut ui = Ui::default();
                    ui.native_surface([0, 0, 200, 100], "grid");
                    ui.surface_accessibility("grid", SurfaceRole::TextArea, "Screen", value);
                    ui.live_region("status", status, politeness);
                    ui
                };
                let first = screen("$ ls", "Connected", Politeness::Polite);
                sync(&first);
                sync(&first);
                assert_eq!(elements(parent), [["AXTextArea", "Screen", "$ ls"]]);
                assert_eq!(VALUE_CHANGES.get(), 0);
                sync(&screen("$ pwd", "Lost", Politeness::Assertive));
                assert_eq!(elements(parent), [["AXTextArea", "Screen", "$ pwd"]]);
                assert_eq!(VALUE_CHANGES.get(), 1);
                let spoken = SPOKEN.take();
                assert_eq!(
                    spoken,
                    [("Connected".to_owned(), 50), ("Lost".to_owned(), 90)]
                );
                let mut plain = Ui::default();
                plain.native_surface([0, 0, 200, 100], "grid");
                sync(&plain);
                assert!(elements(parent).is_empty());
                assert!(SPOKEN.take().is_empty());
            });
        });
        WINDOWS.with(|windows| windows.remove(id));
    }
}
