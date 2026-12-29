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

// Recycle a whole off-screen row only after exact and keyed matches have
// claimed their views. A regular row has an empty button and a fixed number
// of native labels or stock symbols. Mixed rows keep the normal diff.
fn template<'a>(ui: &'a Ui, area: &ScrollArea) -> Option<(&'a [String], usize)> {
    let keys = ui.gestures[area.gestures.clone()]
        .iter()
        .find_map(|g| match g {
            Gesture::Rows { key, rows, .. } if key == &area.key => Some(rows.as_slice()),
            _ => None,
        })?;
    if keys.is_empty() || !area.items.len().is_multiple_of(keys.len()) {
        return None;
    }
    let width = area.items.len() / keys.len();
    if width == 0 {
        return None;
    }
    for (n, i) in area.items.clone().enumerate() {
        let item = &ui.items[i];
        if ui.looks.contains_key(&i)
            || ui.shadows.contains_key(&i)
            || ui.blockers.contains(&i)
            || ui.item_opacity(i) != 1.
        {
            return None;
        }
        if n.is_multiple_of(width) {
            if !matches!(item.kind, Kind::Btn(Button::Row | Button::ActiveRow))
                || item.action != keys[n / width]
                || !item.text.is_empty()
                || !ui.is_enabled(i)
                || ui.is_segment(i)
                || ui.picker_part(i).is_some()
            {
                return None;
            }
        } else if !item.action.is_empty()
            || !match &item.kind {
                Kind::Text(s) => {
                    item.syntax.is_none()
                        && s.custom_font().is_none()
                        && !item.text.contains(['\r', '\n'])
                }
                Kind::Icon(name, _) => ui.vector_icon(name).is_none(),
                _ => false,
            }
        {
            return None;
        }
    }
    Some((keys, width))
}

pub(super) unsafe fn recycle(
    ui: &Ui,
    old: &Ui,
    slots: &mut [Option<usize>],
    views: &[Id],
    window: Id,
) {
    for area in &ui.scrolls {
        if slots[area.items.clone()].iter().all(Option::is_some) {
            continue;
        }
        let Some((keys, width)) = template(ui, area) else {
            continue;
        };
        let Some(prior) = old.scrolls.iter().find(|a| a.key == area.key) else {
            continue;
        };
        let Some((previous, w)) = template(old, prior) else {
            continue;
        };
        if w != width {
            continue;
        }
        let mut taken = vec![false; prior.items.len()];
        for &j in slots[area.items.clone()].iter().flatten() {
            if prior.items.contains(&j) {
                taken[j - prior.items.start] = true;
            }
        }
        let focus: Id = msg_send![window, firstResponder];
        let mut spare = Vec::new();
        for (n, key) in previous.iter().enumerate() {
            let j = prior.items.start + n * width;
            if taken[n * width..(n + 1) * width].contains(&true) || keys.contains(key) {
                continue;
            }
            let view = views[j];
            if view != focus
                && !msg_send![view, isHighlighted]
                && !msg_send![view, isAccessibilityFocused]
            {
                spare.push(j);
            }
        }
        if spare.is_empty() {
            continue;
        }
        for (n, key) in keys.iter().enumerate() {
            let i = area.items.start + n * width;
            let row = &mut slots[i..i + width];
            if row.iter().any(Option::is_some) || previous.contains(key) {
                continue;
            }
            let Some(p) = spare.iter().position(|&j| {
                (1..width).all(|k| {
                    let a = &ui.items[i + k];
                    let b = &old.items[j + k];
                    a.kind == b.kind && a.centered == b.centered && a.rect[2..] == b.rect[2..]
                })
            }) else {
                continue;
            };
            let j = spare.swap_remove(p);
            for (k, slot) in row.iter_mut().enumerate() {
                *slot = Some(j + k);
            }
        }
    }
}

pub(super) unsafe fn rebind(view: Id, ui: &Ui, i: usize) {
    let name = ns(ui.accessible_name(i));
    let _: () = msg_send![view,setAccessibilityIdentifier:&*ns(&ui.items[i].action)];
    let _: () = msg_send![view,setAccessibilityTitle:&*name];
    let _: () = msg_send![view,setAccessibilityLabel:&*name];
}

#[cfg(test)]
thread_local! { static PAINTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// Row labels are still pass-through NSTextFields, including their native
/// strings and accessibility elements. A cell can draw a single fitting line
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

pub(super) fn label_class() -> &'static AnyClass {
    extern "C" fn draw(cell: Id, _: Sel, dirty: NSRect, view: Id) {
        unsafe {
            let mut rect: NSRect = msg_send![view, bounds];
            rect.origin.x += 2.;
            rect.size.width -= 4.;
            if simple(cell, view)
                && let Some(line) =
                    button_title::row_line(msg_send![cell, attributedStringValue], rect)
            {
                button_title::draw_row(&line, rect);
                #[cfg(test)]
                PAINTED.set(PAINTED.get() + 1);
                return;
            }
            let _: () = msg_send![super(cell, class!(NSTextFieldCell)), drawInteriorWithFrame:dirty,inView:view];
        }
    }
    extern "C" fn cell(_: &AnyClass, _: Sel) -> &'static AnyClass {
        static CELL: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
        CELL.get_or_init(|| unsafe {
            let mut cls = ClassBuilder::new(c"OnbitRowLabelCell", class!(NSTextFieldCell)).unwrap();
            cls.add_method(
                sel!(drawInteriorWithFrame:inView:),
                draw as extern "C" fn(Id, Sel, NSRect, Id),
            );
            cls.register()
        })
    }
    static CLASS: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitRowLabel", decoration(false)).unwrap();
        cls.add_class_method(sel!(cellClass), cell as extern "C" fn(_, _) -> _);
        cls.register()
    })
}

#[test]
fn row_label_pixels_match_the_native_field() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        for (text, style, w, h, direct) in [
            ("File 123", Style::Body, 190., 19., true),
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
                let raster = |cls: &'static AnyClass| {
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
                let native = raster(decoration(false));
                let before = PAINTED.get();
                let row = raster(label_class());
                assert_eq!(PAINTED.get() != before, direct, "{text} at {scale}x");
                assert!(native.iter().any(|&x| x != 0));
                assert!(native == row, "{text} at {scale}x");
            }
        }
    });
}
