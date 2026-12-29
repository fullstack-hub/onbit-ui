#![allow(unsafe_op_in_unsafe_fn)]

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use onbit_core::media::Raster;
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

#[repr(C)]
struct CGImage {
    _private: [u8; 0],
}
unsafe impl objc2::RefEncode for CGImage {
    const ENCODING_REF: objc2::Encoding =
        objc2::Encoding::Pointer(&objc2::Encoding::Struct("CGImage", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: *const std::ffi::c_void;
    fn CGColorSpaceCreateWithName(name: *const std::ffi::c_void) -> *mut std::ffi::c_void;
    fn CGColorSpaceRelease(space: *mut std::ffi::c_void);
    fn CGBitmapContextCreate(
        data: *mut u8,
        width: usize,
        height: usize,
        bits: usize,
        row: usize,
        space: *mut std::ffi::c_void,
        info: u32,
    ) -> *mut std::ffi::c_void;
    fn CGContextDrawImage(context: *mut std::ffi::c_void, rect: NSRect, image: *const CGImage);
    fn CGContextRelease(context: *mut std::ffi::c_void);
}

pub(super) fn copy_image(image: &Raster) -> Result<(), String> {
    let failure = || "클립보드에 그림을 쓸 수 없습니다.".to_owned();
    autoreleasepool(|_| unsafe {
        let (width, height) = image.dimensions();
        let color_space = NSString::from_str("NSCalibratedRGBColorSpace");
        let alloc: Id = msg_send![class!(NSBitmapImageRep), alloc];
        let bitmap: Option<Retained<AnyObject>> = Retained::from_raw(msg_send![alloc,
            initWithBitmapDataPlanes:ptr::null_mut::<*mut u8>(),
            pixelsWide:width as isize,
            pixelsHigh:height as isize,
            bitsPerSample:8_isize,
            samplesPerPixel:4_isize,
            hasAlpha:true,
            isPlanar:false,
            colorSpaceName:&*color_space,
            bitmapFormat:2_usize, // NSBitmapFormatAlphaNonpremultiplied
            bytesPerRow:(width * 4) as isize,
            bitsPerPixel:32_isize
        ]);
        let bitmap = bitmap.ok_or_else(failure)?;
        let pixels: *mut u8 = msg_send![&*bitmap, bitmapData];
        if pixels.is_null() {
            return Err(failure());
        }
        pixels.copy_from_nonoverlapping(image.rgba().as_ptr(), image.rgba().len());
        // The bytes are sRGB. Tag them so that readers do not convert twice.
        let srgb: Id = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let tagged: Id = msg_send![&*bitmap,bitmapImageRepByRetaggingWithColorSpace:srgb];
        let properties: Id = msg_send![class!(NSDictionary), dictionary];
        // NSBitmapImageFileTypePNG is 4.
        let png: Id = msg_send![tagged,representationUsingType:4_usize,properties:properties];
        let pasteboard: Id = board();
        if png.is_null() || pasteboard.is_null() {
            return Err(failure());
        }
        let _: isize = msg_send![pasteboard, clearContents];
        let kind = NSString::from_str("public.png");
        let copied: bool = msg_send![pasteboard, setData:png,forType:&*kind];
        if copied { Ok(()) } else { Err(failure()) }
    })
}

pub(super) fn paste_image() -> Result<Raster, String> {
    let failure = || "클립보드의 그림을 읽을 수 없습니다.".to_owned();
    autoreleasepool(|_| unsafe {
        let pasteboard: Id = board();
        let data = ["public.png", "public.tiff"]
            .into_iter()
            .find_map(|kind| {
                let kind = NSString::from_str(kind);
                let data: Id = msg_send![pasteboard, dataForType:&*kind];
                (!data.is_null()).then_some(data)
            })
            .ok_or("클립보드에 그림이 없습니다.")?;
        let bitmap: Id = msg_send![class!(NSBitmapImageRep), imageRepWithData:data];
        if bitmap.is_null() {
            return Err(failure());
        }
        let width: isize = msg_send![bitmap, pixelsWide];
        let height: isize = msg_send![bitmap, pixelsHigh];
        let (width, height) = (width.max(0) as usize, height.max(0) as usize);
        if width == 0
            || height == 0
            || width > 8192
            || height > 8192
            || width * height > 8192 * 4320
        {
            return Err("클립보드의 그림 크기를 지원하지 않습니다.".into());
        }
        let source: *const CGImage = msg_send![bitmap, CGImage];
        if source.is_null() {
            return Err(failure());
        }
        let mut pixels = vec![0; width * height * 4];
        let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        // Premultiplied RGBA in byte order: alpha last (1), 32 bit big (4 << 12).
        let context = CGBitmapContextCreate(
            pixels.as_mut_ptr(),
            width,
            height,
            8,
            width * 4,
            space,
            1 | (4 << 12),
        );
        CGColorSpaceRelease(space);
        if context.is_null() {
            return Err(failure());
        }
        let size = NSSize::new(width as f64, height as f64);
        CGContextDrawImage(context, NSRect::new(NSPoint::new(0., 0.), size), source);
        CGContextRelease(context);
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            if alpha > 0 && alpha < 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        Raster::from_rgba(width, height, pixels).map_err(|_| failure())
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

#[cfg(any(feature = "diagnostics", test))]
thread_local! {static TEST_BOARD:Cell<Id>=const{Cell::new(ptr::null_mut())};}
unsafe fn board() -> Id {
    #[cfg(any(feature = "diagnostics", test))]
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

#[test]
fn an_image_round_trips_through_a_temporary_pasteboard() {
    autoreleasepool(|_| unsafe {
        let temporary: Id = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
        TEST_BOARD.set(temporary);
        assert!(paste_image().is_err());
        let pixels = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 128, 90, 120, 150, 255,
        ];
        let image = Raster::from_rgba(2, 2, pixels.clone()).expect("raster");
        let result = copy_image(&image).and_then(|()| paste_image());
        TEST_BOARD.set(ptr::null_mut());
        let _: () = msg_send![temporary, releaseGlobally];
        let read = result.expect("image");
        assert_eq!(read.dimensions(), (2, 2));
        for (got, sent) in read.rgba().iter().zip(&pixels) {
            assert!(got.abs_diff(*sent) <= 2, "{:?} != {pixels:?}", read.rgba());
        }
    });
}

pub(super) fn focused_button_id() -> Option<String> {
    MainThreadMarker::new()?;
    autoreleasepool(|_| unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let window: Id = msg_send![app, keyWindow];
        if window.is_null() {
            return None;
        }
        button_id(msg_send![window, firstResponder])
    })
}

unsafe fn button_id(view: Id) -> Option<String> {
    if view.is_null() {
        return None;
    }
    let button: bool = msg_send![view, isKindOfClass:class!(NSButton)];
    if !button {
        return None;
    }
    let enabled: bool = msg_send![view, isEnabled];
    if !enabled {
        return None;
    }
    let id: *const NSString = msg_send![view, accessibilityIdentifier];
    id.as_ref()
        .map(ToString::to_string)
        .filter(|id| !id.is_empty())
}

#[test]
fn focused_button_id_excludes_disabled_and_other_responders() {
    autoreleasepool(|_| unsafe {
        let button: Id = msg_send![class!(NSButton), new];
        let button = Retained::from_raw(button).unwrap();
        let view = (&*button as *const AnyObject).cast_mut();
        let name = NSString::from_str("connect");
        let _: () = msg_send![view, setAccessibilityIdentifier:&*name];
        assert_eq!(button_id(view).as_deref(), Some("connect"));
        let _: () = msg_send![view, setEnabled:false];
        assert_eq!(button_id(view), None);
        assert_eq!(button_id(ptr::null_mut()), None);
        assert_eq!(
            button_id((&*name as *const NSString).cast_mut().cast()),
            None
        );
    });
}
