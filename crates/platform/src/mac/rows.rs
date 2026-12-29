//! A row list is an accessibility list around its rows. The names of the rows
//! say their place, the count and the selection.
use super::*;
use onbit_core::Gesture;

pub(super) unsafe fn announce(ui: &Ui, areas: &[scroll::Area]) {
    for (area, native) in ui.scrolls.iter().zip(areas) {
        for gesture in &ui.gestures[area.gestures.clone()] {
            let Gesture::Rows { label, .. } = gesture else {
                continue;
            };
            let _: () = msg_send![native.document,setAccessibilityElement:true];
            let _: () = msg_send![native.document,setAccessibilityRole:&*ns("AXList")];
            let _: () = msg_send![native.document,setAccessibilityLabel:&*ns(label)];
        }
    }
}

pub(super) unsafe fn recycle(
    ui: &Ui,
    old: &Ui,
    slots: &mut [Option<usize>],
    views: &[Id],
    window: Id,
) {
    let focus = std::cell::LazyCell::new(|| -> Id { msg_send![window, firstResponder] });
    crate::row_slots::recycle(ui, old, slots, |index| {
        let view = views[index];
        view == *focus || msg_send![view, isHighlighted] || msg_send![view, isAccessibilityFocused]
    });
}

pub(super) unsafe fn rebind(view: Id, ui: &Ui, i: usize) {
    let name = ns(ui.accessible_name(i));
    let _: () = msg_send![view,setAccessibilityIdentifier:&*ns(&ui.items[i].action)];
    let _: () = msg_send![view,setAccessibilityTitle:&*name];
    let _: () = msg_send![view,setAccessibilityLabel:&*name];
}

#[cfg(test)]
thread_local! {
    static SHAPED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static PAINTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Row labels are still pass-through NSTextFields, including their native
/// strings and accessibility elements. A field can draw a single fitting line
/// without allocating a second AppKit view for each label.
pub(super) fn label(ui: &Ui, index: usize, style: Style) -> &'static AnyClass {
    let item = &ui.items[index];
    if !item.centered
        && item.action.is_empty()
        && item.syntax.is_none()
        && style.custom_font().is_none()
        && matches!(style.font(), (12 | 14, false, false))
        && !item.text.contains(['\r', '\n'])
        && let Some(area) = ui.scroll_of(index)
        && ui.gestures[ui.scrolls[area].gestures.clone()]
            .iter()
            .any(|g| matches!(g, Gesture::Rows { .. }))
    {
        label_class()
    } else {
        decoration(false)
    }
}

// A recycled field can receive a different script. Keep AppKit's shaping
// and baseline for complex runs, alternate directions and truncated text.
unsafe fn simple(cell: Id, view: Id) -> bool {
    let text: Id = msg_send![cell, stringValue];
    let length: usize = msg_send![text, length];
    let mut units = [0_u16; 128];
    if length == 0 || length > units.len() {
        return false;
    }
    let _: () = msg_send![text,getCharacters:units.as_mut_ptr(),range:objc2_foundation::NSRange::new(0,length)];
    let direction: isize = msg_send![view, userInterfaceLayoutDirection];
    direction == 0
        && units[..length]
            .iter()
            .all(|&u| matches!(u, 0x20..=0x7e | 0xac00..=0xd7a3))
}

// Each native field owns at most one shaped line, including the decision
// that a title needs native truncation. Strings recycled into a different
// cell cannot inherit this field's line.
struct Label {
    title: Retained<Obj>,
    rect: NSRect,
    line: Option<button_title::RowLine>,
    pixels: RefCell<Option<(f64, Retained<Obj>)>>,
}

define_class!(
    #[unsafe(super = NSObject)]
    #[ivars = Label]
    struct OnbitRowLayout;
);

static LAYOUT: u8 = 0;

unsafe fn cached(view: Id) -> Option<Retained<OnbitRowLayout>> {
    Retained::retain(pointer::objc_getAssociatedObject(view, &LAYOUT).cast())
}

