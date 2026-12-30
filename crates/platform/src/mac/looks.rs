//! Colors and corners that the application chose. AppKit's cells ask for the
//! background and the title of each state, so a button, a field and a text
//! view stay the system's controls. Entering a new state marks that view only.
use super::*;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy)]
struct State {
    painted: Painted,
    enabled: bool,
    hovered: bool,
}

thread_local! {
    static STATES: RefCell<HashMap<usize, State>> = RefCell::default();
}

fn state(view: Id) -> Option<State> {
    STATES
        .try_with(|states| states.borrow().get(&(view as usize)).copied())
        .ok()
        .flatten()
}

unsafe fn redraw(view: Id) {
    let _: () = msg_send![view, setNeedsDisplay: true];
}

unsafe fn held(view: Id, state: State) -> Held {
    let window: Id = msg_send![view, window];
    let focus: Id = if window.is_null() || !msg_send![window, isKeyWindow] {
        null_mut()
    } else {
        msg_send![window, firstResponder]
    };
    let field: bool = msg_send![view, isKindOfClass: class!(NSTextField)];
    let focused = !focus.is_null()
        && if field {
            let editor: Id = msg_send![view, currentEditor];
            focus == editor
        } else {
            focus == view
        };
    let button: bool = msg_send![view, isKindOfClass: class!(NSButton)];
    let pressed = button && msg_send![view, isHighlighted];
    Held {
        hovered: state.hovered && state.enabled,
        pressed,
        // Text shows its edge however the focus came.
        focused: focused && (!button || !cues::hidden()),
    }
}

unsafe fn paint_shape(bounds: NSRect, radius: i32, paint: Paint) {
    let shape = |inset: f64| -> Id {
        let rect = frame(
            bounds.origin.x + inset,
            bounds.origin.y + inset,
            bounds.size.width - 2. * inset,
            bounds.size.height - 2. * inset,
        );
        let most = rect.size.width.min(rect.size.height) / 2.;
        let radius = (f64::from(radius) - inset).clamp(0., most.max(0.));
        msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: rect, xRadius: radius, yRadius: radius]
    };
    if let Some(fill) = paint.fill {
        let _: () = msg_send![color(fill), setFill];
        let _: () = msg_send![shape(0.), fill];
    }
    if let Some((rgb, width)) = paint.border {
        let width = f64::from(width);
        let _: () = msg_send![color(rgb), setStroke];
        let path = shape(width / 2.);
        let _: () = msg_send![path, setLineWidth: width];
        let _: () = msg_send![path, stroke];
    }
}

/// Draw the background of a cell. False for a control without a look.
pub(super) unsafe fn background(view: Id) -> bool {
    let Some(state) = state(view) else {
        return false;
    };
    let bounds: NSRect = msg_send![view, bounds];
    let paint = state.painted.at(held(view, state));
    paint_shape(bounds, state.painted.radius, paint);
    true
}

/// The space that a field keeps free beside its text.
pub(super) fn padding(view: Id) -> [f64; 2] {
    // The cell itself leaves two units on both sides.
    state(view).map_or([0.; 2], |state| {
        state.painted.padding.map(|n| f64::from((n - 2).max(0)))
    })
}

/// The color of the hint in an empty text area.
pub(super) fn hint(view: Id) -> Option<u32> {
    Some(state(view)?.painted.hint)
}

/// The color and radius of the outline of a focused text area.
pub(super) fn ring(view: Id) -> Option<(u32, i32)> {
    let painted = state(view)?.painted;
    let focused = Held {
        focused: true,
        ..Held::default()
    };
    let border = painted.at(focused).border.filter(|_| painted.own_ring);
    Some((border?.0, painted.radius))
}

unsafe fn title(text: Id, ink: u32) -> Retained<Obj> {
    let copy: Id = msg_send![text, mutableCopy];
    let length: usize = msg_send![copy, length];
    let range = objc2_foundation::NSRange::new(0, length);
    let _: () = msg_send![copy, addAttribute: NSForegroundColorAttributeName, value: color(ink), range: range];
    Retained::from_raw(copy).expect("a title")
}

