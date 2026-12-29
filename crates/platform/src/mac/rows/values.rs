//! A narrow, independent value above an icon already has its own layer.
//! Let AppKit draw its native cell directly into one small backing store,
//! instead of rebuilding a display list and a cropped child layer each time.
//! Stacked captions start out sharing one layer. Give small, changing
//! captions their own backing store when the list recycles them.
use super::*;

// drawInContext: takes an opaque Core Graphics pointer, not an object.
#[repr(C)]
struct Context([u8; 0]);
unsafe impl objc2::encode::RefEncode for Context {
    const ENCODING_REF: objc2::encode::Encoding =
        objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("CGContext", &[]));
}

#[cfg(test)]
thread_local! { static DIRECT: std::cell::Cell<usize> = const {std::cell::Cell::new(0)}; }

extern "C" fn draw(layer: Id, _: Sel, context: *mut Context) {
    unsafe {
        // AppKit installs the source view as delegate. Keep all cell, focus
        // and accessibility state on it and paint only a fitting plain line.
        if MainThreadMarker::new().is_some() && !context.is_null() {
            let view: Id = msg_send![layer, delegate];
            if !view.is_null()
                && msg_send![view,isMemberOfClass:static_text::label_class()]
                && in_row(view)
                && static_text::draw_caption(view, context.cast())
            {
                #[cfg(test)]
                DIRECT.set(DIRECT.get() + 1);
                return;
            }
        }
        let _: () = msg_send![super(layer,class!(CALayer)),drawInContext:context];
    }
}

const PENDING: &std::ffi::CStr = c"onbitRowPending";

// Only OnbitRowValueLayer instances have this byte. Reads and writes are
// confined to the main thread during AppKit mounting and scrolling.
unsafe fn pending(layer: Id) -> *mut u8 {
    static IVAR: std::sync::OnceLock<&objc2::runtime::Ivar> = std::sync::OnceLock::new();
    IVAR.get_or_init(|| {
        value_class()
            .instance_variable(PENDING)
            .expect("row value layer pending flag")
    })
    .load_ptr::<u8>(&*layer)
}

fn value_class() -> &'static AnyClass {
    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| {
        let mut cls = ClassBuilder::new(c"OnbitRowValueLayer", class!(CALayer)).unwrap();
        unsafe {
            cls.add_ivar::<u8>(PENDING);
            cls.add_method(
                sel!(drawInContext:),
                draw as extern "C" fn(Id, Sel, *mut Context),
            );
        }
        cls.register()
    })
}

unsafe fn in_row(view: Id) -> bool {
    let parent: Id = msg_send![view, superview];
    !parent.is_null() && msg_send![parent,isKindOfClass:row_group()]
}

// Let AppKit crop oversized captions. Limit each new 32-bit backing
// store to 256 KiB at 2x.
unsafe fn compact_caption(view: Id, size: NSSize) -> bool {
    if size.height > 32. || size.width * size.height > 16_384. {
        return false;
    }
    let parent: Id = msg_send![view, superview];
    if parent.is_null() || !msg_send![parent,isMemberOfClass:captions()] {
        return false;
    }
    // A detached hierarchy can be captured at any scale.
    let window: Id = msg_send![view, window];
    !window.is_null()
}

pub(in crate::mac) unsafe fn is_value(layer: Id) -> bool {
    !layer.is_null() && msg_send![layer,isMemberOfClass:value_class()]
}

unsafe fn value_layer(view: Id) -> Option<Id> {
    let layer: Id = msg_send![view, layer];
    is_value(layer).then_some(layer)
}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    static kCAContentsFormatRGBA8Uint: Id;
}

unsafe fn scale(view: Id, layer: Id) {
    // AppKit can reset the layer format on attachment and scale changes.
    // These plain row captions use 8-bit sRGB ink, including the fallback
    // through the native text cell. Avoid evaluating every new line for HDR.
    let _: () = msg_send![layer,setContentsFormat:kCAContentsFormatRGBA8Uint];
    let window: Id = msg_send![view, window];
    if !window.is_null() {
        let scale: f64 = msg_send![window, backingScaleFactor];
        let _: () = msg_send![layer,setContentsScale:scale];
    }
    let _: () = msg_send![layer, setNeedsDisplay];
}

