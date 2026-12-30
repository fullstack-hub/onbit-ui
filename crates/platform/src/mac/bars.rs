//! Overlay scroll bars. The scroll view has no scroller of its own, which
//! AppKit would style after the system setting. A plain `NSScroller` over the
//! content keeps the native dragging, paging and accessibility.
use super::*;
use crate::bars::{ACTIVE_ALPHA, ALPHA, FADE_MS, HIDE_MS, MARGIN, STRIP, WIDE, WIDTH};
use objc2::runtime::Bool;
use std::{
    collections::HashMap,
    sync::OnceLock,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default)]
struct State {
    vertical: bool,
    color: u32,
    /// The pointer is over the strip.
    over: bool,
    offset: f64,
    hide_at: Option<Instant>,
    #[cfg(test)]
    timers: usize,
    #[cfg(test)]
    redraws: usize,
}

thread_local! {
    static BARS: RefCell<HashMap<usize, State>> = RefCell::default();
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSViewBoundsDidChangeNotification: *const NSString;
    static NSViewFrameDidChangeNotification: *const NSString;
}

fn state(bar: Id) -> State {
    BARS.with_borrow(|bars| bars.get(&(bar as usize)).copied().unwrap_or_default())
}

fn edit(bar: Id, change: impl FnOnce(&mut State)) {
    BARS.with_borrow_mut(|bars| change(bars.entry(bar as usize).or_default()));
}

/// Position, visible length and length of the content along one axis.
unsafe fn metrics(scroll: Id, vertical: bool) -> [f64; 3] {
    let clip: Id = msg_send![scroll, contentView];
    let document: Id = msg_send![scroll, documentView];
    if clip.is_null() || document.is_null() {
        return [0.; 3];
    }
    let visible: NSRect = msg_send![clip, bounds];
    let content: NSRect = msg_send![document, frame];
    if vertical {
        [visible.origin.y, visible.size.height, content.size.height]
    } else {
        [visible.origin.x, visible.size.width, content.size.width]
    }
}

unsafe fn invalidate(bar: Id) {
    #[cfg(test)]
    edit(bar, |s| s.redraws += 1);
    let layer: Id = msg_send![bar, layer];
    if layer.is_null() {
        let _: () = msg_send![bar,setNeedsDisplay:true];
    } else {
        let _: () = msg_send![layer, setNeedsDisplay];
        if in_sight(bar) {
            let _: () = msg_send![layer, displayIfNeeded];
        }
    }
}

/// Place the bar and its thumb.
unsafe fn update(bar: Id, repaint: bool) {
    let scroll: Id = msg_send![bar, superview];
    if scroll.is_null() {
        return;
    }
    let vertical = state(bar).vertical;
    let [offset, visible, content] = metrics(scroll, vertical);
    let range = content - visible;
    let hidden = range < 0.5;
    let was_hidden: bool = msg_send![bar, isHidden];
    if hidden != was_hidden {
        let _: () = msg_send![bar, setHidden: hidden];
    }
    if hidden {
        return;
    }
    let bounds: NSRect = msg_send![scroll, bounds];
    let [x, y] = [bounds.origin.x, bounds.origin.y];
    let [w, h] = [bounds.size.width, bounds.size.height];
    let [_, across_visible, across] = metrics(scroll, !vertical);
    let corner = if across - across_visible < 0.5 {
        0.
    } else {
        f64::from(STRIP)
    };
    let strip = f64::from(STRIP);
    let flipped: bool = msg_send![scroll, isFlipped];
    let wanted = if vertical {
        let top = if flipped { y } else { y + corner };
        frame(x + w - strip, top, strip, (h - corner).max(0.))
    } else {
        let bottom = if flipped { y + h - strip } else { y };
        frame(x, bottom, (w - corner).max(0.), strip)
    };
    let current: NSRect = msg_send![bar, frame];
    if current != wanted {
        let _: () = msg_send![bar, setFrame: wanted];
    }
    // A clip notification and the following render can describe the same thumb.
    let proportion: f64 = msg_send![bar, knobProportion];
    let value: f64 = msg_send![bar, doubleValue];
    let enabled: bool = msg_send![bar, isEnabled];
    let next = (offset / range).clamp(0., 1.);
    let resized = proportion != visible / content;
    if resized {
        let _: () = msg_send![bar, setKnobProportion: visible / content];
    }
    let mut dirty = repaint || was_hidden || current != wanted || resized || !enabled;
    if value != next {
        // Keep the native value exact for dragging and accessibility. In a
        // long document many positions map to exactly the same knob pixels.
        let before = (!dirty).then(|| knob_rect(bar));
        let _: () = msg_send![bar, setDoubleValue: next];
        dirty |= before.is_some_and(|rect| rect != knob_rect(bar));
    }
    if !enabled {
        let _: () = msg_send![bar, setEnabled: true];
    }
    if dirty {
        invalidate(bar);
    }
}

