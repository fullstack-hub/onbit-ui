//! A changing caption does not change a button's allocation. Keep AppKit's
//! native bezel, target, hit testing, focus and AX element, and invalidate
//! only the caption instead of laying out the entire button on every frame.
use super::*;
use pointer::{objc_getAssociatedObject as get, objc_setAssociatedObject as set};
use std::sync::OnceLock;

static CAPTION: u8 = 0;
static LINE: u8 = 0;
#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    static kCTForegroundColorFromContextAttributeName: *const NSString;
    fn CTLineCreateWithAttributedString(string: Id) -> Id;
    fn CTLineGetTypographicBounds(
        line: Id,
        ascent: *mut f64,
        descent: *mut f64,
        leading: *mut f64,
    ) -> f64;
    fn CTLineDraw(line: Id, context: Id);
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGContextSetTextPosition(context: Id, x: f64, y: f64);
}

unsafe fn metrics(line: Id) -> (f64, f64, f64) {
    let (mut a, mut d) = (0., 0.);
    let width = CTLineGetTypographicBounds(line, &mut a, &mut d, null_mut());
    (width, a, d)
}
static ATTRIBUTES: u8 = 0;
const RETAIN_NONATOMIC: usize = 1;

fn caption_class() -> &'static AnyClass {
    extern "C" fn draw(view: Id, _: Sel, _: NSRect) {
        unsafe {
            let line = get(view, &LINE);
            if line.is_null() {
                return;
            }
            let (width, ascent, descent) = metrics(line);
            let bounds: NSRect = msg_send![view, bounds];
            let graphics: Id = msg_send![class!(NSGraphicsContext), currentContext];
            let context: Id = msg_send![graphics, CGContext];
            let ink: Id = msg_send![class!(NSColor), controlTextColor];
            let _: () = msg_send![ink, setFill];
            CGContextSetTextPosition(
                context,
                ((bounds.size.width - width) / 2.).floor(),
                ((bounds.size.height - ascent + descent) / 2.).floor(),
            );
            CTLineDraw(line, context);
        }
    }
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut c = ClassBuilder::new(c"OnbitButtonCaption", class!(NSView)).unwrap();
        c.add_method(sel!(drawRect:), draw as extern "C" fn(Id, Sel, NSRect));
        c.add_method(
            sel!(hitTest:),
            pass_through as extern "C" fn(Id, Sel, NSPoint) -> Id,
        );
        c.register()
    })
}

pub(super) unsafe fn update(button: Id, title: &NSString, fixed: bool) {
    let mut caption = get(button, &CAPTION);
    let bounds: NSRect = msg_send![button, bounds];
    if fixed {
        let attrs: Id = if caption.is_null() {
            let ink: Id = msg_send![class!(NSNumber),numberWithBool:true];
            let face: Id = msg_send![button, font];
            let values = [ink, face];
            let keys = [
                kCTForegroundColorFromContextAttributeName,
                NSFontAttributeName,
            ];
            msg_send![class!(NSDictionary),dictionaryWithObjects:values.as_ptr(),forKeys:keys.as_ptr(),count:2_usize]
        } else {
            get(caption, &ATTRIBUTES)
        };
        // Shape once, then paint exactly the line used for the fit check.
        let alloc: Id = msg_send![class!(NSAttributedString), alloc];
        let string: Id = msg_send![alloc,initWithString:title,attributes:attrs];
        let line = Retained::<Obj>::from_raw(CTLineCreateWithAttributedString(string)).unwrap();
        let _: () = msg_send![string, release];
        let raw = Retained::as_ptr(&line).cast_mut();
        let (width, ascent, descent) = metrics(raw);
        if width + 28. <= bounds.size.width && ascent + descent <= bounds.size.height {
            if caption.is_null() {
                caption = make(caption_class(), bounds);
                set(caption, &ATTRIBUTES, attrs, RETAIN_NONATOMIC);
                let _: () = msg_send![caption,setAccessibilityElement:false];
                let _: () = msg_send![caption,setWantsLayer:true];
                let _: () = msg_send![button,setTitle:&*ns("")];
                let _: () = msg_send![button,addSubview:caption];
                set(button, &CAPTION, caption, RETAIN_NONATOMIC);
            }
            set(caption, &LINE, raw, RETAIN_NONATOMIC);
            let _: () = msg_send![caption,setNeedsDisplay:true];
            let _: () = msg_send![button,setAccessibilityTitle:title];
            return;
        }
    }
    // AppKit owns clipping, truncation and multiline layout.
    if !caption.is_null() {
        let _: () = msg_send![caption, removeFromSuperview];
        set(button, &CAPTION, null_mut(), RETAIN_NONATOMIC);
        let _: () = msg_send![button,setAccessibilityTitle:null_mut::<Obj>()];
    }
    let _: () = msg_send![button,setTitle:title];
}

pub(super) unsafe fn enabled(button: Id, enabled: bool) {
    let caption = get(button, &CAPTION);
    if !caption.is_null() {
        let alpha = if enabled { 1_f64 } else { 0.5 };
        let _: () = msg_send![caption,setAlphaValue:alpha];
    }
}

#[test]
fn updates_keep_one_pass_through_caption_and_restore_long_titles() {
    autoreleasepool(|_| unsafe {
        let button = make(class!(NSButton), frame(0., 0., 180., 32.));
        let _: () = msg_send![button,setFont:font(Style::Body)];
        update(button, &ns("첫 번째"), true);
        let caption = get(button, &CAPTION);
        assert!(!caption.is_null());
        for n in 0..20 {
            let value = format!("횟수 {n}");
            update(button, &ns(&value), true);
            assert_eq!(caption, get(button, &CAPTION));
            let name: *const NSString = msg_send![button, accessibilityTitle];
            assert_eq!((*name).to_string(), value);
        }
        let hit: Id = msg_send![caption,hitTest:NSPoint::new(5.,5.)];
        assert!(hit.is_null());
        enabled(button, false);
        let alpha: f64 = msg_send![caption, alphaValue];
        assert_eq!(alpha, 0.5);
        let long = "길이가 긴 문장입니다. ".repeat(20);
        update(button, &ns(&long), true);
        assert!(get(button, &CAPTION).is_null());
        let actual: *const NSString = msg_send![button, title];
        assert_eq!((*actual).to_string(), long);
    });
}
