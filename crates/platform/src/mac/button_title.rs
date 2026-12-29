//! A changing caption does not change a button's allocation. Keep AppKit's
//! native bezel, target, hit testing, focus and AX element, and invalidate
//! only the caption instead of laying out the entire button on every frame.
use super::*;
use pointer::{objc_getAssociatedObject as get, objc_setAssociatedObject as set};
use std::sync::OnceLock;

static CAPTION: u8 = 0;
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
#[repr(C)]
#[derive(Clone, Copy)]
struct Matrix([f64; 6]);
unsafe extern "C" {
    fn CGContextGetTextMatrix(context: Id) -> Matrix;
    fn CGContextSetTextMatrix(context: Id, matrix: Matrix);
    fn CGContextSaveGState(context: Id);
    fn CGContextRestoreGState(context: Id);
}

/// Keep the complete shaped line. The caller keys it on the attributed
/// title, geometry, font, appearance, direction and display scale.
#[derive(Clone)]
pub(super) struct RowLine {
    line: Retained<Obj>,
    baseline: f64,
    width: f64,
}

pub(super) unsafe fn row_line(title: Id, rect: NSRect) -> Option<RowLine> {
    let line = Retained::<Obj>::from_raw(CTLineCreateWithAttributedString(title))?;
    let (w, a, d) = metrics(Retained::as_ptr(&line).cast_mut());
    if w > rect.size.width || a + d > rect.size.height {
        return None;
    }
    Some(RowLine {
        line,
        baseline: rect.origin.y + a.ceil(),
        width: w,
    })
}

/// NSButton draws into a flipped view. Core Text uses an upward y axis.
/// The text matrix is not part of the saved graphics state.
pub(super) unsafe fn draw_row(row: &RowLine, rect: NSRect) {
    let ns: Id = msg_send![class!(NSGraphicsContext), currentContext];
    let context: Id = msg_send![ns, CGContext];
    let line = Retained::as_ptr(&row.line).cast_mut();
    let matrix = CGContextGetTextMatrix(context);
    CGContextSaveGState(context);
    CGContextSetTextMatrix(
        context,
        Matrix([1., 0., 0., -1., rect.origin.x, row.baseline]),
    );
    CTLineDraw(line, context);
    CGContextRestoreGState(context);
    CGContextSetTextMatrix(context, matrix);
}

static ATTRIBUTES: u8 = 0;
const RETAIN_NONATOMIC: usize = 1;

// Keep words intact for shaping. Individual figures can change separately in
// clocks, percentages, file counts and measurements. Preserve complete runs
// for bidirectional text, combining marks, ligatures and emoji.
fn fragments(s: &str) -> Vec<&str> {
    if !s
        .chars()
        .all(|c| c.is_ascii_graphic() || c == ' ' || matches!(c, '가'..='힣'|'一'..='鿿'))
    {
        return vec![s];
    }
    let mut parts = Vec::new();
    for word in s.split_inclusive(' ') {
        if word.bytes().all(|c| c.is_ascii_digit() || c == b' ') {
            parts.extend((0..word.len()).map(|i| &word[i..i + 1]));
        } else {
            parts.push(word);
        }
    }
    if parts.len() > 16 { vec![s] } else { parts }
}

#[test]
fn preserves_text_boundaries() {
    for s in [
        "온도 42 °C",
        "A  test",
        "한글 123",
        "العربية 123",
        "🇰🇷 34",
        "e\u{301} 12",
    ] {
        assert_eq!(fragments(s).concat(), s);
    }
    assert_eq!(fragments("시계 12"), ["시계 ", "1", "2"]);
    assert_eq!(fragments("العربية 123"), ["العربية 123"]);
}
use std::{collections::HashMap, rc::Rc};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: *const std::ffi::c_void;
    fn CGColorSpaceCreateWithName(name: *const std::ffi::c_void) -> *mut std::ffi::c_void;
    fn CGBitmapContextCreate(
        data: *mut u8,
        width: usize,
        height: usize,
        bits: usize,
        row: usize,
        space: *mut std::ffi::c_void,
        info: u32,
    ) -> *mut std::ffi::c_void;
    fn CGBitmapContextCreateImage(context: Id) -> Id;
    fn CGContextScaleCTM(context: Id, x: f64, y: f64);
}