/// Show the thumb, and take it away later.
unsafe fn show(bar: Id) {
    update(bar, false);
    let alpha: f64 = msg_send![bar, alphaValue];
    if alpha != 1. {
        let _: () = msg_send![bar, setAlphaValue: 1.0_f64];
    }
    let delay = Duration::from_millis(HIDE_MS.into());
    let deadline = Instant::now() + delay;
    let mut pending = false;
    edit(bar, |s| pending = s.hide_at.replace(deadline).is_some());
    if !pending {
        schedule(bar, delay);
    }
}

unsafe fn schedule(bar: Id, delay: Duration) {
    #[cfg(test)]
    edit(bar, |s| s.timers += 1);
    let _: () = msg_send![bar,performSelector:sel!(onbitHide:),withObject:null_mut::<Obj>(),afterDelay:delay.as_secs_f64()];
}

// Keep one outstanding callback during a gesture. An early callback waits
// for the remaining time since the most recent scroll, not a full delay.
extern "C" fn hide_when_due(bar: Id, selector: Sel, object: Id) {
    let Some(deadline) = state(bar).hide_at else {
        return;
    };
    let delay = deadline.saturating_duration_since(Instant::now());
    if delay.is_zero() {
        edit(bar, |s| s.hide_at = None);
        hide(bar, selector, object);
    } else {
        unsafe { schedule(bar, delay) }
    }
}

unsafe fn knob_rect(bar: Id) -> NSRect {
    // NSScrollerKnob
    msg_send![bar,rectForPart:2_usize]
}

/// Whether a view is one of these bars.
pub(super) unsafe fn is_bar(view: Id) -> bool {
    !view.is_null() && msg_send![view, isKindOfClass: bar_class()]
}

/// Whether the pointer rests on the bar. The content may have moved under a
/// pointer that did not, so no event tells.
unsafe fn under_pointer(bar: Id) -> bool {
    let window: Id = msg_send![bar, window];
    if window.is_null() {
        return state(bar).over;
    }
    let at: NSPoint = msg_send![window, mouseLocationOutsideOfEventStream];
    holds(bar, at)
}

/// Whether a point of the window is on the bar.
unsafe fn holds(bar: Id, at: NSPoint) -> bool {
    let none: Id = null_mut();
    let point: NSPoint = msg_send![bar, convertPoint: at, fromView: none];
    let size: NSRect = msg_send![bar, bounds];
    point.x >= 0. && point.y >= 0. && point.x < size.size.width && point.y < size.size.height
}

unsafe fn in_sight(bar: Id) -> bool {
    let alpha: f64 = msg_send![bar, alphaValue];
    alpha >= 0.05
}

extern "C" fn hide(bar: Id, _: Sel, _: Id) {
    unsafe {
        let over = under_pointer(bar) && in_sight(bar);
        if state(bar).over != over {
            edit(bar, |state| state.over = over);
            invalidate(bar);
        }
        if over {
            // Looks again later.
            show(bar);
            return;
        }
        if super::frames::reduced_motion() {
            let _: () = msg_send![bar, setAlphaValue: 0.0_f64];
            return;
        }
        let context = class!(NSAnimationContext);
        let _: () = msg_send![context, beginGrouping];
        let current: Id = msg_send![context, currentContext];
        let _: () = msg_send![current, setDuration: f64::from(FADE_MS) / 1000.];
        let animator: Id = msg_send![bar, animator];
        let _: () = msg_send![animator, setAlphaValue: 0.0_f64];
        let _: () = msg_send![context, endGrouping];
    }
}