extern "C" fn draw_cell(cell: Id, _: Sel, rect: NSRect, view: Id) {
    unsafe {
        background(view);
        let _: () =
            msg_send![super(cell, class!(NSButtonCell)), drawInteriorWithFrame: rect, inView: view];
    }
}

extern "C" fn draw_title(cell: Id, _: Sel, text: Id, rect: NSRect, view: Id) -> NSRect {
    unsafe {
        let Some(state) = state(view) else {
            return msg_send![super(cell, class!(NSButtonCell)), drawTitle: text, withFrame: rect, inView: view];
        };
        let text = title(text, state.painted.at(held(view, state)).ink);
        msg_send![super(cell, class!(NSButtonCell)), drawTitle: &*text, withFrame: rect, inView: view]
    }
}

extern "C" fn title_rect(cell: Id, _: Sel, bounds: NSRect) -> NSRect {
    unsafe {
        let mut rect: NSRect =
            msg_send![super(cell, class!(NSButtonCell)), titleRectForBounds: bounds];
        let view: Id = msg_send![cell, controlView];
        if let Some(state) = state(view) {
            let [before, after] = state.painted.padding.map(f64::from);
            rect.origin.x = bounds.origin.x + before;
            rect.size.width = (bounds.size.width - before - after).max(1.);
        }
        rect
    }
}

extern "C" fn highlighted(cell: Id, _: Sel, on: objc2::runtime::Bool) {
    unsafe {
        let _: () = msg_send![super(cell, class!(NSButtonCell)), setHighlighted: on];
        let view: Id = msg_send![cell, controlView];
        if !view.is_null() {
            redraw(view);
        }
    }
}

/// A segment is a radio button for keyboard navigation and accessibility.
/// AppKit otherwise only tracks a radio button's mark and title, even when
/// the segment paints the entire cell.
extern "C" fn hit(cell: Id, _: Sel, event: Id, rect: NSRect, view: Id) -> usize {
    unsafe {
        let segment: bool = msg_send![view, isKindOfClass: editing::segment_class()];
        if !segment {
            return msg_send![super(cell, class!(NSButtonCell)), hitTestForEvent: event,
                inRect: rect, ofView: view];
        }
        let location: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![view, convertPoint: location, fromView: null_mut::<Obj>()];
        let inside: bool = msg_send![view, mouse: point, inRect: rect];
        if !inside {
            return 0;
        }
        const CONTENT: usize = 1; // NSCellHitContentArea
        const TRACKABLE: usize = 1 << 2; // NSCellHitTrackableArea
        let enabled: bool = msg_send![cell, isEnabled];
        if enabled {
            CONTENT | TRACKABLE
        } else {
            CONTENT
        }
    }
}

fn cell_class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"OnbitLookCell", class!(NSButtonCell)).unwrap();
        class.add_method(
            sel!(hitTestForEvent:inRect:ofView:),
            hit as extern "C" fn(Id, Sel, Id, NSRect, Id) -> usize,
        );
        class.add_method(
            sel!(drawWithFrame:inView:),
            draw_cell as extern "C" fn(Id, Sel, NSRect, Id),
        );
        class.add_method(
            sel!(drawTitle:withFrame:inView:),
            draw_title as extern "C" fn(Id, Sel, Id, NSRect, Id) -> NSRect,
        );
        class.add_method(
            sel!(titleRectForBounds:),
            title_rect as extern "C" fn(Id, Sel, NSRect) -> NSRect,
        );
        class.add_method(
            sel!(setHighlighted:),
            highlighted as extern "C" fn(Id, Sel, objc2::runtime::Bool),
        );
        class.register()
    })
}

extern "C" fn cell_of_button(_: &AnyClass, _: Sel) -> &'static AnyClass {
    cell_class()
}

extern "C" fn mask(view: Id, _: Sel) {
    unsafe {
        let bounds: NSRect = msg_send![view, bounds];
        let radius = state(view).map_or(7., |state| f64::from(state.painted.radius));
        let shape: Id = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: bounds, xRadius: radius, yRadius: radius];
        let _: () = msg_send![shape, fill];
    }
}

