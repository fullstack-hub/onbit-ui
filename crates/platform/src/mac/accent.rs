//! AppKit draws the selected state of a switch, check box and radio button in
//! the accent of the system. With an application accent, a view over the
//! native control draws that state instead. The control keeps input, focus and
//! accessibility.
use super::*;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Shape {
    #[default]
    Switch,
    Check,
    Radio,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Look {
    shape: Shape,
    accent: u32,
    ink: u32,
    /// The fill and the outline of a check box that is off.
    off: Option<(u32, u32)>,
}

#[derive(Clone, Copy, PartialEq)]
struct Mark {
    look: Look,
    state: isize,
    bounds: NSRect,
    direction: isize,
}

thread_local! {
    #[cfg(test)]
    static REDRAWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static LOOKS: RefCell<HashMap<usize, Mark>> = RefCell::default();
}

unsafe fn fill(rgb: u32, rect: NSRect, radius: f64) {
    let part = |shift: u32| f64::from((rgb >> shift) & 255) / 255.;
    let color: Id = msg_send![class!(NSColor), colorWithSRGBRed: part(16), green: part(8), blue: part(0), alpha: 1.0_f64];
    let _: () = msg_send![color, setFill];
    let path: Id = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: rect, xRadius: radius, yRadius: radius];
    let _: () = msg_send![path, fill];
}

/// The controls created by this backend use the system font and standard
/// image placement. AppKit computes the mark via a complete cell layout.
/// Share that result between identical cells, including the accent overlay.
#[derive(Clone, Hash, PartialEq, Eq)]
struct Metrics {
    radio: bool,
    size: usize,
    direction: isize,
    state: isize,
    bounds: [u64; 4],
    appearance: String,
    // None is the shared geometry of plain titles that fit.
    title: Option<String>,
}

// AppKit lays out the entire cell to measure its indicator. Keep the
// preceding batch while filling the next one, so a long form or a theme
// change cannot evict every frequently used geometry at once.
const BATCH: usize = 512;
#[derive(Default)]
struct Marks {
    recent: HashMap<Metrics, NSRect>,
    previous: HashMap<Metrics, NSRect>,
}

impl Marks {
    fn remember(&mut self, key: Metrics, rect: NSRect) {
        if self.recent.len() == BATCH {
            std::mem::swap(&mut self.previous, &mut self.recent);
            self.recent.clear();
        }
        self.recent.insert(key, rect);
    }
}

thread_local! {
    static MARKS: RefCell<Marks> = RefCell::default();
}

fn measure(key: Metrics, compute: impl FnOnce(&Metrics) -> Option<NSRect>) -> Option<NSRect> {
    if let Some(rect) = MARKS.with_borrow(|cache| cache.recent.get(&key).copied()) {
        return Some(rect);
    }
    let prior = MARKS.with_borrow_mut(|cache| cache.previous.remove(&key));
    // AppKit may enter drawing again. Never hold a borrow across the call.
    let rect = prior.or_else(|| compute(&key))?;
    MARKS.with_borrow_mut(|cache| cache.remember(key, rect));
    Some(rect)
}

pub(super) unsafe fn glyph(view: Id, radio: bool) -> Option<NSRect> {
    let bounds: NSRect = msg_send![view, bounds];
    let cell: Id = msg_send![view, cell];
    let compute = || raw_glyph(cell, bounds);
    let button: bool = msg_send![view, isKindOfClass:class!(NSButton)];
    if !button {
        return compute();
    }
    let title: *const NSString = msg_send![view, title];
    if (*title).len() > 96 {
        return compute();
    }
    let appearance: Id = msg_send![view, effectiveAppearance];
    let name: *const NSString = msg_send![appearance, name];
    let key = Metrics {
        radio,
        size: msg_send![view, controlSize],
        direction: msg_send![view, userInterfaceLayoutDirection],
        state: msg_send![view, state],
        bounds: [
            bounds.origin.x,
            bounds.origin.y,
            bounds.size.width,
            bounds.size.height,
        ]
        .map(f64::to_bits),
        appearance: (*name).to_string(),
        title: Some((*title).to_string()),
    };
    measure_title(
        key,
        bounds.size,
        || {
            let title: Id = msg_send![cell, attributedTitle];
            msg_send![title, size]
        },
        compute,
    )
}