unsafe fn layout(view: Id, rect: NSRect) -> Option<button_title::RowLine> {
    use objc2::AnyThread;
    #[cfg(feature = "diagnostics")]
    let _lookup = list_measure::span("row_lookup");
    let cell: Id = msg_send![view, cell];
    if !simple(cell, view) {
        pointer::objc_setAssociatedObject(view, &LAYOUT, null_mut(), 1);
        return None;
    }
    let title: Id = msg_send![cell, attributedStringValue];
    // Copy the key: AppKit can mutate its own attributed string in place.
    // Bounds and attributes determine the fit in points at both 1x and 2x.
    if let Some(last) = cached(view)
        && last.ivars().rect == rect
        && msg_send![&*last.ivars().title, isEqualToAttributedString:title]
    {
        return last.ivars().line.clone();
    }
    #[cfg(feature = "diagnostics")]
    let _shape = list_measure::span("row_shape");
    #[cfg(test)]
    SHAPED.set(SHAPED.get() + 1);
    let line = button_title::row_line(title, rect);
    let title: Retained<Obj> = msg_send![title, copy];
    let next = OnbitRowLayout::alloc().set_ivars(Label {
        title,
        rect,
        line: line.clone(),
        pixels: RefCell::default(),
    });
    let next: Retained<OnbitRowLayout> = msg_send![super(next), init];
    // OBJC_ASSOCIATION_RETAIN_NONATOMIC. A recycled label owns its current
    // line only until its content changes or it leaves the hierarchy.
    pointer::objc_setAssociatedObject(view, &LAYOUT, Retained::as_ptr(&next).cast_mut().cast(), 1);
    line
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    static kCAGravityLeft: *const NSString;
}

unsafe fn text_rect(view: Id) -> NSRect {
    let mut rect: NSRect = msg_send![view, bounds];
    rect.origin.x += 2.;
    rect.size.width -= 4.;
    rect
}

unsafe fn update_contents(view: Id) -> Option<()> {
    let layer: Id = msg_send![view, layer];
    if layer.is_null() {
        return None;
    }
    let scale: f64 = msg_send![layer, contentsScale];
    let rect = text_rect(view);
    let line = layout(view, rect)?;
    let owner = cached(view)?;
    let pixels = &owner.ivars().pixels;
    if pixels.borrow().as_ref().is_none_or(|(s, _)| *s != scale) {
        #[cfg(feature = "diagnostics")]
        let _paint = list_measure::span("row_pixels");
        let image = button_title::row_image(&line, rect, scale)?;
        pixels.replace(Some((scale, image)));
        #[cfg(test)]
        PAINTED.set(PAINTED.get() + 1);
    }
    let image = pixels.borrow().as_ref()?.1.clone();
    let contents: Id = msg_send![layer, contents];
    if contents != Retained::as_ptr(&image).cast_mut() {
        // Left alignment keeps the image at its intrinsic pixel size.
        let _: () = msg_send![layer, setContentsGravity:kCAGravityLeft];
        let _: () = msg_send![layer, setContents:&*image];
    }
    Some(())
}

pub(super) fn label_class() -> &'static AnyClass {
    // Keep AppKit's drawing path whenever it must shape or truncate the
    // title itself. A recycled field may switch paths in either direction.
    extern "C" fn wants(view: Id, _: Sel) -> objc2::runtime::Bool {
        unsafe {
            let parent: Id = msg_send![view, superview];
            let rect = text_rect(view);
            objc2::runtime::Bool::new(
                !parent.is_null()
                    && rect.size.width > 0.
                    && rect.size.height > 0.
                    && layout(view, rect).is_some(),
            )
        }
    }

    extern "C" fn update(view: Id, _: Sel) {
        unsafe {
            #[cfg(feature = "diagnostics")]
            let _draw = list_measure::span("row_label");
            if update_contents(view).is_none() {
                let _: () = msg_send![super(view, decoration(false)), updateLayer];
            }
        }
    }

    extern "C" fn moved(view: Id, _: Sel) {
        unsafe {
            let _: () = msg_send![super(view, decoration(false)), viewDidMoveToSuperview];
            let parent: Id = msg_send![view, superview];
            if parent.is_null() {
                pointer::objc_setAssociatedObject(view, &LAYOUT, null_mut(), 1);
            }
        }
    }
    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitRowLabel", decoration(false)).unwrap();
        cls.add_method(
            sel!(wantsUpdateLayer),
            wants as extern "C" fn(Id, Sel) -> objc2::runtime::Bool,
        );
        cls.add_method(sel!(updateLayer), update as extern "C" fn(Id, Sel));
        cls.add_method(
            sel!(viewDidMoveToSuperview),
            moved as extern "C" fn(Id, Sel),
        );
        cls.register()
    })
}