/// The AppKit class that the class of an object was built on. The object's own
/// superclass can be the class that asks: a segment is built on the look button,
/// and AppKit puts a class of its own below a view that it observes.
pub(super) unsafe fn appkit_class(object: Id) -> &'static AnyClass {
    let own = |class: &AnyClass| class.name().to_bytes().starts_with(b"Onbit");
    let mut class: &'static AnyClass = &*objc2::ffi::object_getClass(object);
    let mut found = false;
    while let Some(above) = class.superclass() {
        if own(class) {
            found = true;
        } else if found {
            break;
        }
        class = above;
    }
    class
}

/// Call the method of the class that a look class was built on.
macro_rules! inherited {
    ($view:expr, $($message:tt)*) => {{
        let class = appkit_class($view);
        msg_send![super($view, class), $($message)*]
    }};
}

extern "C" fn focused(view: Id, _: Sel) -> objc2::runtime::Bool {
    unsafe {
        if state(view).is_some() {
            redraw(view);
        }
        inherited!(view, becomeFirstResponder)
    }
}

extern "C" fn unfocused(view: Id, _: Sel) -> objc2::runtime::Bool {
    unsafe {
        if state(view).is_some() {
            redraw(view);
        }
        inherited!(view, resignFirstResponder)
    }
}

extern "C" fn edited(view: Id, _: Sel, note: Id) {
    unsafe {
        if state(view).is_some() {
            redraw(view);
        }
        inherited!(view, textDidEndEditing: note)
    }
}

extern "C" fn freed(view: Id, _: Sel) {
    let _ = STATES.try_with(|states| states.borrow_mut().remove(&(view as usize)));
    unsafe { inherited!(view, dealloc) }
}

/// A field class draws its edge again when the keyboard enters or leaves.
pub(super) fn extend_field(class: &mut ClassBuilder) {
    type Answer = extern "C" fn(Id, Sel) -> objc2::runtime::Bool;
    unsafe {
        class.add_method(sel!(becomeFirstResponder), focused as Answer);
        class.add_method(
            sel!(textDidEndEditing:),
            edited as extern "C" fn(Id, Sel, Id),
        );
        class.add_method(sel!(dealloc), freed as extern "C" fn(Id, Sel));
    }
}

pub(super) fn button_class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"OnbitLookButton", class!(NSButton)).unwrap();
        class.add_class_method(sel!(cellClass), cell_of_button as extern "C" fn(_, _) -> _);
        class.add_method(
            sel!(focusRingMaskBounds),
            picker_mask_bounds as extern "C" fn(Id, Sel) -> NSRect,
        );
        class.add_method(sel!(drawFocusRingMask), mask as extern "C" fn(Id, Sel));
        type Answer = extern "C" fn(Id, Sel) -> objc2::runtime::Bool;
        class.add_method(sel!(becomeFirstResponder), focused as Answer);
        class.add_method(sel!(resignFirstResponder), unfocused as Answer);
        class.add_method(sel!(dealloc), freed as extern "C" fn(Id, Sel));
        class.register()
    })
}

extern "C" fn draw_area(view: Id, _: Sel, _: NSRect) {
    unsafe { background(view) };
}

/// Keep the text and its scroll bar off the edge.
extern "C" fn tile(view: Id, _: Sel) {
    unsafe {
        let _: () = msg_send![super(view, class!(NSScrollView)), tile];
        let clip: Id = msg_send![view, contentView];
        let mut rect: NSRect = msg_send![clip, frame];
        rect.origin.y += 2.;
        rect.size.height = (rect.size.height - 4.).max(1.);
        let _: () = msg_send![clip, setFrame: rect];
    }
}

/// The scroll view of a text area with a look.
pub(super) fn area_class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"OnbitLookArea", class!(NSScrollView)).unwrap();
        class.add_method(sel!(drawRect:), draw_area as extern "C" fn(Id, Sel, NSRect));
        class.add_method(sel!(tile), tile as extern "C" fn(Id, Sel));
        class.add_method(sel!(dealloc), freed as extern "C" fn(Id, Sel));
        class.register()
    })
}