fn measure_title(
    key: Metrics,
    size: NSSize,
    text_size: impl FnOnce() -> NSSize,
    compute: impl FnOnce() -> Option<NSRect>,
) -> Option<NSRect> {
    measure(key, |key| {
        // Leading checkboxes and radio marks share their geometry while
        // the title fits on one line. AppKit can move the mark when the
        // title wraps or the control is narrower than its indicator.
        if key.size != 0 || !fits(size, key.title.as_deref().unwrap_or_default(), text_size) {
            return compute();
        }
        let shared = Metrics {
            title: None,
            ..key.clone()
        };
        measure(shared, |_| compute())
    })
}

// Ask for the width only on a title miss, never on a warm draw. Leave
// space for the regular-size indicator, its gap and native padding.
fn fits(size: NSSize, text: &str, text_size: impl FnOnce() -> NSSize) -> bool {
    if size.width < 48.
        || size.height < 18.
        || text.is_empty()
        || !text.chars().all(|ch| matches!(ch, ' '..='~' | '가'..='힣'))
    {
        return false;
    }
    let ink = text_size();
    ink.width > 0.
        && ink.width.ceil() + 32. <= size.width
        && ink.height > 0.
        && ink.height.ceil() <= size.height
}

unsafe fn raw_glyph(cell: Id, bounds: NSRect) -> Option<NSRect> {
    let mut glyph: NSRect = msg_send![cell, imageRectForBounds: bounds];
    let side = glyph.size.width.min(glyph.size.height);
    if !(8.0..=32.0).contains(&side) || (glyph.size.width - glyph.size.height).abs() > 4.0 {
        return None;
    }
    glyph.origin.x += (glyph.size.width - side) / 2.0;
    glyph.origin.y += (glyph.size.height - side) / 2.0;
    glyph.size = NSSize::new(side, side);
    Some(glyph)
}

extern "C" fn draw(view: Id, _: Sel, _: NSRect) {
    unsafe {
        let control: Id = msg_send![view, superview];
        let state: isize = msg_send![control, state];
        // AppKit can draw a transient state during a click. The next update
        // must restore the model even if it rejected that change.
        let Some(look) = LOOKS.with_borrow_mut(|looks| {
            let mark = looks.get_mut(&(view as usize))?;
            mark.state = state;
            Some(mark.look)
        }) else {
            return;
        };
        if state == 0
            && let (Some((inside, line)), Some(rect)) =
                (look.off, glyph(control, look.shape == Shape::Radio))
        {
            let side = rect.size.width;
            let [x, y] = [rect.origin.x, rect.origin.y];
            // The system casts a shadow around its own box below.
            let around = frame(x - 2., y - 2., side + 4., side + 4.);
            fill(inside, around, side * 0.3 + 2.);
            fill(line, rect, side * 0.3);
            fill(
                inside,
                frame(x + 1., y + 1., side - 2., side - 2.),
                side * 0.3 - 1.,
            );
            return;
        }
        // On, or partly on for a check box.
        if state != 1 && !(state == -1 && look.shape == Shape::Check) {
            return;
        }
        if look.shape == Shape::Switch {
            let bounds: NSRect = msg_send![view, bounds];
            let size: NSSize = msg_send![control, intrinsicContentSize];
            let [w, h] = [size.width, size.height];
            let track = frame(
                (bounds.size.width - w) / 2.,
                (bounds.size.height - h) / 2.,
                w,
                h,
            );
            fill(look.accent, track, h / 2.);
            // The wide knob of current systems, or the round one before.
            let knob = if w / h > 2. { h * 4. / 3. } else { h - 4. };
            let knob = frame(
                track.origin.x + w - knob - 2.,
                track.origin.y + 2.,
                knob,
                h - 4.,
            );
            fill(look.ink, knob, (h - 4.) / 2.);
            return;
        }
        let Some(rect) = glyph(control, look.shape == Shape::Radio) else {
            return;
        };
        let side = rect.size.width;
        let [x, y] = [rect.origin.x, rect.origin.y];
        if look.shape == Shape::Radio {
            fill(look.accent, rect, side / 2.);
            let dot = side * 0.4;
            let inset = (side - dot) / 2.;
            fill(look.ink, frame(x + inset, y + inset, dot, dot), dot / 2.);
            return;
        }
        fill(look.accent, rect, side * 0.27);
        let mark: Id = msg_send![class!(NSBezierPath), bezierPath];
        // The button is flipped, so larger y is lower.
        let at = |dx: f64, dy: f64| NSPoint::new(x + side * dx, y + side * dy);
        if state == -1 {
            let _: () = msg_send![mark, moveToPoint: at(0.26, 0.5)];
            let _: () = msg_send![mark, lineToPoint: at(0.74, 0.5)];
        } else {
            let _: () = msg_send![mark, moveToPoint: at(0.24, 0.52)];
            let _: () = msg_send![mark, lineToPoint: at(0.43, 0.71)];
            let _: () = msg_send![mark, lineToPoint: at(0.76, 0.3)];
        }
        let _: () = msg_send![mark, setLineWidth: side * 0.13];
        let part = |shift: u32| f64::from((look.ink >> shift) & 255) / 255.;
        let color: Id = msg_send![class!(NSColor), colorWithSRGBRed: part(16), green: part(8), blue: part(0), alpha: 1.0_f64];
        let _: () = msg_send![color, setStroke];
        let _: () = msg_send![mark, stroke];
    }
}