extern "C" fn changed(bar: Id, _: Sel, _: Id) {
    #[cfg(feature = "diagnostics")]
    let _timing = list_measure::span("bar_changed");
    unsafe {
        let scroll: Id = msg_send![bar, superview];
        if scroll.is_null() {
            return;
        }
        let [offset, ..] = metrics(scroll, state(bar).vertical);
        let moved = state(bar).offset != offset;
        edit(bar, |state| state.offset = offset);
        if moved { show(bar) } else { update(bar, false) }
    }
}

/// The pointer moved over the scroll view. Only scrolling brings the thumb in,
/// and the pointer on it keeps it there.
extern "C" fn pointer(bar: Id, _: Sel, event: Id) {
    unsafe {
        let location: NSPoint = msg_send![event, locationInWindow];
        point_at(bar, holds(bar, location));
    }
}

extern "C" fn left(bar: Id, _: Sel, _: Id) {
    unsafe { point_at(bar, false) }
}

unsafe fn point_at(bar: Id, over: bool) {
    let over = over && in_sight(bar);
    if state(bar).over != over {
        edit(bar, |state| state.over = over);
        invalidate(bar);
        show(bar);
    }
}

/// Dragging the thumb, or a click beside it.
extern "C" fn act(bar: Id, _: Sel, _: Id) {
    unsafe {
        let scroll: Id = msg_send![bar, superview];
        if scroll.is_null() {
            return;
        }
        let vertical = state(bar).vertical;
        let [offset, visible, content] = metrics(scroll, vertical);
        let range = (content - visible).max(0.);
        let page = (visible - crate::scroll::LINE).max(crate::scroll::LINE);
        let part: usize = msg_send![bar, hitPart];
        let value: f64 = msg_send![bar, doubleValue];
        // NSScrollerDecrementPage and NSScrollerIncrementPage.
        let next = match part {
            1 => offset - page,
            3 => offset + page,
            _ => value * range,
        }
        .clamp(0., range);
        let clip: Id = msg_send![scroll, contentView];
        let visible: NSRect = msg_send![clip, bounds];
        let mut to = visible.origin;
        if vertical {
            to.y = next;
        } else {
            to.x = next;
        }
        let _: () = msg_send![clip, scrollToPoint: to];
        let _: () = msg_send![scroll, reflectScrolledClipView: clip];
        // Tracking has already written doubleValue. The clip notification
        // may see the new value and have no change to invalidate.
        invalidate(bar);
        show(bar);
    }
}

extern "C" fn draw(bar: Id, _: Sel, _: NSRect) {
    #[cfg(feature = "diagnostics")]
    let _timing = list_measure::span("bar_draw");
    unsafe {
        let knob = knob_rect(bar);
        let bounds: NSRect = msg_send![bar, bounds];
        let state = state(bar);
        let width = f64::from(if state.over { WIDE } else { WIDTH });
        let margin = f64::from(MARGIN);
        let rect = if state.vertical {
            frame(
                bounds.size.width - margin - width,
                knob.origin.y + margin,
                width,
                (knob.size.height - 2. * margin).max(width),
            )
        } else {
            // A scroller is flipped: the far edge has the larger coordinate.
            frame(
                knob.origin.x + margin,
                bounds.size.height - margin - width,
                (knob.size.width - 2. * margin).max(width),
                width,
            )
        };
        let workspace: Id = msg_send![class!(NSWorkspace), sharedWorkspace];
        let contrast: bool = msg_send![workspace, accessibilityDisplayShouldIncreaseContrast];
        let ink: Id = if contrast {
            msg_send![class!(NSColor), labelColor]
        } else {
            let alpha = if state.over { ACTIVE_ALPHA } else { ALPHA };
            tone(state.color, alpha)
        };
        let _: () = msg_send![ink, setFill];
        let path: Id = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: rect, xRadius: width / 2., yRadius: width / 2.];
        let _: () = msg_send![path, fill];
    }
}