#[test]
fn only_the_current_fitting_line_can_survive_a_row_update() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let bounds = frame(0., 0., 184., 19.);
        let parent = make(class!(NSView), bounds);
        let view = make(label_class(), bounds);
        let rect = text_rect(view);
        let _: () = msg_send![parent, addSubview:view];
        let _: () = msg_send![view, setFont:font(Style::Body)];
        let _: () = msg_send![view, setTextColor:color(0x111111)];
        let _: () = msg_send![view, setStringValue:&*ns("File 132")];
        // AppKit may already have requested the layer during setup.
        pointer::objc_setAssociatedObject(view, &LAYOUT, null_mut(), 1);
        let before = SHAPED.get();
        for _ in 0..8 {
            assert!(layout(view, rect).is_some());
        }
        assert_eq!(SHAPED.get(), before + 1);
        let old = objc2::rc::Weak::from_retained(&cached(view).unwrap());
        let _: () = msg_send![view, setStringValue:&*ns("문서 133")];
        assert!(layout(view, rect).is_some());
        assert!(old.load().is_none());
        let _: () = msg_send![view, setTextColor:color(0xdddddd)];
        assert!(layout(view, rect).is_some());
        let _: () = msg_send![view, setFont:font(Style::Muted)];
        assert!(layout(view, rect).is_some());
        let clipped = frame(2., 0., 12., 19.);
        assert!(layout(view, clipped).is_none());
        assert!(layout(view, clipped).is_none());
        assert_eq!(SHAPED.get(), before + 5);
        let _: () = msg_send![view, setStringValue:&*ns("🐈")];
        assert!(layout(view, rect).is_none());
        assert!(cached(view).is_none());
        let _: () = msg_send![view, setStringValue:&*ns("File 134")];
        assert!(layout(view, rect).is_some());
        let last = objc2::rc::Weak::from_retained(&cached(view).unwrap());
        let _: () = msg_send![view, removeFromSuperview];
        assert!(last.load().is_none());
        assert!(cached(view).is_none());
    });
}