extern "C" fn flipped(view: Id, _: Sel) -> objc2::runtime::Bool {
    let control: Id = unsafe { msg_send![view, superview] };
    if control.is_null() {
        return objc2::runtime::Bool::YES;
    }
    unsafe { msg_send![control, isFlipped] }
}

extern "C" fn hit(_: Id, _: Sel, _: NSPoint) -> Id {
    null_mut()
}

extern "C" fn freed(view: Id, _: Sel) {
    let _ = LOOKS.try_with(|looks| looks.borrow_mut().remove(&(view as usize)));
    unsafe {
        let _: () = msg_send![super(view, class!(NSView)), dealloc];
    }
}

fn class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"OnbitAccent", class!(NSView)).unwrap();
        class.add_method(sel!(drawRect:), draw as extern "C" fn(Id, Sel, NSRect));
        class.add_method(
            sel!(isFlipped),
            flipped as extern "C" fn(Id, Sel) -> objc2::runtime::Bool,
        );
        class.add_method(sel!(hitTest:), hit as extern "C" fn(Id, Sel, NSPoint) -> Id);
        class.add_method(sel!(dealloc), freed as extern "C" fn(Id, Sel));
        class.register()
    })
}

unsafe fn existing(control: Id) -> Id {
    let list: Id = msg_send![control, subviews];
    let count: usize = msg_send![list, count];
    for index in 0..count {
        let view: Id = msg_send![list, objectAtIndex: index];
        if msg_send![view, isKindOfClass: class()] {
            return view;
        }
    }
    null_mut()
}

/// Cover or uncover one control, and draw its current state.
unsafe fn apply(control: Id, look: Option<Look>, same_layout: bool) {
    let mut view = existing(control);
    let Some(look) = look else {
        if !view.is_null() {
            let _: () = msg_send![view, removeFromSuperview];
        }
        return;
    };
    let bounds: NSRect = msg_send![control, bounds];
    if view.is_null() {
        view = make(class(), bounds);
        // Width and height follow the control.
        let _: () = msg_send![view, setAutoresizingMask: 18_usize];
        let _: () = msg_send![control, addSubview: view];
    }
    let mark = Mark {
        look,
        state: msg_send![control, state],
        bounds,
        direction: msg_send![control, userInterfaceLayoutDirection],
    };
    let before = LOOKS.with_borrow_mut(|looks| looks.insert(view as usize, mark));
    let current: NSRect = msg_send![view, frame];
    if current != bounds {
        let _: () = msg_send![view, setFrame: bounds];
    } else if same_layout && before == Some(mark) {
        return;
    }
    #[cfg(test)]
    REDRAWS.set(REDRAWS.get() + 1);
    let _: () = msg_send![view, setNeedsDisplay: true];
}

