#![allow(unsafe_op_in_unsafe_fn)]
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSSize, NSString};
use onbit_core::{Family, Font, Style, Weight};
use std::{cell::RefCell, collections::HashMap, path::Path, ptr::null_mut};

type Id = *mut AnyObject;

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSFontAttributeName: *const NSString;
    static NSFontFamilyAttribute: *const NSString;
    static NSFontTraitsAttribute: *const NSString;
    static NSFontWeightTrait: *const NSString;
}
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontManagerRegisterFontsForURL(url: Id, scope: u32, error: *mut Id) -> bool;
}

pub(crate) fn register(path: &Path) -> Result<(), String> {
    const PROCESS: u32 = 1;
    const ALREADY_REGISTERED: isize = 105;
    autoreleasepool(|_| unsafe {
        let text = NSString::from_str(&path.to_string_lossy());
        let url: Id = msg_send![class!(NSURL), fileURLWithPath: &*text];
        let mut error: Id = null_mut();
        if CTFontManagerRegisterFontsForURL(url, PROCESS, &mut error) {
            return Ok(());
        }
        let Some(error) = Retained::from_raw(error) else {
            return Err(format!("{}: 글꼴을 등록할 수 없습니다.", path.display()));
        };
        let code: isize = msg_send![&*error, code];
        if code == ALREADY_REGISTERED {
            Ok(())
        } else {
            Err(format!("{}: CoreText error {code}", path.display()))
        }
    })
}

/// The autoreleased `NSFont` of a style, never nil.
pub(crate) unsafe fn font(style: Style) -> Id {
    // AppKit has returned nil for the first request of a system face in a
    // process, so ask twice before falling back.
    let mut font = requested(style);
    if font.is_null() {
        font = requested(style);
    }
    if font.is_null() {
        let size = style
            .custom_font()
            .map_or(style.font().0 as f64, Font::size);
        font = msg_send![class!(NSFont), userFontOfSize: size];
    }
    font
}

unsafe fn requested(style: Style) -> Id {
    if let Some(font) = style.custom_font() {
        return custom(font);
    }
    let (size, bold, mono) = style.font();
    if mono {
        msg_send![class!(NSFont),monospacedSystemFontOfSize:size as f64,weight:0.0_f64]
    } else {
        msg_send![class!(NSFont),systemFontOfSize:size as f64,weight:if bold {0.3_f64}else{0.0_f64}]
    }
}

// The values of NSFontWeightUltraLight through NSFontWeightBlack.
fn appkit_weight(weight: Weight) -> f64 {
    [-0.8, -0.6, -0.4, 0.0, 0.23, 0.3, 0.4, 0.56, 0.62][usize::from(weight.value() / 100) - 1]
}

unsafe fn custom(font: Font) -> Id {
    let (size, weight) = (font.size(), appkit_weight(font.face_weight()));
    match font.face_family() {
        Family::System => msg_send![class!(NSFont),systemFontOfSize:size,weight:weight],
        Family::Monospace => {
            msg_send![class!(NSFont),monospacedSystemFontOfSize:size,weight:weight]
        }
        Family::Named(name) => {
            let found = named(font, name, weight);
            if found.is_null() {
                msg_send![class!(NSFont),systemFontOfSize:size,weight:weight]
            } else {
                found
            }
        }
    }
}

// Matching a family is slow, and labels ask for the same few faces.
unsafe fn named(key: Font, name: &str, weight: f64) -> Id {
    thread_local! {
        static FOUND: RefCell<HashMap<Font, Retained<AnyObject>>> = RefCell::default();
    }
    if let Some(held) = FOUND.with_borrow(|found| {
        found
            .get(&key)
            .map(|font| Retained::as_ptr(font).cast_mut())
    }) {
        return held;
    }
    let family = NSString::from_str(name);
    let attributes: Id = msg_send![class!(NSDictionary),
        dictionaryWithObject: &*family, forKey: NSFontFamilyAttribute];
    let request: Id =
        msg_send![class!(NSFontDescriptor), fontDescriptorWithFontAttributes: attributes];
    let mandatory: Id = msg_send![class!(NSSet), setWithObject: NSFontFamilyAttribute];
    let matches: Id = msg_send![request, matchingFontDescriptorsWithMandatoryKeys: mandatory];
    let count: usize = if matches.is_null() {
        0
    } else {
        msg_send![matches, count]
    };
    let mut best: Option<((bool, bool, f64), Id)> = None;
    for i in 0..count {
        let descriptor: Id = msg_send![matches, objectAtIndex: i];
        let symbolic: u32 = msg_send![descriptor, symbolicTraits];
        let traits: Id = msg_send![descriptor, objectForKey: NSFontTraitsAttribute];
        let value: Id = if traits.is_null() {
            null_mut()
        } else {
            msg_send![traits, objectForKey: NSFontWeightTrait]
        };
        let held: f64 = if value.is_null() {
            0.
        } else {
            msg_send![value, doubleValue]
        };
        // Upright faces of normal width first, then the closest weight. As in
        // CSS, regular and medium text does not turn bold when a face is missing.
        let italic_or_condensed = symbolic & (1 | 1 << 6) != 0;
        let medium = appkit_weight(Weight::MEDIUM);
        let too_heavy = weight <= medium && held > medium + 0.01;
        let rank = (italic_or_condensed, too_heavy, (held - weight).abs());
        if best.is_none_or(|(current, _)| rank < current) {
            best = Some((rank, descriptor));
        }
    }
    let Some((_, descriptor)) = best else {
        return null_mut();
    };
    let font: Id = msg_send![class!(NSFont), fontWithDescriptor: descriptor, size: key.size()];
    let Some(retained) = Retained::retain(font) else {
        return null_mut();
    };
    FOUND.with_borrow_mut(|found| {
        if found.len() >= 64 {
            found.clear();
        }
        found.insert(key, retained);
    });
    font
}

// AppKit string metrics, including the fonts substituted for Hangul and emoji.
unsafe fn string_size(text: &str, style: Style) -> NSSize {
    let text = NSString::from_str(if text.is_empty() { " " } else { text });
    let attributes: Id = msg_send![class!(NSDictionary),
        dictionaryWithObject: font(style), forKey: NSFontAttributeName];
    let string: Id = msg_send![class!(NSAttributedString), alloc];
    let string: Id = msg_send![string, initWithString: &*text, attributes: attributes];
    let Some(string) = Retained::from_raw(string) else {
        return NSSize::new(0., 0.);
    };
    msg_send![&*string, size]
}

/// The height of a label's lines in a custom font.
pub(crate) fn text_height(text: &str, style: Style) -> f64 {
    autoreleasepool(|_| unsafe { string_size(text, style).height.ceil() })
}

pub(crate) fn measure(text: &str, style: Style) -> (i32, i32) {
    autoreleasepool(|_| unsafe {
        let size = string_size(text, style);
        // A label's text cell insets the line by two points on each side.
        let width = if text.is_empty() { 0. } else { size.width };
        (width.ceil() as i32 + 4, size.height.ceil() as i32)
    })
}