/// Set what AppKit keeps itself, after a view was made or its look changed.
unsafe fn dress(view: Id, item: &Item, painted: &Painted, enabled: bool) {
    // Off, since the edge of the look shows the focus; or the system's ring.
    let ring = if painted.own_ring { 1_usize } else { 2_usize };
    let style = match item.kind {
        Kind::Btn(style) => Some(style),
        // A segment looks like a centered button.
        Kind::Radio { .. } => Some(Button::Normal),
        _ => None,
    };
    if let Some(style) = style {
        let _: () = msg_send![view, setBordered: false];
        let _: () = msg_send![view, setFocusRingType: ring];
        let _: () = msg_send![view, setFont: font(painted.font)];
        let row = matches!(style, Button::Row | Button::ActiveRow);
        let _: () = msg_send![view, setAlignment: if row { 0_isize } else { 1 }];
        let cell: Id = msg_send![view, cell];
        // The look shows a press. AppKit would lighten the title as well.
        let _: () = msg_send![cell, setHighlightsBy: 0_usize];
        let _: () = msg_send![cell, setLineBreakMode: 4_isize];
    }
    match item.kind {
        Kind::Field(_) => {
            let _: () = msg_send![view, setBezeled: false];
            let _: () = msg_send![view, setBordered: false];
            let _: () = msg_send![view, setDrawsBackground: false];
            let _: () = msg_send![view, setFocusRingType: ring];
            let _: () = msg_send![view, setFont: font(painted.font)];
            let ink = painted.at(Held::default()).ink;
            let _: () = msg_send![view, setTextColor: color(ink)];
            let text = ns(&item.text);
            let values = [color(painted.hint), font(painted.font)];
            let keys = [NSForegroundColorAttributeName, NSFontAttributeName];
            let attributes: Id = msg_send![class!(NSDictionary), dictionaryWithObjects: values.as_ptr(), forKeys: keys.as_ptr(), count: values.len()];
            let alloc: Id = msg_send![class!(NSAttributedString), alloc];
            let hint: Id = msg_send![alloc, initWithString: &*text, attributes: attributes];
            let _: () = msg_send![view, setPlaceholderAttributedString: hint];
            let _: () = msg_send![hint, release];
        }
        Kind::TextArea => {
            let _: () = msg_send![view, setBorderType: 0_usize];
            let _: () = msg_send![view, setDrawsBackground: false];
            let editor = editing::editor(view);
            let _: () = msg_send![editor, setDrawsBackground: false];
            let _: () = msg_send![editor, setFont: font(painted.font)];
            if enabled {
                let ink = color(painted.at(Held::default()).ink);
                let _: () = msg_send![editor, setTextColor: ink];
                let _: () = msg_send![editor, setInsertionPointColor: ink];
            }
        }
        _ => {}
    }
    redraw(view);
}

unsafe fn cast(view: Id, shadow: Option<Shadow>, radius: i32) {
    let layer: Id = msg_send![view, layer];
    if layer.is_null() {
        return;
    }
    let Some(shadow) = shadow else {
        let _: () = msg_send![layer, setShadowOpacity: 0_f32];
        return;
    };
    let bounds: NSRect = msg_send![view, bounds];
    let most = bounds.size.width.min(bounds.size.height) / 2.;
    let radius = f64::from(radius).clamp(0., most.max(0.));
    let path = CGPathCreateWithRoundedRect(bounds, radius, radius, std::ptr::null());
    let _: () = msg_send![layer, setShadowPath: path];
    CGPathRelease(path);
    let cg: *const std::ffi::c_void = msg_send![color(shadow.color), CGColor];
    let _: () = msg_send![layer, setShadowColor: cg];
    let [x, y] = shadow.offset.map(f64::from);
    let _: () = msg_send![layer, setShadowOffset: NSSize::new(x, -y)];
    // Core Animation blurs over about twice its radius.
    let _: () = msg_send![layer, setShadowRadius: f64::from(shadow.blur.max(0)) / 2.];
    let _: () = msg_send![layer, setShadowOpacity: shadow.opacity.clamp(0., 1.) as f32];
}

/// Set the look again on a view whose hint was replaced.
pub(super) unsafe fn redress(view: Id, item: &Item) {
    if let Some(state) = state(view) {
        dress(view, item, &state.painted, state.enabled);
    }
}