pub(super) unsafe fn sync(ui: &Ui, views: &[Id], old: &Ui, previous: &[Id]) {
    let custom = crate::bars::app_accent(ui.theme);
    let (accent, ink) = ui.theme.pair(Fill::Blue);
    for (index, (item, &view)) in ui.items.iter().zip(views).enumerate() {
        let shape = match item.kind {
            Kind::Range(_) => {
                // NSSlider draws the filled track itself. Clear a reused
                // slider's override when it returns to the system accent.
                let fill = ui
                    .look_accent(index)
                    .map(|(fill, _)| fill)
                    .or(custom.then_some(accent));
                let track = fill.map_or(null_mut(), |rgb| color(rgb));
                let current: Id = msg_send![view, trackFillColor];
                if current != track
                    && (current.is_null() || track.is_null() || !msg_send![current,isEqual:track])
                {
                    let _: () = msg_send![view, setTrackFillColor: track];
                }
                continue;
            }
            Kind::Switch(_) => Shape::Switch,
            Kind::Check(_) => Shape::Check,
            Kind::Radio { .. } if !ui.is_segment(index) => Shape::Radio,
            _ => continue,
        };
        let own = ui.look_accent(index);
        let look = own
            .or(custom.then_some((accent, ink)))
            .map(|(accent, ink)| Look {
                shape,
                accent,
                ink,
                off: ui.look_box(index),
            });
        let same_layout = previous.get(index) == Some(&view)
            && old.theme == ui.theme
            && old.items[index].text == item.text
            && old.disables(index) == ui.disables(index);
        apply(view, look, same_layout);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicIsize, Ordering};

    #[test]
    fn slider_uses_the_look_fill_and_restores_the_native_track() {
        let mut ui = Ui::default();
        let look = onbit_core::Look::new().accent(Fill::Rgb(0xd14c20), Fill::Card);
        ui.look(look, |ui| {
            let range = forms::SliderRange::new(0, 100, 50).unwrap();
            ui.range_slider([0, 0, 160, 24], "Volume", "volume", range);
        });
        unsafe {
            let slider = make(class!(NSSlider), frame(0., 0., 160., 24.));
            sync(&ui, &[slider], &Ui::default(), &[]);
            let track: Id = msg_send![slider, trackFillColor];
            assert!(!track.is_null());
            let matches: bool = msg_send![track, isEqual:color(0xd14c20)];
            assert!(matches);
            ui.looks.clear();
            sync(&ui, &[slider], &Ui::default(), &[]);
            let track: Id = msg_send![slider, trackFillColor];
            assert!(track.is_null());
        }
    }

    unsafe fn pixel(view: Id, x: f64, y: f64) -> [f64; 3] {
        let bounds: NSRect = msg_send![view, bounds];
        let image: Id = msg_send![view, bitmapImageRepForCachingDisplayInRect: bounds];
        // The view draws over what the buffer holds, which is not cleared.
        let data: *mut u8 = msg_send![image, bitmapData];
        let row: isize = msg_send![image, bytesPerRow];
        let high: isize = msg_send![image, pixelsHigh];
        data.write_bytes(0, (row * high) as usize);
        let _: () = msg_send![view, cacheDisplayInRect: bounds, toBitmapImageRep: image];
        let wide: isize = msg_send![image, pixelsWide];
        let scale = wide as f64 / bounds.size.width;
        let color: Id = msg_send![image, colorAtX: (x * scale) as isize, y: (y * scale) as isize];
        [
            msg_send![color, redComponent],
            msg_send![color, greenComponent],
            msg_send![color, blueComponent],
        ]
    }

    /// Stands for an `NSSwitch`, which sizes itself on the main thread only, and
    /// tests run on other threads.
    fn switch() -> &'static AnyClass {
        extern "C" fn state(_: Id, _: Sel) -> isize {
            1
        }
        extern "C" fn size(_: Id, _: Sel) -> NSSize {
            NSSize::new(54., 24.)
        }
        static CLASS: OnceLock<&AnyClass> = OnceLock::new();
        CLASS.get_or_init(|| unsafe {
            let mut class = ClassBuilder::new(c"OnbitAccentProbe", class!(NSView)).unwrap();
            class.add_method(sel!(state), state as extern "C" fn(Id, Sel) -> isize);
            class.add_method(
                sel!(intrinsicContentSize),
                size as extern "C" fn(Id, Sel) -> NSSize,
            );
            class.register()
        })
    }

    static STATE: AtomicIsize = AtomicIsize::new(0);

    /// Stands for a check box, whose image AppKit loads on the main thread only.
    fn check_box() -> &'static AnyClass {
        extern "C" fn state(_: Id, _: Sel) -> isize {
            STATE.load(Ordering::Relaxed)
        }
        extern "C" fn cell(view: Id, _: Sel) -> Id {
            view
        }
        extern "C" fn image(_: Id, _: Sel, _: NSRect) -> NSRect {
            frame(4., 4., 16., 16.)
        }
        static CLASS: OnceLock<&AnyClass> = OnceLock::new();
        CLASS.get_or_init(|| unsafe {
            let mut class = ClassBuilder::new(c"OnbitCheckProbe", class!(NSView)).unwrap();
            class.add_method(sel!(state), state as extern "C" fn(Id, Sel) -> isize);
            class.add_method(sel!(cell), cell as extern "C" fn(Id, Sel) -> Id);
            class.add_method(
                sel!(imageRectForBounds:),
                image as extern "C" fn(Id, Sel, NSRect) -> NSRect,
            );
            class.register()
        })
    }

    #[test]
    fn a_look_outlines_a_check_box_that_is_off() {
        let mut ui = Ui::default();
        let look = onbit_core::Look::new()
            .fill(Fill::Rgb(0x101010))
            .border(Fill::Rgb(0x00c000))
            .accent(Fill::Rgb(0xc00000), Fill::Rgb(0xffffff));
        let r = [0, 0, 24, 24];
        ui.look(look, |ui| ui.check(r, "", Action::none().id("c"), false));
        autoreleasepool(|_| unsafe {
            let control = make(check_box(), frame(0., 0., 24., 24.));
            sync(&ui, &[control], &Ui::default(), &[]);
            let view = existing(control);
            let rect = glyph(control, false).unwrap();
            let [x, y] = [
                rect.origin.x + rect.size.width / 2.,
                rect.origin.y + rect.size.height / 2.,
            ];
            let [red, green, blue] = pixel(view, x, y);
            assert!(red < 0.2 && green < 0.2 && blue < 0.2);
            let [red, green, _] = pixel(view, rect.origin.x + 0.5, y);
            assert!(green > 0.4 && red < 0.3, "{red} {green}");
            // Detached test views never set needsDisplay, even after an
            // explicit request. Count the calls at the invalidation site.
            let repaint = |now: &Ui, before: &Ui| {
                let initial = REDRAWS.get();
                sync(now, &[control], before, &[control]);
                REDRAWS.get() != initial
            };
            assert!(!repaint(&ui, &ui));
            // AppKit paints a click first. A rejected change must restore
            // the original mark even when the application model is unchanged.
            STATE.store(1, Ordering::Relaxed);
            let [red, green, _] = pixel(view, rect.origin.x + 0.5, y);
            assert!(red > green, "{red} {green}");
            STATE.store(0, Ordering::Relaxed);
            assert!(repaint(&ui, &ui));
            let [red, green, _] = pixel(view, rect.origin.x + 0.5, y);
            assert!(green > red, "the unselected outline should return");
            assert!(!repaint(&ui, &ui));
            STATE.store(-1, Ordering::Relaxed);
            assert!(repaint(&ui, &ui));
            STATE.store(0, Ordering::Relaxed);
            assert!(repaint(&ui, &ui));
            let mut changed = ui.clone();
            changed.items[0].text = "Longer label".into();
            assert!(repaint(&changed, &ui));
            let _: () = msg_send![control,setFrameSize:NSSize::new(96.,28.)];
            assert!(repaint(&changed, &changed));
            let actual: NSRect = msg_send![view, frame];
            assert_eq!(actual.size, NSSize::new(96., 28.));
            let mut recolored = changed.clone();
            recolored.looks.insert(
                0,
                onbit_core::Look::new().accent(Fill::Rgb(0x0bbbbb), Fill::Card),
            );
            assert!(repaint(&recolored, &changed));
            assert!(!repaint(&recolored, &recolored));
        });
    }

    #[test]
    fn only_an_application_accent_covers_the_selected_controls() {
        let mut ui = Ui::default();
        let r = [0, 0, 80, 30];
        ui.switch(r, "Sync", Action::none().id("sync"), true);
        autoreleasepool(|_| unsafe {
            let control = make(switch(), frame(0., 0., 80., 30.));
            sync(&ui, &[control], &Ui::default(), &[]);
            assert!(existing(control).is_null(), "the system accent stays");
            ui.apply_theme(Theme::Light.with_colors(0x008000, 0x800080));
            sync(&ui, &[control], &Ui::default(), &[]);
            let view = existing(control);
            assert!(!view.is_null());
            let none: Id = msg_send![view, hitTest: NSPoint::new(40., 15.)];
            assert!(none.is_null());
            let [red, green, blue] = pixel(view, 20., 15.);
            assert!(green > red && green > blue, "{red} {green} {blue}");
            ui.apply_theme(Theme::Light);
            sync(&ui, &[control], &Ui::default(), &[]);
            assert!(existing(control).is_null());
            // A look colors one control without an accent of the application.
            let own = onbit_core::Look::new().accent(Fill::Rgb(0xc00000), Fill::Rgb(0xffffff));
            ui.looks.insert(0, own);
            sync(&ui, &[control], &Ui::default(), &[]);
            let [red, green, blue] = pixel(existing(control), 20., 15.);
            assert!(red > green && red > blue, "{red} {green} {blue}");
        });
    }
}