unsafe fn tone(rgb: u32, alpha: f64) -> Id {
    let part = |shift: u32| f64::from((rgb >> shift) & 255) / 255.;
    msg_send![class!(NSColor), colorWithSRGBRed: part(16), green: part(8), blue: part(0), alpha: alpha]
}

/// A bar that is out of sight lets the content take the click.
extern "C" fn hit(bar: Id, _: Sel, point: NSPoint) -> Id {
    unsafe {
        if !in_sight(bar) {
            return null_mut();
        }
        msg_send![super(bar, class!(NSScroller)), hitTest: point]
    }
}

extern "C" fn mouse_down(bar: Id, _: Sel, event: Id) {
    unsafe {
        // Tracks the drag until the button comes up.
        let _: () = msg_send![super(bar, class!(NSScroller)), mouseDown: event];
        show(bar);
    }
}

extern "C" fn freed(bar: Id, _: Sel) {
    let _ = BARS.try_with(|bars| bars.borrow_mut().remove(&(bar as usize)));
    unsafe {
        let _: () = msg_send![super(bar, class!(NSScroller)), dealloc];
    }
}

extern "C" fn no(_: Id, _: Sel) -> Bool {
    Bool::NO
}

extern "C" fn knob(_: Id, _: Sel) {}

extern "C" fn slot(_: Id, _: Sel, _: NSRect, _: Bool) {}

// NSScroller owns tracking, accessibility and the exact value. Its thin
// overlay needs just one transparent backing store. AppKit's default
// display list otherwise rebuilds a tinted image as the thumb moves.
extern "C" fn backing(view: Id, _: Sel) -> Id {
    unsafe {
        let layer: Id = msg_send![class!(CALayer), layer];
        let _: () = msg_send![layer,setNeedsDisplayOnBoundsChange:true];
        sync_scale(view, layer);
        layer
    }
}

unsafe fn sync_scale(view: Id, layer: Id) {
    let win: Id = msg_send![view, window];
    if !win.is_null() && !layer.is_null() {
        let z: f64 = msg_send![win, backingScaleFactor];
        let _: () = msg_send![layer,setContentsScale:z];
        let _: () = msg_send![layer, setNeedsDisplay];
    }
}

extern "C" fn moved(view: Id, _: Sel) {
    unsafe {
        let _: () = msg_send![super(view, class!(NSScroller)), viewDidMoveToWindow];
        sync_scale(view, msg_send![view, layer]);
    }
}
extern "C" fn changed_scale(view: Id, _: Sel) {
    unsafe {
        let _: () = msg_send![
            super(view, class!(NSScroller)),
            viewDidChangeBackingProperties
        ];
        sync_scale(view, msg_send![view, layer]);
    }
}

fn bar_class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        type Event = extern "C" fn(Id, Sel, Id);
        let mut class = ClassBuilder::new(c"OnbitScroller", class!(NSScroller)).unwrap();
        class.add_method(
            sel!(makeBackingLayer),
            backing as extern "C" fn(Id, Sel) -> Id,
        );
        class.add_method(sel!(viewDidMoveToWindow), moved as extern "C" fn(Id, Sel));
        class.add_method(
            sel!(viewDidChangeBackingProperties),
            changed_scale as extern "C" fn(Id, Sel),
        );
        // Our scroller draws the entire strip and handles mouseDown:. Opting
        // into AppKit's overlay style would also create a separate system knob
        // and track even in legacy mode. Onbit handles the overlay and fading.
        class.add_method(sel!(drawRect:), draw as extern "C" fn(Id, Sel, NSRect));
        // Keep AppKit from painting parts beside our custom thumb.
        class.add_method(sel!(drawKnob), knob as extern "C" fn(Id, Sel));
        class.add_method(
            sel!(drawKnobSlotInRect:highlight:),
            slot as extern "C" fn(Id, Sel, NSRect, Bool),
        );
        class.add_method(sel!(hitTest:), hit as extern "C" fn(Id, Sel, NSPoint) -> Id);
        class.add_method(sel!(wantsUpdateLayer), no as extern "C" fn(Id, Sel) -> Bool);
        class.add_method(sel!(mouseDown:), mouse_down as Event);
        class.add_method(sel!(mouseEntered:), pointer as Event);
        class.add_method(sel!(mouseMoved:), pointer as Event);
        class.add_method(sel!(mouseExited:), left as Event);
        class.add_method(sel!(onbitHide:), hide_when_due as Event);
        class.add_method(sel!(onbitChanged:), changed as Event);
        class.add_method(sel!(onbitDrag:), act as Event);
        class.add_method(sel!(dealloc), freed as extern "C" fn(Id, Sel));
        class.register()
    })
}