// Keep the ink and a small overhang, not the full width of a table column.
// Both the cell's inset and baseline are in points.
pub(super) unsafe fn row_image(row: &RowLine, rect: NSRect, scale: f64) -> Option<Retained<Obj>> {
    let line = Retained::as_ptr(&row.line).cast_mut();
    let width = (row.width.ceil() + 8.).min(rect.size.width + 4.);
    let (w, h) = (
        (width * scale) as usize,
        (rect.size.height * scale) as usize,
    );
    if w == 0 || h == 0 || w.saturating_mul(h) > 262144 {
        return None;
    }
    let space = Retained::<Obj>::from_raw(CGColorSpaceCreateWithName(kCGColorSpaceSRGB).cast())?;
    // kCGImageAlphaPremultipliedLast
    let bitmap = Retained::<Obj>::from_raw(
        CGBitmapContextCreate(
            null_mut(),
            w,
            h,
            8,
            0,
            Retained::as_ptr(&space).cast_mut().cast(),
            1,
        )
        .cast(),
    )?;
    let raw = Retained::as_ptr(&bitmap).cast_mut();
    CGContextScaleCTM(raw, scale, scale);
    CGContextSetTextPosition(raw, rect.origin.x, rect.size.height - row.baseline);
    CTLineDraw(line, raw);
    Retained::from_raw(CGBitmapContextCreateImage(raw))
}

struct Tile {
    line: Retained<Obj>,
    width: f64,
    ascent: f64,
    descent: f64,
    pixels: std::cell::OnceCell<Retained<Obj>>,
}

impl Tile {
    unsafe fn new(text: &str, attrs: Id) -> Option<Self> {
        let alloc: Id = msg_send![class!(NSAttributedString), alloc];
        let string: Id = msg_send![alloc,initWithString:&*ns(text),attributes:attrs];
        let line = Retained::<Obj>::from_raw(CTLineCreateWithAttributedString(string));
        let _: () = msg_send![string, release];
        let line = line?;
        let (width, ascent, descent) = metrics(Retained::as_ptr(&line).cast_mut());
        Some(Self {
            line,
            width,
            ascent,
            descent,
            pixels: Default::default(),
        })
    }

    unsafe fn image(&self, scale: f64) -> Option<Id> {
        if let Some(image) = self.pixels.get() {
            return Some(Retained::as_ptr(image).cast_mut());
        }
        // An alpha mask lets AppKit supply the current text color, including
        // changes in appearance. Allow for ink outside the typographic bounds.
        let w = ((self.width.ceil() + 8.) * scale) as usize;
        let h = ((self.ascent.ceil() + self.descent.ceil() + 8.) * scale) as usize;
        if w.saturating_mul(h) > 65536 {
            return None;
        }
        let ctx = Retained::<Obj>::from_raw(
            CGBitmapContextCreate(null_mut(), w, h, 8, 0, null_mut(), 7).cast(),
        )?;
        let raw = Retained::as_ptr(&ctx).cast_mut();
        CGContextScaleCTM(raw, scale, scale);
        CGContextSetTextPosition(raw, 4., self.descent.ceil() + 4.);
        CTLineDraw(Retained::as_ptr(&self.line).cast_mut(), raw);
        let image = Retained::<Obj>::from_raw(CGBitmapContextCreateImage(raw))?;
        let ptr = Retained::as_ptr(&image).cast_mut();
        self.pixels.set(image).ok()?;
        Some(ptr)
    }
}

#[derive(Default)]
struct Layout {
    tiles: HashMap<String, Rc<Tile>>,
    layers: Vec<Retained<Obj>>,
    scale: f64,
}
thread_local! {
    static LAYOUTS:RefCell<HashMap<usize,Layout>>=RefCell::default();
}

impl Layout {
    unsafe fn prepare(
        &mut self,
        text: &str,
        attrs: Id,
        bounds: NSRect,
        scale: f64,
    ) -> Option<Vec<(Id, NSRect)>> {
        if self.scale != scale || self.tiles.len() > 32 {
            self.tiles.clear();
            self.scale = scale;
        }
        let mut runs = Vec::new();
        let (mut width, mut ascent, mut descent) = (0., 0_f64, 0_f64);
        for part in fragments(text) {
            let tile = if let Some(t) = self.tiles.get(part) {
                Rc::clone(t)
            } else {
                let tile = Rc::new(Tile::new(part, attrs)?);
                self.tiles.insert(part.into(), tile.clone());
                tile
            };
            width += tile.width;
            ascent = ascent.max(tile.ascent);
            descent = descent.max(tile.descent);
            runs.push(tile);
        }
        if width + 28. > bounds.size.width || ascent + descent > bounds.size.height {
            return None;
        }
        let mut x = (bounds.size.width - width) / 2.;
        let baseline = ((bounds.size.height - ascent + descent) / 2.).floor();
        let mut parts = Vec::new();
        for t in runs {
            let rect = frame(
                (x * scale).round() / scale - 4.,
                baseline - t.descent.ceil() - 4.,
                t.width.ceil() + 8.,
                t.ascent.ceil() + t.descent.ceil() + 8.,
            );
            parts.push((t.image(scale)?, rect));
            x += t.width;
        }
        Some(parts)
    }