#[test]
fn row_label_pixels_match_the_native_field() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        for (text, style, w, h, direct) in [
            ("File 123", Style::Body, 190., 19., true),
            ("File 10420", Style::Body, 620., 19., true),
            ("88 KB", Style::Body, 110., 19., true),
            ("Document 32", Style::Muted, 190., 17., true),
            ("321 KB", Style::Body, 110., 19., true),
            ("Letters AVgj_yK", Style::Body, 210., 19., true),
            ("문서 115", Style::Muted, 180., 17., true),
            ("한글 Text 1", Style::Body, 218., 19., true),
            ("표시 304", Style::Body.colored(0xe1e5e8), 218., 19., true),
            ("🐈 녹색", Style::Body, 218., 19., false),
            ("مرحبا", Style::Body, 218., 19., false),
            ("A", Style::Body, 10., 7., false),
            ("File 456", Style::Body, 28., 19., false),
        ] {
            for scale in [1, 2] {
                let bounds = frame(0., 0., w, h);
                let raster = |cls: &'static AnyClass, recycle: bool| {
                    let scroll = make(class!(NSScrollView), bounds);
                    let root = make(class!(NSView), bounds);
                    let _: () = msg_send![scroll,setDrawsBackground:false];
                    let _: () = msg_send![scroll,setDocumentView:root];

                    let v = make(cls, bounds);
                    let _: () = msg_send![v,setWantsLayer:true];
                    let fixed: Id = msg_send![class!(NSAppearance),appearanceNamed:&*ns("NSAppearanceNameAqua")];
                    let _: () = msg_send![v,setAppearance:fixed];
                    let _: () = msg_send![v,setEditable:false];
                    let _: () = msg_send![v,setSelectable:false];
                    let _: () = msg_send![v,setBordered:false];
                    let _: () = msg_send![v,setDrawsBackground:false];
                    let _: () = msg_send![v,setStringValue:&*ns(text)];
                    let _: () = msg_send![v,setFont:font(style)];
                    let _: () = msg_send![v,setTextColor:color(style.rgb())];
                    let _: () = msg_send![v,setLineBreakMode:4_isize];
                    let cell: Id = msg_send![v, cell];
                    let _: () = msg_send![cell,setUsesSingleLineMode:true];
                    let _: () = msg_send![root,addSubview:v];
                    let probe: Id = msg_send![v,bitmapImageRepForCachingDisplayInRect:bounds];
                    let px: isize = msg_send![probe, pixelsWide];
                    let factor = f64::from(scale) * w / px as f64;
                    let rect = frame(0., 0., w * factor, h * factor);
                    let bitmap: Id = msg_send![v,bitmapImageRepForCachingDisplayInRect:rect];
                    let _: () = msg_send![bitmap,setSize:bounds.size];
                    let data: *mut u8 = msg_send![bitmap, bitmapData];
                    let stride: usize = msg_send![bitmap, bytesPerRow];
                    let high: usize = msg_send![bitmap, pixelsHigh];
                    data.write_bytes(0, stride * high);
                    // Inspect the layer tree. cacheDisplayInRect: also calls the
                    // standard field's drawRect: on top of its live label subview.
                    let ctx: Id = msg_send![class!(NSGraphicsContext),graphicsContextWithBitmapImageRep:bitmap];
                    let cg: Id = msg_send![ctx, CGContext];
                    let _: () = msg_send![scroll,setWantsLayer:true];
                    if recycle {
                        let previous = if direct { "🐈" } else { "Hi" };
                        let _: () = msg_send![v,setStringValue:&*ns(previous)];
                        let _: () = msg_send![scroll, layoutSubtreeIfNeeded];
                        let _: () = msg_send![v, setNeedsDisplay:true];
                        let _: () = msg_send![v, displayIfNeeded];
                        let _: () = msg_send![v,setStringValue:&*ns(text)];
                    }
                    let _: () = msg_send![scroll, layoutSubtreeIfNeeded];
                    let _: () = msg_send![v, setNeedsDisplay:true];
                    let _: () = msg_send![v, displayIfNeeded];
                    let layer: Id = msg_send![v, layer];
                    let _: () = msg_send![layer,setContentsScale:f64::from(scale)];
                    let _: () = msg_send![layer, setNeedsDisplay];
                    let _: () = msg_send![layer, displayIfNeeded];
                    let subviews: Id = msg_send![v, subviews];
                    let n: usize = msg_send![subviews, count];
                    for i in 0..n {
                        let child: Id = msg_send![subviews,objectAtIndex:i];
                        let child_layer: Id = msg_send![child, layer];
                        if !child_layer.is_null() {
                            let _: () = msg_send![child_layer,setContentsScale:f64::from(scale)];
                            let _: () = msg_send![child_layer, setNeedsDisplay];
                            let _: () = msg_send![child_layer, displayIfNeeded];
                        }
                    }
                    let before = SHAPED.get();
                    let paints = PAINTED.get();
                    // Exposing the same label again must not reshape its text.
                    let _: () = msg_send![layer, setNeedsDisplay];
                    let _: () = msg_send![layer, displayIfNeeded];
                    assert_eq!(SHAPED.get(), before);
                    assert_eq!(
                        PAINTED.get(),
                        paints,
                        "unchanged pixels at {scale}x: {text}"
                    );
                    let _: () = msg_send![layer,renderInContext:cg];
                    std::slice::from_raw_parts(data, stride * high).to_vec()
                };
                let native = raster(decoration(false), false);
                let before = PAINTED.get();
                let row = raster(label_class(), false);
                assert_eq!(PAINTED.get() != before, direct, "{text} at {scale}x");
                assert!(native.iter().any(|&x| x != 0));
                assert!(native == row, "{text} at {scale}x");
                assert!(
                    native == raster(label_class(), true),
                    "recycled {text} at {scale}x"
                );
            }
        }
    });
}
