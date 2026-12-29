//! A narrow, independent value above an icon already has its own layer.
//! Let AppKit draw its native cell directly into one small backing store,
//! instead of rebuilding a display list and a cropped child layer each time.
//! Stacked captions and wide labels keep the default backing layer.
use super::*;

fn value_class() -> &'static AnyClass {
    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| {
        ClassBuilder::new(c"OnbitRowValueLayer", class!(CALayer))
            .unwrap()
            .register()
    })
}

unsafe fn in_row(view: Id) -> bool {
    let parent: Id = msg_send![view, superview];
    !parent.is_null() && msg_send![parent,isMemberOfClass:row_group()]
}

pub(in crate::mac) unsafe fn is_value(layer: Id) -> bool {
    !layer.is_null() && msg_send![layer,isMemberOfClass:value_class()]
}

unsafe fn value_layer(view: Id) -> Option<Id> {
    let layer: Id = msg_send![view, layer];
    is_value(layer).then_some(layer)
}

unsafe fn scale(view: Id, layer: Id) {
    let window: Id = msg_send![view, window];
    if !window.is_null() {
        let scale: f64 = msg_send![window, backingScaleFactor];
        let _: () = msg_send![layer,setContentsScale:scale];
    }
    let _: () = msg_send![layer, setNeedsDisplay];
}

pub(super) unsafe fn restore(view: Id) {
    if let Some(layer) = value_layer(view) {
        scale(view, layer);
    }
}

pub(in crate::mac) unsafe fn register(cls: &mut ClassBuilder) {
    extern "C" fn backing(view: Id, _: Sel) -> Id {
        unsafe {
            let bounds: NSRect = msg_send![view, bounds];
            // At 2x this caps the initial 32-bit surface at 96 KiB.
            if bounds.size.width <= 192. && bounds.size.height <= 32. && in_row(view) {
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

// A rotation rebinds buffered rows in batches. Drop stale contents now,
// but defer painting until the new row actually intersects the viewport.
pub(in crate::mac) unsafe fn invalidate(view: Id) {
    if let Some(layer) = value_layer(view) {
        if in_row(view) {
            let _: () = msg_send![layer,setContents:null_mut::<Obj>()];
        } else {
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
            let image: Id = msg_send![layer, contents];
            if image.is_null() {
                let _: () = msg_send![layer, setNeedsDisplay];
            }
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
            let reference = make_label(captions());
            let value = make_label(row_group());
            let l: Id = msg_send![value, layer];
            assert!(is_value(l));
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