    unsafe fn display(&mut self, view: Id, parts: &[(Id, NSRect)]) {
        let backing: Id = msg_send![view, layer];
        let tx = class!(CATransaction);
        let _: () = msg_send![tx, begin];
        let _: () = msg_send![tx,setDisableActions:true];
        let mut mask: Id = msg_send![backing, mask];
        if mask.is_null() {
            mask = msg_send![class!(CALayer), layer];
            let bounds: NSRect = msg_send![view, bounds];
            let _: () = msg_send![mask,setFrame:bounds];
            let _: () = msg_send![backing,setMask:mask];
        }
        while self.layers.len() < parts.len() {
            let new: Retained<Obj> = msg_send![class!(CALayer), new];
            let _: () = msg_send![mask,addSublayer:&*new];
            self.layers.push(new);
        }
        for layer in self.layers.drain(parts.len()..) {
            let _: () = msg_send![&*layer, removeFromSuperlayer];
        }
        for (layer, &(image, rect)) in self.layers.iter().zip(parts) {
            let layer = &**layer;
            let old: NSRect = msg_send![layer, frame];
            if old != rect {
                let _: () = msg_send![layer,setFrame:rect];
            }
            let contents: Id = msg_send![layer, contents];
            if contents != image {
                let _: () = msg_send![layer,setContents:image];
            }
        }
        let _: () = msg_send![tx, commit];
    }
}
fn caption_class() -> &'static AnyClass {
    extern "C" fn draw(_: Id, _: Sel, rect: NSRect) {
        unsafe {
            let ink: Id = msg_send![class!(NSColor), controlTextColor];
            let _: () = msg_send![ink, setFill];
            let _: () = msg_send![class!(NSBezierPath),fillRect:rect];
        }
    }
    extern "C" fn freed(view: Id, _: Sel) {
        let _ = LAYOUTS.try_with(|all| all.borrow_mut().remove(&(view as usize)));
        unsafe {
            let _: () = msg_send![super(view, class!(NSView)), dealloc];
        }
    }
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut c = ClassBuilder::new(c"OnbitButtonCaption", class!(NSView)).unwrap();
        c.add_method(sel!(dealloc), freed as extern "C" fn(Id, Sel));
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
    if fixed && title.len() <= 128 && !title.to_string().chars().any(|c| c as u32 > 0xffff) {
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
        let window: Id = msg_send![button, window];
        let scale = if window.is_null() {
            2.
        } else {
            msg_send![window, backingScaleFactor]
        };
        let mut layout = LAYOUTS
            .with_borrow_mut(|all| all.remove(&(caption as usize)))
            .unwrap_or_default();
        if let Some(parts) = layout.prepare(&title.to_string(), attrs, bounds, scale) {
            if caption.is_null() {
                caption = make(caption_class(), bounds);
                set(caption, &ATTRIBUTES, attrs, RETAIN_NONATOMIC);
                let _: () = msg_send![caption,setAccessibilityElement:false];
                let _: () = msg_send![caption,setWantsLayer:true];
                let _: () = msg_send![button,setTitle:&*ns("")];
                let _: () = msg_send![button,addSubview:caption];
                set(button, &CAPTION, caption, RETAIN_NONATOMIC);
            }
            layout.display(caption, &parts);
            LAYOUTS.with_borrow_mut(|all| all.insert(caption as usize, layout));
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
        // Every figure and the label are warm. Keep their actual masks.
        let current = || {
            LAYOUTS.with_borrow(|layouts| {
                let layout = &layouts[&(caption as usize)];
                let tile = &layout.tiles["횟수 "];
                (
                    Rc::as_ptr(tile),
                    Retained::as_ptr(tile.pixels.get().unwrap()),
                    layout.tiles.len(),
                )
            })
        };
        let previous = current();
        for n in 20..120 {
            update(button, &ns(&format!("횟수 {n}")), true);
            assert_eq!(previous, current());
        }
        assert_eq!(previous.2, 13); // Three words and ten digits.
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
