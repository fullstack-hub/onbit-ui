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

/// Row captions are fixed, non-interactive text. Keep the native field
/// cell for layout, drawing and truncation, without a second label view or
/// an independently rendered Core Text bitmap on the same control.
pub(super) unsafe fn configure(view: Id) {
    let target = if msg_send![view, isMemberOfClass:label_class()] {
        let _: () = msg_send![view,setAccessibilityElement:true];
        let _: () = msg_send![view,setAccessibilityRole:&*ns("AXStaticText")];
        let _: () = msg_send![view,setWantsLayer:true];
        // Since macOS 14, an unclipped control can receive the entire
        // viewport as its dirty rect on every scroll. A static row label
        // never draws outside its frame.
        let _: () = msg_send![view,setClipsToBounds:true];
        msg_send![view, cell]
    } else {
        view
    };
    let _: () = msg_send![target,setEditable:false];
    let _: () = msg_send![target,setSelectable:false];
    let _: () = msg_send![target,setBordered:false];
    let _: () = msg_send![target,setDrawsBackground:false];
}

pub(super) fn label_class() -> &'static AnyClass {
    extern "C" fn cell_class(_: &AnyClass, _: Sel) -> &'static AnyClass {
        class!(NSTextFieldCell)
    }
    extern "C" fn flipped(_: Id, _: Sel) -> objc2::runtime::Bool {
        objc2::runtime::Bool::YES
    }
    extern "C" fn no_focus(_: Id, _: Sel) -> objc2::runtime::Bool {
        objc2::runtime::Bool::NO
    }
    extern "C" fn value(view: Id, _: Sel) -> Id {
        unsafe { msg_send![view, stringValue] }
    }
    extern "C" fn text_color(view: Id, _: Sel, color: Id) {
        unsafe {
            let cell: Id = msg_send![view, cell];
            let _: () = msg_send![cell,setTextColor:color];
            let _: () = msg_send![view,setNeedsDisplay:true];
        }
    }
    #[cfg(any(test, feature = "diagnostics"))]
    extern "C" fn draw(view: Id, _: Sel, rect: NSRect) {
        unsafe {
            #[cfg(test)]
            PAINTED.set(PAINTED.get() + 1);
            #[cfg(feature = "diagnostics")]
            let _draw = list_measure::span("row_label");
            let _: () = msg_send![super(view, class!(NSControl)), drawRect:rect];
        }
    }

    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitRowLabel", class!(NSControl)).unwrap();
        cls.add_class_method(sel!(cellClass), cell_class as extern "C" fn(_, _) -> _);
        cls.add_method(sel!(isFlipped), flipped as extern "C" fn(Id, Sel) -> _);
        cls.add_method(
            sel!(acceptsFirstResponder),
            no_focus as extern "C" fn(Id, Sel) -> _,
        );
        cls.add_method(
            sel!(accessibilityValue),
            value as extern "C" fn(Id, Sel) -> Id,
        );
        cls.add_method(
            sel!(setTextColor:),
            text_color as extern "C" fn(Id, Sel, Id),
        );
        cls.add_method(
            sel!(hitTest:),
            pass_through as extern "C" fn(Id, Sel, NSPoint) -> Id,
        );
        #[cfg(any(test, feature = "diagnostics"))]
        cls.add_method(sel!(drawRect:), draw as extern "C" fn(Id, Sel, NSRect));
        cls.register()
    })
}

#[cfg(test)]
thread_local! {
    pub(super) static PAINTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn a_recycled_row_label_is_static_text_and_leaves_input_to_its_row() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let bounds = frame(0., 0., 184., 19.);
        let parent = make(class!(NSView), bounds);
        let view = make(label_class(), bounds);
        configure(view);
        let _: () = msg_send![parent, addSubview:view];
        let _: () = msg_send![view, setFont:font(Style::Body)];
        for text in ["File 1", "문서 2", "🙂", "File 3"] {
            let _: () = msg_send![view, setStringValue:&*ns(text)];
            let _: () = msg_send![parent, layoutSubtreeIfNeeded];
            let role: *const NSString = msg_send![view, accessibilityRole];
            let value: *const NSString = msg_send![view, accessibilityValue];
            let element: bool = msg_send![view, isAccessibilityElement];
            let hit: Id = msg_send![view,hitTest:NSPoint::new(8.,8.)];
            let focus: bool = msg_send![view, acceptsFirstResponder];
            assert!(element && hit.is_null() && !focus);
            assert!(!role.is_null() && !value.is_null());
            assert_eq!((*role).to_string(), "AXStaticText");
            assert_eq!((*value).to_string(), text);
            let children: Id = msg_send![view, subviews];
            let count: usize = msg_send![children, count];
            assert_eq!(count, 0);
        }
    });
}

#[test]
fn moving_a_static_row_label_keeps_its_pixels_until_the_text_or_color_changes() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let bounds = frame(0., 0., 184., 19.);
        let parent = make(class!(NSView), frame(0., 0., 400., 300.));
        let view = make(label_class(), bounds);
        let _: () = msg_send![parent,setWantsLayer:true];
        configure(view);
        let _: () = msg_send![view,setFont:font(Style::Body)];
        let _: () = msg_send![view,setTextColor:color(0x101010)];
        let _: () = msg_send![view,setStringValue:&*ns("File 1")];
        let _: () = msg_send![parent,addSubview:view];
        let layer: Id = msg_send![view, layer];
        let draw = || {
            let _: () = msg_send![parent, layoutSubtreeIfNeeded];
            let _: () = msg_send![view, displayIfNeeded];
            let _: () = msg_send![layer, displayIfNeeded];
            PAINTED.get()
        };
        let start = PAINTED.get();
        let painted = draw();
        assert!(painted > start);
        for i in 1..=8 {
            let _: () = msg_send![view,setFrameOrigin:NSPoint::new(0.,(i*20).into())];
            assert_eq!(draw(), painted);
        }
        let _: () = msg_send![view,setStringValue:&*ns("File 2")];
        let changed = draw();
        assert!(changed > painted);
        let _: () = msg_send![view,setTextColor:color(0xf0f0f0)];
        assert!(draw() > changed);
    });
}

#[test]
fn row_label_pixels_match_the_native_field() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        for (text, style, w, h, simple) in [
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
                    configure(v);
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
                        let previous = if simple { "🐈" } else { "Hi" };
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
                    let _: () = msg_send![layer,renderInContext:cg];
                    std::slice::from_raw_parts(data, stride * high).to_vec()
                };
                let native = raster(decoration(false), false);
                let row = raster(label_class(), false);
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