/// The bar of a scroll view along one axis.
pub(super) unsafe fn bar(scroll: Id, vertical: bool) -> Id {
    let list: Id = msg_send![scroll, subviews];
    let count: usize = msg_send![list, count];
    for index in 0..count {
        let view: Id = msg_send![list, objectAtIndex: index];
        if msg_send![view, isKindOfClass: bar_class()] && state(view).vertical == vertical {
            return view;
        }
    }
    null_mut()
}

unsafe fn create(scroll: Id, vertical: bool) -> Id {
    let strip = f64::from(STRIP);
    // The shape of the first frame decides the direction.
    let size = if vertical {
        frame(0., 0., strip, 100.)
    } else {
        frame(0., 0., 100., strip)
    };
    let bar = make(bar_class(), size);
    edit(bar, |state| state.vertical = vertical);
    // NSScrollerStyleLegacy: AppKit neither fades nor resizes it.
    let _: () = msg_send![bar, setScrollerStyle: 0_isize];
    let _: () = msg_send![bar, setTarget: bar];
    let _: () = msg_send![bar, setAction: sel!(onbitDrag:)];
    let _: () = msg_send![bar, setAlphaValue: 0.0_f64];
    let _: () = msg_send![scroll, addSubview: bar];
    // A scroller keeps what its layer holds and paints newly exposed strips
    // only, so a resized bar would show the old thumb beside a part of the new.
    // NSViewLayerContentsRedrawDuringViewResize.
    let _: () = msg_send![bar, setLayerContentsRedrawPolicy: 2_isize];
    // MouseEnteredAndExited, MouseMoved, ActiveAlways and InVisibleRect.
    let options = 0x1_usize | 0x2 | 0x80 | 0x200;
    let alloc: Id = msg_send![class!(NSTrackingArea), alloc];
    let area: Id = msg_send![alloc, initWithRect: frame(0., 0., 0., 0.), options: options, owner: bar, userInfo: null_mut::<Obj>()];
    let _: () = msg_send![scroll, addTrackingArea: area];
    let _: () = msg_send![area, release];
    let center: Id = msg_send![class!(NSNotificationCenter), defaultCenter];
    let clip: Id = msg_send![scroll, contentView];
    let document: Id = msg_send![scroll, documentView];
    let _: () = msg_send![clip, setPostsBoundsChangedNotifications: true];
    let _: () = msg_send![document, setPostsFrameChangedNotifications: true];
    let _: () = msg_send![scroll, setPostsFrameChangedNotifications: true];
    let changed = sel!(onbitChanged:);
    let _: () = msg_send![center, addObserver: bar, selector: changed, name: NSViewBoundsDidChangeNotification, object: clip];
    let _: () = msg_send![center, addObserver: bar, selector: changed, name: NSViewFrameDidChangeNotification, object: document];
    let _: () = msg_send![center, addObserver: bar, selector: changed, name: NSViewFrameDidChangeNotification, object: scroll];
    let [offset, ..] = metrics(scroll, vertical);
    edit(bar, |state| state.offset = offset);
    bar
}