/// Apply after the states, which set the text color of a disabled text area.
pub(super) unsafe fn sync(ui: &Ui, old: &Ui, views: &[Id], previous: &[Id]) {
    if !ui.shadows.is_empty() || !old.shadows.is_empty() {
        for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
            if let Kind::Box(_, radius) = item.kind {
                cast(view, ui.shadows.get(&index).copied(), radius);
            }
        }
    }
    // A changed caption elsewhere does not change the selection on every
    // button. A reordered or replaced view can still carry an old selection.
    let before = std::cell::LazyCell::new(|| (0..old.items.len()).any(|i| old.is_selected(i)));
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        if !matches!(item.kind, Kind::Btn(_)) || ui.picker_part(index).is_some() {
            continue;
        }
        let selected = ui.is_selected(index);
        if previous.get(index) == Some(&view)
            && old.picker_part(index).is_none()
            && old.is_selected(index) == selected
        {
            continue;
        }
        if selected || *before {
            let _: () = msg_send![view, setAccessibilitySelected: selected];
        }
    }
    for (&index, hint) in &ui.placeholders {
        if let Some(&view) = views.get(index) {
            editing::set_hint(view, hint);
        }
    }
    for &index in ui.looks.keys() {
        let (Some(painted), Some(&view)) = (ui.painted(index), views.get(index)) else {
            continue;
        };
        let before = state(view);
        let next = State {
            painted,
            enabled: !ui.disables(index),
            hovered: before.is_some_and(|state| state.hovered),
        };
        let same =
            before.is_some_and(|state| state.painted == painted && state.enabled == next.enabled);
        if !same {
            STATES.with_borrow_mut(|states| states.insert(view as usize, next));
            dress(view, &ui.items[index], &painted, next.enabled);
        }
    }
}