pub(super) unsafe fn restore(view: Id) {
    if let Some(layer) = value_layer(view) {
        *pending(layer) = 0;
        scale(view, layer);
    }
}

pub(in crate::mac) unsafe fn register(cls: &mut ClassBuilder) {
    extern "C" fn backing(view: Id, _: Sel) -> Id {
        unsafe {
            let bounds: NSRect = msg_send![view, bounds];
            let parent: Id = msg_send![view, superview];
            let narrow = bounds.size.width <= 192.
                && bounds.size.height <= 32.
                && !parent.is_null()
                && msg_send![parent, isMemberOfClass:row_group()];
            if narrow || compact_caption(view, bounds.size) {
                let layer: Id = msg_send![value_class(), layer];
                let _: () = msg_send![layer,setNeedsDisplayOnBoundsChange:true];
                scale(view, layer);
                layer
            } else {
                msg_send![super(view, class!(NSControl)), makeBackingLayer]
            }
        }
    }
    extern "C" fn moved(view: Id, _: Sel) {
        unsafe {
            let _: () = msg_send![super(view, class!(NSControl)), viewDidMoveToWindow];
            restore(view);
        }
    }
    extern "C" fn changed(view: Id, _: Sel) {
        unsafe {
            let _: () = msg_send![
                super(view, class!(NSControl)),
                viewDidChangeBackingProperties
            ];
            restore(view);
        }
    }
    cls.add_method(
        sel!(makeBackingLayer),
        backing as extern "C" fn(Id, Sel) -> Id,
    );
    cls.add_method(sel!(viewDidMoveToWindow), moved as extern "C" fn(Id, Sel));
    cls.add_method(
        sel!(viewDidChangeBackingProperties),
        changed as extern "C" fn(Id, Sel),
    );
}

// The column initially lets static labels share a backing store above
// the icon. Once every label owns a layer, the empty column only adds a
// second subtree to move and invalidate on every scroll. Its coordinate
// space and child order are the same as the row's.
unsafe fn flatten_column(view: Id) {
    let column: Id = msg_send![view, superview];
    if column.is_null() || !msg_send![column,isMemberOfClass:captions()] {
        return;
    }
    let group: Id = msg_send![column, superview];
    if group.is_null() || !msg_send![group,isMemberOfClass:row_group()] {
        return;
    }
    let labels: Id = msg_send![column, subviews];
    let count: usize = msg_send![labels, count];
    let child = |index: usize| -> Id { msg_send![labels,objectAtIndex:index] };
    if !(0..count).all(|i| value_layer(child(i)).is_some()) {
        return;
    }
    let siblings: Id = msg_send![group, subviews];
    let n: usize = msg_send![siblings, count];
    let mut ordered = Vec::with_capacity(n + count - 1);
    for i in 0..n {
        let sibling: Id = msg_send![siblings,objectAtIndex:i];
        if sibling == column {
            ordered.extend((0..count).map(child));
        } else {
            ordered.push(sibling);
        }
    }
    scroll::set_children(group, &ordered);
}

// The buffer is rebound in batches. Preserve the backing store of an
// attached layer until the new row actually intersects the viewport.
pub(in crate::mac) unsafe fn invalidate(view: Id) {
    // Keep static labels together. Only the changed caption needs to detach
    // from its column's display list, and only once per native view.
    let mut layer: Id = msg_send![view, layer];
    if layer.is_null() {
        let bounds: NSRect = msg_send![view, bounds];
        if !compact_caption(view, bounds.size) {
            return;
        }
        let _: () = msg_send![view,setWantsLayer:true];
        flatten_column(view);
        layer = msg_send![view, layer];
    }
    if is_value(layer) {
        if in_row(view) {
            let window: Id = msg_send![view, window];
            if window.is_null() {
                let _: () = msg_send![layer,setContents:null_mut::<Obj>()];
            } else {
                *pending(layer) = 1;
            }
        } else {
            let _: () = msg_send![layer, setNeedsDisplay];
        }
    }
}

unsafe fn expose(layer: Id) {
    let flag = pending(layer);
    if *flag != 0 {
        *flag = 0;
        // Repaint in place before AppKit exposes the recycled layer. A
        // subsequent scroll can then keep these pixels without another draw.
        let _: () = msg_send![layer, setNeedsDisplay];
        let _: () = msg_send![layer, displayIfNeeded];
    } else {
        let image: Id = msg_send![layer, contents];
        if image.is_null() {
            let _: () = msg_send![layer, setNeedsDisplay];
        }
    }
}