#[test]
fn repeated_indicator_layout_respects_direction_and_kind() {
    let calls = std::cell::Cell::new(0);
    for (radio, direction) in [(false, 0), (false, 1), (true, 0)] {
        for _ in 0..20 {
            let key = Metrics {
                radio,
                direction,
                size: 0,
                state: 1,
                bounds: [0, 0, 80, 30],
                appearance: "Aqua".into(),
                title: Some("선택".into()),
            };
            let mark = frame(if direction == 0 { 0. } else { 64. }, 0., 16., 16.);
            assert_eq!(
                measure(key, |_| {
                    calls.set(calls.get() + 1);
                    Some(mark)
                }),
                Some(mark)
            );
        }
    }
    assert_eq!(calls.get(), 3);
}

#[test]
fn long_forms_reuse_measured_indicators_across_themes_and_prune_cold_titles() {
    MARKS.with_borrow_mut(|cache| *cache = Marks::default());
    let key = |i: usize| Metrics {
        radio: false,
        direction: 0,
        size: 0,
        state: 1,
        bounds: [0, 0, 120, 24],
        appearance: if i.is_multiple_of(2) {
            "Aqua"
        } else {
            "DarkAqua"
        }
        .into(),
        title: Some(format!("Option {}", i / 2)),
    };
    let rect = frame(0., 0., 16., 16.);
    for i in 0..BATCH {
        assert_eq!(measure(key(i), |_| Some(rect)), Some(rect));
    }
    for i in 0..BATCH {
        assert_eq!(measure(key(i), |_| panic!("evicted too early")), Some(rect));
    }
    for i in BATCH..4 * BATCH {
        assert_eq!(measure(key(i), |_| Some(rect)), Some(rect));
        assert_eq!(measure(key(0), |_| panic!("lost active title")), Some(rect));
    }
    MARKS.with_borrow(|cache| {
        assert!(cache.recent.len() + cache.previous.len() <= 2 * BATCH);
        assert!(!cache.recent.contains_key(&key(1)));
        assert!(!cache.previous.contains_key(&key(1)));
    });
    assert_eq!(measure(key(1), |_| None), None);
    assert_eq!(measure(key(1), |_| Some(rect)), Some(rect));
}