/// Redraw the controls that the pointer entered or left. Called for pointer
/// events and after a render, so nothing runs while the pointer rests.
pub(super) unsafe fn hover(host: &Host, inside: bool) {
    if host.ui.looks.is_empty() || host.root.is_null() {
        return;
    }
    let window = host.window;
    let active = inside
        && (msg_send![window, isKeyWindow]
            || crate::frame::popup().is_some_and(|popup| !popup.focusable));
    let over = if active {
        let location: NSPoint = msg_send![window, mouseLocationOutsideOfEventStream];
        let point: NSPoint =
            msg_send![host.root, convertPoint: location, fromView: null_mut::<Obj>()];
        let (w, h) = host.app.size();
        let x = point.x.floor() as i32;
        let y = (f64::from(h) - point.y).floor() as i32;
        if x >= 0 && x < w && y >= 0 && y < h {
            host.ui.hovered(x, y)
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    enter(host, &over);
}

unsafe fn enter(host: &Host, over: &[usize]) {
    for &index in host.ui.looks.keys() {
        let Some(&view) = host.views.get(index) else {
            continue;
        };
        let hovered = over.contains(&index);
        let changed = STATES.with_borrow_mut(|states| {
            states
                .get_mut(&(view as usize))
                .is_some_and(|state| std::mem::replace(&mut state.hovered, hovered) != hovered)
        });
        if changed {
            redraw(view);
        }
    }
}

/// The window became the key window or no longer is.
pub(super) fn activation(key: bool) {
    HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else { return };
        let Some(host) = slot.as_ref() else { return };
        unsafe {
            hover(host, key);
            for &index in host.ui.looks.keys() {
                if let Some(&view) = host.views.get(index) {
                    redraw(view);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILL: u32 = 0x204060;
    const HOVER: u32 = 0x40a040;
    const PRESS: u32 = 0xa04040;
    const EDGE: u32 = 0x00c0ff;

    fn look() -> Look {
        Look::new()
            .fill(Fill::Rgb(FILL))
            .ink(Style::Color(0xffffff))
            .hovered(Shade::new().fill(Fill::Rgb(HOVER)))
            .pressed(Shade::new().fill(Fill::Rgb(PRESS)))
            .focused(Shade::new().border(Fill::Rgb(EDGE)))
            .radius(10)
    }

    /// The pixels of a view over black, one per unit.
    pub(crate) unsafe fn pixels(view: Id) -> (usize, Vec<u32>) {
        let bounds: NSRect = msg_send![view, bounds];
        let image: Id = msg_send![view, bitmapImageRepForCachingDisplayInRect: bounds];
        let data: *mut u8 = msg_send![image, bitmapData];
        let row: isize = msg_send![image, bytesPerRow];
        let high: isize = msg_send![image, pixelsHigh];
        data.write_bytes(0, (row * high) as usize);
        let _: () = msg_send![view, cacheDisplayInRect: bounds, toBitmapImageRep: image];
        let wide: isize = msg_send![image, pixelsWide];
        let scale = wide as f64 / bounds.size.width;
        let space: Id = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let (w, h) = (bounds.size.width as usize, bounds.size.height as usize);
        let at = |n: usize| ((n as f64 + 0.5) * scale) as isize;
        let mut found = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let color: Id = msg_send![image, colorAtX: at(x), y: at(y)];
                let color: Id = msg_send![color, colorUsingColorSpace: space];
                let alpha: f64 = msg_send![color, alphaComponent];
                let parts: [f64; 3] = [
                    msg_send![color, redComponent],
                    msg_send![color, greenComponent],
                    msg_send![color, blueComponent],
                ];
                found.push(parts.into_iter().fold(0, |out, part| {
                    (out << 8) | (part * alpha * 255.).round() as u32
                }));
            }
        }
        (w, found)
    }

    fn near(a: u32, b: u32) -> bool {
        [16, 8, 0]
            .into_iter()
            .all(|s| ((a >> s) & 255).abs_diff((b >> s) & 255) <= 6)
    }

    unsafe fn button(ui: &Ui, index: usize) -> Id {
        let [_, _, w, h] = ui.items[index].rect;
        let rect = frame(0., 0., w.into(), h.into());
        let title = ns(&ui.items[index].text);
        let view = make_button(ui, index, rect, &title, false, null_mut());
        let _: () = msg_send![view, setFrame: rect];
        view
    }

    #[test]
    fn selection_stays_on_the_right_button_when_siblings_move() {
        objc2::rc::autoreleasepool(|_| unsafe {
            let mut a = Ui::default();
            a.button(
                [0, 0, 100, 30],
                "First",
                Action::none().id("first"),
                Button::Selected,
            );
            a.button(
                [0, 30, 100, 30],
                "Second",
                Action::none().id("second"),
                Button::Plain,
            );
            let first = make(class!(NSButton), frame(0., 0., 100., 30.));
            let second = make(class!(NSButton), frame(0., 30., 100., 30.));
            let selected = |button: Id| -> bool { msg_send![button, isAccessibilitySelected] };
            let views = [first, second];
            sync(&a, &Ui::default(), &views, &[]);
            assert!(selected(first));
            let mut b = a.clone();
            b.items[1].text = "Updated".into();
            sync(&b, &a, &views, &views);
            assert!(selected(first));
            let swapped = [second, first];
            sync(&b, &b, &swapped, &views);
            assert!(selected(second));
            assert!(!selected(first));
            let mut c = b.clone();
            c.selections.insert(0, false);
            sync(&c, &b, &swapped, &swapped);
            assert!(!selected(second));
        });
    }

    #[test]
    fn a_segment_and_an_observed_control_reach_the_appkit_class() {
        autoreleasepool(|_| unsafe {
            let bounds = frame(0., 0., 80., 30.);
            for (class, above) in [
                (button_class(), class!(NSButton)),
                (editing::segment_class(), class!(NSButton)),
                (area_class(), class!(NSScrollView)),
            ] {
                let view = make(class, bounds);
                assert_eq!(appkit_class(view), above);
                // As AppKit does with a view that it observes.
                let name = std::ffi::CString::new(format!("Observed_{class}")).unwrap();
                let observed = ClassBuilder::new(&name, class).unwrap().register();
                objc2::ffi::object_setClass(view, observed);
                assert_eq!(appkit_class(view), above);
                let _: bool = msg_send![view, becomeFirstResponder];
                let _: bool = msg_send![view, resignFirstResponder];
                let _: () = msg_send![view, removeFromSuperview];
            }
        });
    }

    #[test]
    fn a_native_button_draws_the_colors_of_its_states() {
        autoreleasepool(|_| unsafe {
            let mut ui = Ui::default();
            let id = Action::none().id("a");
            ui.look(look(), |ui| {
                ui.button([0, 0, 120, 40], "Hg", id, Button::Plain)
            });
            let view = button(&ui, 0);
            sync(&ui, &Ui::default(), &[view], &[]);
            assert!(msg_send![view, isKindOfClass: class!(NSButton)]);
            let edge = |view| {
                let (w, all) = pixels(view);
                (all[20 * w + 6], all[0], all)
            };
            let (body, corner, all) = edge(view);
            assert!(near(body, FILL), "{body:06x}");
            assert!(near(corner, 0), "{corner:06x}");
            assert!(all.iter().any(|&c| near(c, 0xffffff)), "the title is white");
            STATES.with_borrow_mut(|s| s.get_mut(&(view as usize)).unwrap().hovered = true);
            assert!(near(edge(view).0, HOVER));
            let _: () = msg_send![view, highlight: true];
            let (body, _, all) = edge(view);
            assert!(near(body, PRESS), "{body:06x}");
            assert!(all.iter().any(|&c| near(c, 0xffffff)), "the title stays");
            let _: () = msg_send![view, highlight: false];
            assert!(near(edge(view).0, HOVER));
        });
    }

    #[test]
    fn a_segment_tracks_the_whole_cell_even_with_a_short_title() {
        autoreleasepool(|_| unsafe {
            for title in ["창", "디스플레이", "전면", "후면"] {
                let rect = frame(0., 0., 166., 30.);
                let view = make(editing::segment_class(), rect);
                let _: () = msg_send![view, setButtonType: 4_usize];
                let _: () = msg_send![view, setImagePosition: 0_usize];
                let _: () = msg_send![view, setTitle: &*ns(title)];
                let cell: Id = msg_send![view, cell];
                let hit = |x: f64, y: f64| -> usize {
                    let point: NSPoint = msg_send![view, convertPoint: NSPoint::new(x, y), toView: null_mut::<Obj>()];
                    let event: Id = msg_send![class!(NSEvent), mouseEventWithType: 1_usize,
                        location: point, modifierFlags: 0_usize, timestamp: 0_f64,
                        windowNumber: 0_isize, context: null_mut::<Obj>(), eventNumber: 1_isize,
                        clickCount: 1_isize, pressure: 1_f32];
                    msg_send![cell, hitTestForEvent: event, inRect: rect, ofView: view]
                };
                for y in [1., 15., 29.] {
                    for i in 0..=16 {
                        let x = 1. + f64::from(i) * 164. / 16.;
                        assert_eq!(hit(x, y), 5, "{title} at ({x}, {y})");
                    }
                }
                for (x, y) in [(-1., 15.), (167., 15.), (83., -1.), (83., 31.)] {
                    assert_eq!(hit(x, y), 0);
                }
                let _: () = msg_send![view, setEnabled: false];
                assert_eq!(hit(83., 15.), 1);
            }
        });
    }

    #[test]
    fn a_segment_draws_its_look_and_has_the_radio_role() {
        autoreleasepool(|_| unsafe {
            let mut ui = Ui::default();
            let shape = SegmentLook {
                option: Look::new().fill(Fill::Rgb(FILL)),
                chosen: Look::new().fill(Fill::Rgb(HOVER)),
            };
            ui.segments(shape, |ui| {
                ui.radio_group([0, 0, 240, 30], &[("a", "A"), ("b", "B")], "t", "b");
            });
            let views: Vec<Id> = ui
                .items
                .iter()
                .map(|item| {
                    let [_, _, w, h] = item.rect;
                    let rect = frame(0., 0., w.into(), h.into());
                    // Not of the radio type here: AppKit lays such a cell
                    // out on the main thread only, which a test is not on.
                    make(editing::segment_class(), rect)
                })
                .collect();
            sync(&ui, &Ui::default(), &views, &[]);
            for (view, fill) in views.iter().zip([FILL, HOVER]) {
                let (w, all) = pixels(*view);
                let h = all.len() / w;
                // Where a radio button has its mark, and at the other end.
                // Both take the look.
                for x in [8, w - 8] {
                    assert!(near(all[h / 2 * w + x], fill), "{:06x}", all[h / 2 * w + x]);
                }
                let role: *const NSString = msg_send![*view, accessibilityRole];
                assert_eq!((*role).to_string(), "AXRadioButton");
            }
        });
    }

    #[test]
    fn a_title_as_wide_as_the_room_of_the_look_is_not_cut_off() {
        autoreleasepool(|_| unsafe {
            for label in ["Block", "Underline", "Default monospace font", "한국어"] {
                let font = Style::Custom(Font::new(12.));
                // The advance of the label, without the margin of `measure`.
                let text = crate::fonts::measure(label, font).0 - 4;
                let shape = PickerLook {
                    trigger: Look::new().ink(font),
                    ..PickerLook::default()
                };
                let width = text + shape.trigger_extra_width();
                // The ink that shows of the label in a trigger of this width.
                let shown = |width: i32| {
                    let mut ui = Ui::default();
                    ui.picker_look(shape, |ui| {
                        ui.select([0, 0, width, 30], label, false, "p", &[])
                    });
                    let at = ui.items.iter().position(|item| item.action == "p:toggle");
                    let at = at.expect("a trigger");
                    let view = button(&ui, at);
                    sync(&ui, &Ui::default(), &[view; 8][..ui.items.len()], &[]);
                    let (w, all) = pixels(view);
                    let h = all.len() / w;
                    // Where the whole label lies, after the padding.
                    let end = ((10 + text + 2) as usize).min(w - 2);
                    (2..h - 2)
                        .flat_map(|y| all[y * w + 2..y * w + end].to_vec())
                        .collect::<Vec<_>>()
                };
                let whole = shown(width + 200);
                let need = (width - 20..width + 20)
                    .find(|&w| shown(w) == whole)
                    .unwrap_or(i32::MAX);
                assert!(need <= width, "{label}: {need} of {width}");
                // The sum is not wider than it has to be.
                assert!(need >= width - 2, "{label}: {need} of {width}");
            }
        });
    }

    #[test]
    fn an_edge_replaces_the_ring_and_padding_moves_a_row() {
        autoreleasepool(|_| unsafe {
            let mut ui = Ui::default();
            let id = Action::none().id("a");
            let edged = look().border(Fill::Rgb(EDGE)).padding(40, 0);
            ui.look(edged, |ui| {
                ui.button([0, 0, 120, 40], "HH", id, Button::Row)
            });
            let view = button(&ui, 0);
            sync(&ui, &Ui::default(), &[view], &[]);
            let ring: usize = msg_send![view, focusRingType];
            assert_eq!(ring, 1);
            let (w, all) = pixels(view);
            assert!(near(all[20 * w], EDGE), "{:06x}", all[20 * w]);
            let ink = (0..w).find(|x| (8..32).any(|y| near(all[y * w + x], 0xffffff)));
            assert!(ink.is_some_and(|x| (38..50).contains(&x)), "{ink:?}");
        });
    }

    #[test]
    fn a_field_and_a_text_area_take_the_colors() {
        autoreleasepool(|_| unsafe {
            let mut ui = Ui::default();
            ui.look(look().border(Fill::Rgb(EDGE)), |ui| {
                ui.field([0, 0, 160, 36], "Hint", "f", false);
                ui.placeholder("Hint", |ui| ui.text_area([0, 0, 160, 80], "Notes", "n"));
            });
            let field = make(editing::field_class(false), frame(0., 0., 160., 36.));
            let area = editing::create(&ui, 1, frame(0., 0., 160., 80.), "", 1.);
            sync(&ui, &Ui::default(), &[field, area], &[]);
            for view in [field, area] {
                let (w, all) = pixels(view);
                assert!(near(all[18 * w + 150], FILL), "{:06x}", all[18 * w + 150]);
                assert!(near(all[18 * w], EDGE), "{:06x}", all[18 * w]);
                assert!(near(all[0], 0), "{:06x}", all[0]);
            }
            let ink = |view| {
                let (_, all) = pixels(view);
                all.iter().filter(|&&c| c != FILL && !near(c, FILL)).count()
            };
            let hinted = ink(area);
            editing::set_hint(area, "");
            assert!(hinted > ink(area) + 20, "the hint shows while it is empty");
        });
    }
}