/// Give a scroll view its bars, in `color`.
pub(super) unsafe fn attach(scroll: Id, color: u32) {
    if msg_send![scroll, hasVerticalScroller] {
        let _: () = msg_send![scroll, setHasVerticalScroller: false];
    }
    if msg_send![scroll, hasHorizontalScroller] {
        let _: () = msg_send![scroll, setHasHorizontalScroller: false];
    }
    for vertical in [true, false] {
        let mut current = bar(scroll, vertical);
        let fresh = current.is_null();
        if fresh {
            current = create(scroll, vertical);
        }
        let tint = fresh || state(current).color != color;
        if tint {
            edit(current, |state| state.color = color);
        }
        update(current, tint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn scroll_view() -> Id {
        let scroll = make(class!(NSScrollView), frame(0., 0., 200., 100.));
        let document = make(class!(NSView), frame(0., 0., 200., 400.));
        let _: () = msg_send![scroll, setDocumentView: document];
        scroll
    }

    #[test]
    fn custom_thumbs_keep_native_positions_without_extra_track_layers() {
        autoreleasepool(|_| unsafe {
            for (w, h) in [(12., 576.), (576., 12.)] {
                let rect = frame(0., 0., w, h);
                let thumb = make(bar_class(), rect);
                let native = make(class!(NSScroller), rect);
                for view in [thumb, native] {
                    let _: () = msg_send![view, setScrollerStyle: 0_isize];
                    let _: () = msg_send![view, setWantsLayer: true];
                }
                let layer: Id = msg_send![thumb, layer];
                assert!(!layer.is_null());
                for ratio in [0.001_f64, 0.25] {
                    for offset in [0.0_f64, 0.5, 1.0] {
                        for view in [thumb, native] {
                            let _: () = msg_send![view, setKnobProportion: ratio];
                            let _: () = msg_send![view, setDoubleValue: offset];
                        }
                        let actual: NSRect = msg_send![thumb, rectForPart: 2_usize];
                        let expected: NSRect = msg_send![native, rectForPart: 2_usize];
                        assert_eq!(actual, expected);
                        let parts: Id = msg_send![layer, sublayers];
                        if !parts.is_null() {
                            let count: usize = msg_send![parts, count];
                            assert_eq!(count, 0, "the thumb draws directly in its backing layer");
                        }
                    }
                }
            }
        });
    }

    unsafe fn alpha(bar: Id) -> f64 {
        msg_send![bar, alphaValue]
    }

    /// Red, green, blue and alpha of a point of the bar.
    unsafe fn pixel(bar: Id, x: f64, y: f64) -> [f64; 4] {
        let bounds: NSRect = msg_send![bar, bounds];
        let image: Id = msg_send![bar, bitmapImageRepForCachingDisplayInRect: bounds];
        // The view draws over what the buffer holds, which is not cleared.
        let data: *mut u8 = msg_send![image, bitmapData];
        let row: isize = msg_send![image, bytesPerRow];
        let high: isize = msg_send![image, pixelsHigh];
        data.write_bytes(0, (row * high) as usize);
        let _: () = msg_send![bar, cacheDisplayInRect: bounds, toBitmapImageRep: image];
        let wide: isize = msg_send![image, pixelsWide];
        let scale = wide as f64 / bounds.size.width;
        let color: Id = msg_send![image, colorAtX: (x * scale) as isize, y: (y * scale) as isize];
        [
            msg_send![color, redComponent],
            msg_send![color, greenComponent],
            msg_send![color, blueComponent],
            msg_send![color, alphaComponent],
        ]
    }

    #[test]
    fn a_thin_thumb_lies_over_the_content_without_a_track() {
        autoreleasepool(|_| unsafe {
            let scroll = scroll_view();
            attach(scroll, 0xff0000);
            let clip: Id = msg_send![scroll, contentView];
            let visible: NSRect = msg_send![clip, bounds];
            assert_eq!(visible.size.width, 200., "the bar takes no space");
            let vertical = bar(scroll, true);
            let placed: NSRect = msg_send![vertical, frame];
            assert_eq!(placed, frame(188., 0., 12., 100.));
            let hidden: bool = msg_send![bar(scroll, false), isHidden];
            assert!(hidden, "nothing to scroll sideways");
            show(vertical);
            assert_eq!(alpha(vertical), 1.);
            // Attaching again keeps the two bars.
            attach(scroll, 0xff0000);
            assert_eq!(bar(scroll, true), vertical);
            let [red, green, _, drawn] = pixel(vertical, 7., 8.);
            assert!(drawn > 0.1 && drawn < 0.8, "{drawn}");
            assert!(red > green, "{red} {green}");
            assert_eq!(pixel(vertical, 1., 8.)[3], 0., "no track beside");
            assert_eq!(pixel(vertical, 7., 80.)[3], 0., "no track below");
        });
    }

    #[test]
    fn the_backing_pixels_follow_scroll_drag_and_hover_on_both_axes() {
        autoreleasepool(|_| unsafe {
            let scroll = scroll_view();
            let doc = make(class!(NSView), frame(0., 0., 800., 600.));
            let _: () = msg_send![scroll,setDocumentView:doc];
            let _: () = msg_send![scroll,setWantsLayer:true];
            attach(scroll, 0x2468ac);
            let clip: Id = msg_send![scroll, contentView];
            for vertical in [true, false] {
                let bar = bar(scroll, vertical);
                let _: () = msg_send![bar,setWantsLayer:true];
                let layer: Id = msg_send![bar, layer];
                assert!(!layer.is_null());
                show(bar);
                for z in [1., 2., 1.] {
                    let _: () = msg_send![layer,setContentsScale:z];
                    let paint = || {
                        let _: () = msg_send![layer, displayIfNeeded];
                        let pixels = layer_pixels(layer, z);
                        assert!(pixels.iter().any(|&v| v != 0));
                        pixels
                    };
                    let _: () = msg_send![clip,scrollToPoint:NSPoint::new(0.,0.)];
                    invalidate(bar);
                    let start = paint();
                    let _: () = msg_send![clip,scrollToPoint:NSPoint::new(300.,250.)];
                    let middle = paint();
                    assert!(middle != start);
                    point_at(bar, true);
                    assert!(middle != paint());
                    point_at(bar, false);
                    assert!(middle == paint());
                    let _: () = msg_send![bar,setDoubleValue:0.0_f64];
                    act(bar, sel!(onbitDrag:), null_mut());
                    assert!(
                        start == paint(),
                        "drag left old pixels behind at {z}x, vertical={vertical}"
                    );
                }
            }
        });
    }

    /// The redraw policy must also apply before AppKit attaches the layer.
    #[test]
    fn a_resized_bar_is_painted_again_as_a_whole() {
        autoreleasepool(|_| unsafe {
            let scroll = scroll_view();
            attach(scroll, 0);
            for vertical in [true, false] {
                let policy: isize = msg_send![bar(scroll, vertical), layerContentsRedrawPolicy];
                assert_eq!(policy, 2, "during view resize");
            }
        });
    }

    #[test]
    fn unchanged_bars_keep_their_contents_but_a_new_color_or_hover_repaints() {
        autoreleasepool(|_| unsafe {
            let scroll = scroll_view();
            attach(scroll, 0xcafeba);
            let thumb = bar(scroll, true);
            let paints = || state(thumb).redraws;
            let initial = paints();
            assert!(initial > 0);
            for _ in 0..5 {
                attach(scroll, 0xcafeba);
                assert_eq!(bar(scroll, true), thumb);
                assert_eq!(paints(), initial);
            }
            attach(scroll, 0x2468ac);
            assert_eq!(paints(), initial + 1);
            let _: () = msg_send![thumb, setAlphaValue:1.0_f64];
            point_at(thumb, true);
            assert_eq!(paints(), initial + 2);
        });
    }

    #[test]
    fn the_thumb_leaves_and_returns_when_the_content_moves() {
        autoreleasepool(|_| unsafe {
            let scroll = scroll_view();
            attach(scroll, 0);
            let vertical = bar(scroll, true);
            assert_eq!(alpha(vertical), 0., "out of sight until used");
            let inside = NSPoint::new(195., 10.);
            let hit: Id = msg_send![vertical, hitTest: inside];
            assert!(hit.is_null(), "the content takes the click");
            let clip: Id = msg_send![scroll, contentView];
            let _: () = msg_send![clip, scrollToPoint: NSPoint::new(0., 150.)];
            assert_eq!(alpha(vertical), 1.);
            let value: f64 = msg_send![vertical, doubleValue];
            assert_eq!(value, 0.5);
            let hit: Id = msg_send![vertical, hitTest: inside];
            assert!(is_bar(hit), "a visible thumb takes the click");
            assert!(!is_bar(scroll) && !is_bar(null_mut()));
            hide(vertical, sel!(onbitHide:), null_mut());
            let _: () = msg_send![vertical, setAlphaValue: 0.0_f64];
            point_at(vertical, true);
            assert_eq!(alpha(vertical), 0., "the pointer alone does not show it");
            let _: () = msg_send![vertical, setAlphaValue: 1.0_f64];
            point_at(vertical, true);
            hide(vertical, sel!(onbitHide:), null_mut());
            assert_eq!(alpha(vertical), 1., "stays under the pointer");
            // The position of the thumb drives the content.
            let _: () = msg_send![vertical, setDoubleValue: 1.0_f64];
            act(vertical, sel!(onbitDrag:), null_mut());
            let visible: NSRect = msg_send![clip, bounds];
            assert_eq!(visible.origin.y, 300.);
        });
    }

    #[test]
    fn long_documents_keep_exact_values_without_redrawing_the_same_thumb() {
        autoreleasepool(|_| unsafe {
            for vertical in [true, false] {
                let scroll = make(class!(NSScrollView), frame(0., 0., 200., 100.));
                let size = if vertical {
                    (200., 480000.)
                } else {
                    (480000., 100.)
                };
                let doc = make(class!(NSView), frame(0., 0., size.0, size.1));
                let _: () = msg_send![scroll,setDocumentView:doc];
                attach(scroll, 0xcafeba);
                let thumb = bar(scroll, vertical);
                let clip: Id = msg_send![scroll, contentView];
                let mut kept = 0;
                let mut moved = 0;
                for offset in [48., 96., 144., 192., 48000., 48100., 48101., 230000., 96.] {
                    let from = knob_rect(thumb);
                    let count = state(thumb).redraws;
                    let p = if vertical {
                        NSPoint::new(0., offset)
                    } else {
                        NSPoint::new(offset, 0.)
                    };
                    let _: () = msg_send![clip,scrollToPoint:p];
                    let [at, visible, content] = metrics(scroll, vertical);
                    let value: f64 = msg_send![thumb, doubleValue];
                    assert_eq!(value, at / (content - visible));
                    let changed = from != knob_rect(thumb);
                    assert_eq!(state(thumb).redraws, count + usize::from(changed));
                    if changed {
                        moved += 1;
                    } else {
                        kept += 1;
                    }
                }
                assert!(moved > 0 && kept > 0);
                assert_eq!(state(thumb).timers, 1);
                assert_eq!(alpha(thumb), 1.);
            }
        });
    }

    #[test]
    fn repeated_scrolling_extends_one_deadline() {
        autoreleasepool(|_| unsafe {
            let scroll = scroll_view();
            attach(scroll, 0x123456);
            let thumb = bar(scroll, true);
            show(thumb);
            let initial = state(thumb).hide_at.unwrap();
            for _ in 0..25 {
                show(thumb);
            }
            assert_eq!(state(thumb).timers, 1);
            let last = state(thumb).hide_at.unwrap();
            assert!(last >= initial);
            let _: () = msg_send![class!(NSObject),cancelPreviousPerformRequestsWithTarget:thumb,selector:sel!(onbitHide:),object:null_mut::<Obj>()];
            hide_when_due(thumb, sel!(onbitHide:), null_mut());
            assert_eq!(state(thumb).hide_at, Some(last));
            assert_eq!(alpha(thumb), 1.);
            assert_eq!(state(thumb).timers, 2);
            let _: () = msg_send![class!(NSObject),cancelPreviousPerformRequestsWithTarget:thumb,selector:sel!(onbitHide:),object:null_mut::<Obj>()];
            edit(thumb, |state| state.hide_at = Some(Instant::now()));
            hide_when_due(thumb, sel!(onbitHide:), null_mut());
            assert!(state(thumb).hide_at.is_none());
        });
    }
}