pub(in crate::mac) unsafe fn reveal(ui: &Ui, area: &ScrollArea, views: &[Id]) {
    if label(ui, area).is_none() {
        return;
    }
    let top = area.offset[1];
    // The model rounds the native clip height down to whole points.
    let bottom = top + f64::from(area.viewport[1]) + 1.;
    for i in area.items.clone() {
        let item = &ui.items[i];
        if !matches!(item.kind, Kind::Text(_)) {
            continue;
        }
        let [_, y, _, h] = area.relative(item.rect);
        if f64::from(y) >= bottom || f64::from(y.saturating_add(h)) <= top {
            continue;
        }
        if let Some(layer) = value_layer(views[i]) {
            expose(layer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGContextScaleCTM(context: Id, x: f64, y: f64);
        fn CGContextTranslateCTM(context: Id, x: f64, y: f64);
    }

    // Read the layer's actual content. cacheDisplayInRect: can bypass the
    // backing store and call drawRect: again, hiding a stale or blank layer.
    unsafe fn pixels(layer: Id, zoom: f64) -> Vec<u8> {
        let bounds: NSRect = msg_send![layer, bounds];
        let w = (bounds.size.width * zoom) as usize;
        let h = (bounds.size.height * zoom) as usize;
        let mut bytes = vec![0u8; 4 * w * h];
        let space: Id = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let space: *mut std::ffi::c_void = msg_send![space, CGColorSpace];
        let raw: Id =
            button_title::CGBitmapContextCreate(bytes.as_mut_ptr(), w, h, 8, 4 * w, space, 0x2002)
                .cast();
        let context = Retained::from_raw(raw).unwrap();
        // AppKit paints the row in a flipped coordinate system.
        CGContextTranslateCTM(raw, 0., h as f64);
        CGContextScaleCTM(raw, zoom, -zoom);
        let _: () = msg_send![layer,renderInContext:raw];
        drop(context);
        bytes
    }

    #[test]
    fn only_recycled_compact_captions_leave_the_shared_layer() {
        // NSWindow must be created on the main thread of the test binary.
        const MODE: &str = "ONBIT_TEST_RECYCLED_CAPTIONS";
        #[used]
        #[unsafe(link_section = "__DATA,__mod_init_func")]
        static START: extern "C" fn() = check;
        extern "C" fn check() {
            if std::env::var_os(MODE).is_none() {
                return;
            }
            autoreleasepool(|_| unsafe {
                let _: Id = msg_send![class!(NSApplication), sharedApplication];
                let column = make(captions(), frame(0., 0., 1100., 90.));
                let _: () = msg_send![column,setWantsLayer:true];
                let _: () = msg_send![column,setCanDrawSubviewsIntoLayer:true];
                let label = |width: i32, y: i32| {
                    let mut ui = Ui::default();
                    ui.text([0, y, width, 20], "File 1", Style::Body);
                    let rect = frame(0., f64::from(y), f64::from(width), 20.);
                    let v =
                        static_text::create(&ui.items[0], Style::Body, Theme::Light, rect, true);
                    let _: () = msg_send![column,addSubview:v];
                    v
                };
                let updated = label(620, 0);
                let fixed = label(620, 22);
                let wide = label(1050, 44);
                invalidate(updated);
                assert!(value_layer(updated).is_none());

                let rect = frame(0., 0., 1100., 90.);
                let alloc: Id = msg_send![class!(NSWindow), alloc];
                let win: Id = msg_send![alloc,initWithContentRect:rect,styleMask:0_usize,backing:2_usize,defer:false];
                let _owner = Retained::from_raw(win).unwrap();
                let _: () = msg_send![win,setReleasedWhenClosed:false];
                let _: () = msg_send![win,setContentView:column];
                let scale: f64 = msg_send![win, backingScaleFactor];
                let reference = label(620, 66);
                let _: () = msg_send![reference, removeFromSuperview];
                let plain = make(class!(NSView), rect);
                let _: () = msg_send![plain, addSubview: reference];
                let _: () = msg_send![reference,setWantsLayer:true];
                let native: Id = msg_send![reference, layer];
                let _: () = msg_send![native,setContentsScale:scale];
                // Exercise the first shape, the learned glyphs, another
                // script, and the native fallback for an emoji sequence.
                static_text::changing(updated);
                let mut cached = false;
                let mut painted = false;
                for name in ["File 2", "File 12", "File 2", "다음 파일", "File 🙋🏼‍♀️"]
                {
                    let before = DIRECT.get();
                    let learned = button_title::digits::USED.get();

                    for v in [updated, wide] {
                        let _: () = msg_send![v,setStringValue:&*ns(name)];
                        invalidate(v);
                    }
                    let layer = value_layer(updated).unwrap();
                    let format: Id = msg_send![layer, contentsFormat];
                    let rgba: bool = msg_send![format,isEqualToString:kCAContentsFormatRGBA8Uint];
                    assert!(rgba, "unexpected row layer format for {name}");
                    let actual: f64 = msg_send![layer, contentsScale];
                    assert_eq!(actual, scale);
                    if painted {
                        let prior: Id = msg_send![layer, contents];
                        assert!(!prior.is_null(), "lost backing store for {name}");
                    }
                    painted = true;
                    assert_eq!(*pending(layer), 1);
                    expose(layer);
                    assert_eq!(*pending(layer), 0);
                    let paints = static_text::PAINTED.get();
                    expose(layer);
                    let _: () = msg_send![layer, displayIfNeeded];
                    assert_eq!(paints, static_text::PAINTED.get());
                    let _: () = msg_send![reference,setStringValue:&*ns(name)];
                    let _: () = msg_send![reference,setNeedsDisplay:true];
                    let _: () = msg_send![native, setNeedsDisplay];
                    let _: () = msg_send![reference, displayIfNeeded];
                    let _: () = msg_send![native, displayIfNeeded];
                    let expected = pixels(native, scale);
                    assert!(expected.iter().any(|&v| v != 0));
                    assert!(expected == pixels(layer, scale), "{name}");
                    cached |= button_title::digits::USED.get() > learned;
                    assert_eq!(DIRECT.get() > before, !name.contains('🙋'), "{name}");
                    let text: *const NSString = msg_send![updated, accessibilityValue];
                    assert_eq!((*text).to_string(), name);
                    assert!(value_layer(fixed).is_none());
                    assert!(value_layer(wide).is_none());
                }
                assert!(cached, "the repeated number should use measured glyphs");
                let _: () = msg_send![win,setContentView:null_mut::<Obj>()];
                let _: () = msg_send![win, close];
            });
            std::process::exit(0);
        }
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env(MODE, "1")
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn direct_layer_matches_the_native_backing_across_scale_and_text_changes() {
        autoreleasepool(|_| unsafe {
            let _: Id = msg_send![class!(NSApplication), sharedApplication];
            let bounds = frame(0., 0., 110., 19.);
            let make_label = |parent: &'static AnyClass| {
                let mut ui = Ui::default();
                ui.text([0, 0, 110, 19], "initial", Style::Body);
                let v = static_text::create(&ui.items[0], Style::Body, Theme::Light, bounds, true);
                let group = make(parent, bounds);
                let _: () = msg_send![group,addSubview:v];
                let _: () = msg_send![v,setWantsLayer:true];
                v
            };
            let reference = make_label(class!(NSView));
            let normal: Id = msg_send![reference, layer];
            assert!(!is_value(normal));
            let value = make_label(row_group());
            let l: Id = msg_send![value, layer];
            assert!(is_value(l));
            static_text::changing(value);
            for zoom in [1., 2., 1.] {
                for title in [
                    "888 KB",
                    "문서 12",
                    "foo 🙋🏼‍♀️",
                    "this text is too long for this column",
                ] {
                    let render = |v: Id| {
                        let layer: Id = msg_send![v, layer];
                        let _: () = msg_send![layer,setContentsScale:zoom];
                        let _: () = msg_send![v,setStringValue:&*ns(title)];
                        let _: () = msg_send![v,setNeedsDisplay:true];
                        let _: () = msg_send![layer, setNeedsDisplay];
                        let _: () = msg_send![v, displayIfNeeded];
                        let _: () = msg_send![layer, displayIfNeeded];
                        pixels(layer, zoom)
                    };
                    let expected = render(reference);
                    assert!(expected.iter().any(|&n| n != 0));
                    assert!(expected == render(value), "{title} at {zoom}x");
                }
            }
        });
    }
}