#[test]
fn fitting_titles_share_the_mark_but_wrapped_and_complex_titles_keep_their_layout() {
    MARKS.with_borrow_mut(|cache| *cache = Marks::default());
    let key = |text: &str| Metrics {
        radio: false,
        direction: 0,
        size: 0,
        state: 0,
        bounds: [0., 0., 160., 34.].map(f64::to_bits),
        appearance: "Aqua".into(),
        title: Some(text.to_owned()),
    };
    let size = NSSize::new(160., 34.);
    let fits = || NSSize::new(60., 16.);
    let center = frame(0., 9., 16., 16.);
    let wrapped = frame(0., 1., 16., 16.);
    assert_eq!(
        measure_title(key("Draft"), size, fits, || Some(center)),
        Some(center)
    );
    for caption in ["Option B", "선택"] {
        assert_eq!(
            measure_title(key(caption), size, fits, || panic!(
                "remeasured identical mark"
            )),
            Some(center)
        );
        assert_eq!(
            measure_title(
                key(caption),
                size,
                || panic!("warm title"),
                || panic!("warm mark")
            ),
            Some(center)
        );
    }
    for text in ["Line one\nLine two", "خيار", "🗂"] {
        assert_eq!(
            measure_title(
                key(text),
                size,
                || panic!("not a plain title"),
                || Some(wrapped)
            ),
            Some(wrapped)
        );
    }
    assert_eq!(
        measure_title(
            key("Too wide"),
            size,
            || NSSize::new(128.5, 16.),
            || Some(wrapped)
        ),
        Some(wrapped)
    );
    assert_eq!(
        measure_title(
            key("Too tall"),
            size,
            || NSSize::new(20., 34.5),
            || Some(wrapped)
        ),
        Some(wrapped)
    );
    for mut other in [key("Right"), key("Dark"), key("On"), key("Radio")] {
        match other.title.as_deref().unwrap() {
            "Right" => other.direction = 1,
            "Dark" => other.appearance = "DarkAqua".into(),
            "On" => other.state = 1,
            _ => other.radio = true,
        }
        assert_eq!(measure_title(other, size, fits, || None), None);
    }
}
