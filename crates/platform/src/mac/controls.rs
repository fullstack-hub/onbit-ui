//! Insertions before a control do not change the identity of its action.
//! Match only unclaimed controls of the same family in the same native parent.
use super::*;
use std::{collections::HashMap, sync::OnceLock};

struct TitleRect {
    bounds: NSRect,
    rect: NSRect,
    title: Retained<Obj>,
    line: Option<button_title::RowLine>,
    font: Retained<Obj>,
    appearance: Retained<Obj>,
    state: isize,
    size: usize,
    bezel: usize,
    line_break: usize,
    wraps: bool,
    single_line: bool,
    direction: isize,
    backing_scale: u64,
}
// Bounds, cell configuration, appearance and the complete attributed title
// must match. Keep both the cache and the repeat detector bounded.
thread_local! {
    static TITLE_RECTS: std::cell::RefCell<HashMap<String, TitleRect>> = Default::default();
    static SEEN_TITLES: std::cell::RefCell<[Option<usize>; 1024]> = const {
        std::cell::RefCell::new([None; 1024])
    };
}

#[cfg(test)]
unsafe fn cached_title_rect(cell: Id, view: Id, bounds: NSRect, title: Id) -> NSRect {
    title_layout(cell, view, bounds, title).0
}

unsafe fn title_layout(
    cell: Id,
    view: Id,
    bounds: NSRect,
    title: Id,
) -> (NSRect, Option<button_title::RowLine>) {
    let string: Id = msg_send![title, string];
    if string.is_null() {
        return (msg_send![cell, titleRectForBounds:bounds], None);
    }
    let hash: usize = msg_send![string, hash];
    // A hash collision can only cause an extra cache lookup. The exact title
    // and its attributes are checked before a cached rectangle is used.
    let seen = SEEN_TITLES.with(|seen| {
        let Ok(mut seen) = seen.try_borrow_mut() else {
            return false;
        };
        let slot = &mut seen[hash % 1024];
        let repeated = *slot == Some(hash);
        *slot = Some(hash);
        repeated
    });
    if !seen {
        return (msg_send![cell, titleRectForBounds:bounds], None);
    }
    let utf8: *const std::ffi::c_char = msg_send![string, UTF8String];
    let image: Id = msg_send![cell, image];
    let bordered: bool = msg_send![cell, isBordered];
    if utf8.is_null() || !image.is_null() || bordered {
        return (msg_send![cell, titleRectForBounds:bounds], None);
    }
    let Ok(text) = std::ffi::CStr::from_ptr(utf8).to_str() else {
        return (msg_send![cell, titleRectForBounds:bounds], None);
    };
    if text.len() > 512 {
        return (msg_send![cell, titleRectForBounds:bounds], None);
    }
    let font: Id = msg_send![cell, font];
    let appearance: Id = msg_send![view, effectiveAppearance];
    if font.is_null() || appearance.is_null() {
        return (msg_send![cell, titleRectForBounds:bounds], None);
    }
    let state: isize = msg_send![cell, state];
    let size: usize = msg_send![cell, controlSize];
    let bezel: usize = msg_send![cell, bezelStyle];
    let line_break: usize = msg_send![cell, lineBreakMode];
    let wraps: bool = msg_send![cell, wraps];
    let single_line: bool = msg_send![cell, usesSingleLineMode];
    let direction: isize = msg_send![view, userInterfaceLayoutDirection];
    let window: Id = msg_send![view, window];
    let scale: f64 = if window.is_null() {
        0.
    } else {
        msg_send![window, backingScaleFactor]
    };
    let backing_scale = scale.to_bits();
    TITLE_RECTS.with(|cache| {
        let Ok(mut cache) = cache.try_borrow_mut() else {
            return (msg_send![cell, titleRectForBounds:bounds], None);
        };
        if let Some(saved) = cache.get(text)
            && saved.bounds == bounds
            && Retained::as_ptr(&saved.font) == font
            && Retained::as_ptr(&saved.appearance) == appearance
            && saved.state == state
            && saved.size == size
            && saved.bezel == bezel
            && saved.line_break == line_break
            && saved.wraps == wraps
            && saved.single_line == single_line
            && saved.direction == direction
            && saved.backing_scale == backing_scale
            && msg_send![&*saved.title, isEqualToAttributedString:title]
        {
            return (saved.rect, saved.line.clone());
        }
        let rect: NSRect = msg_send![cell, titleRectForBounds:bounds];
        if cache.len() >= 256 {
            cache.clear();
        }
        let copy: Id = msg_send![title, copy];
        let Some(copy) = Retained::from_raw(copy) else {
            return (rect, None);
        };
        let Some(font) = Retained::retain(font) else {
            return (rect, None);
        };
        let Some(appearance) = Retained::retain(appearance) else {
            return (rect, None);
        };
        // AppKit still handles truncation, line breaks and bidirectional text.
        let line = if direction == 0
            && text
                .chars()
                .all(|c| c == ' ' || c.is_ascii_graphic() || matches!(c, '가'..='힣'))
        {
            button_title::row_line(title, rect)
        } else {
            None
        };
        cache.insert(
            text.to_owned(),
            TitleRect {
                bounds,
                rect,
                title: copy,
                line: line.clone(),
                font,
                appearance,
                state,
                size,
                bezel,
                line_break,
                wraps,
                single_line,
                direction,
                backing_scale,
            },
        );
        (rect, line)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family<'a> {
    Push(Button),
    Check,
    Switch,
    Radio(&'a str),
    Range(i32, i32),
    Row,
    Plain,
}

fn family(ui: &Ui, i: usize) -> Option<Family<'_>> {
    let item = &ui.items[i];
    if item.action.is_empty()
        // A look replaces a button's drawing class. On native choices it
        // only changes colors, synchronized after the control has moved.
        || (matches!(item.kind, Kind::Btn(_)) && ui.looks.contains_key(&i))
        || ui.is_segment(i)
        || ui.picker_part(i).is_some()
        || ui.blockers.contains(&i)
    {
        return None;
    }
    match item.kind {
        Kind::Check(_) => Some(Family::Check),
        Kind::Switch(_) => Some(Family::Switch),
        // The action selector encodes the group. A slider also keeps its limits.
        Kind::Radio { ref group, .. } => Some(Family::Radio(group)),
        Kind::Range(range) => Some(Family::Range(range.min(), range.max())),
        Kind::Btn(style @ (Button::Primary | Button::Normal | Button::Danger)) => {
            Some(Family::Push(style))
        }
        Kind::Btn(Button::Row | Button::ActiveRow) => Some(Family::Row),
        Kind::Btn(Button::Plain | Button::Selected) => Some(Family::Plain),
        _ => None,
    }
}

pub(super) fn match_slots(ui: &Ui, old: &Ui, slots: &mut [Option<usize>]) {
    if !slots
        .iter()
        .enumerate()
        .any(|(i, j)| j.is_none() && family(ui, i).is_some())
    {
        return;
    }
    let mut used = vec![false; old.items.len()];
    for &j in slots.iter().flatten() {
        used[j] = true;
    }
    let mut free = HashMap::new();
    for (j, item) in old.items.iter().enumerate() {
        if !used[j] && !item.action.is_empty() {
            free.insert(item.action.as_str(), j);
        }
    }
    for (i, slot) in slots.iter_mut().enumerate() {
        if slot.is_some() {
            continue;
        }
        let item = &ui.items[i];
        let Some(&j) = free.get(item.action.as_str()) else {
            continue;
        };
        let Some(kind) = family(ui, i) else { continue };
        let was = &old.items[j];
        if family(old, j) != Some(kind)
            || item.handler != was.handler
            || ui.place(i).0 != old.place(j).0
        {
            continue;
        }
        if kind != Family::Check
            && (item.text != was.text || ui.accessible_name(i) != old.accessible_name(j))
        {
            continue;
        }
        free.remove(item.action.as_str());
        *slot = Some(j);
    }
}

// Keep a bounded set of detached, ordinary text buttons for repeated
// transitions such as opening a month grid. The key, accessible title,
// parent and theme must all match. No model or callback is retained.
#[derive(Default)]
pub(super) struct Detached {
    #[cfg(feature = "diagnostics")]
    pub(super) fresh_labels: bool,
    buttons: std::collections::VecDeque<SavedButton>,
    labels: std::collections::VecDeque<SavedLabel>,
}

pub(super) struct SavedLabel {
    area: Option<Box<str>>,
    style: Style,
    centered: bool,
    view: Retained<Obj>,
}

struct SavedButton {
    style: Button,
    action: String,
    text: String,
    area: Option<String>,
    theme: Theme,
    view: Retained<Obj>,
}

impl Detached {
    const LIMIT: usize = 64;
    const CAPTIONS: usize = 32;

    fn button(ui: &Ui, i: usize) -> Option<Button> {
        let it = &ui.items[i];
        let Kind::Btn(style @ (Button::Plain | Button::Normal | Button::Primary | Button::Danger)) =
            it.kind
        else {
            return None;
        };
        (!it.text.is_empty()
            && it.text.len() <= 128
            && it.action.len() <= 256
            && family(ui, i).is_some()
            && ui.accessible_name(i) == it.text
            && ui.is_enabled(i)
            && !ui.shadows.contains_key(&i)
            && ui.item_opacity(i) == 1.
            && ui.item_description(i).is_none()
            && ui.control_tooltip(i).is_none()
            && !ui.window_presses.contains(&it.action)
            && ui.slides.is_empty()
            && it.handler.get::<RowAction>().is_none())
        .then_some(style)
    }

    // Scroll documents have their own coordinate system. Row lists also
    // group their captions and may share layers, so leave them to rows::plan.
    fn caption(ui: &Ui, i: usize) -> Option<Style> {
        let it = &ui.items[i];
        let Kind::Text(style) = it.kind else {
            return None;
        };
        if let Some(a) = ui.scroll_of(i) {
            let area = &ui.scrolls[a];
            if area.key.len() > 256 || rows::label(ui, area).is_some() {
                return None;
            }
        } else if it.syntax.is_some() {
            return None;
        }
        (it.text.len() <= 256
            && static_text::label(it, style) == static_text::label_class()
            && ui.item_opacity(i) == 1.
            && ui.slides.is_empty()
            && !ui.shadows.contains_key(&i)
            && !ui.looks.contains_key(&i)
            && !ui.blockers.contains(&i)
            && ui.control_tooltip(i).is_none()
            && ui.item_description(i).is_none())
        .then_some(style)
    }

    pub(super) unsafe fn take_label(&mut self, ui: &Ui, i: usize, h: i32) -> Option<Id> {
        if self.labels.is_empty() {
            return None;
        }
        let style = Self::caption(ui, i)?;
        let item = &ui.items[i];
        let place = ui.place(i);
        let k = self.labels.iter().rposition(|label| {
            label.area.as_deref() == place.0
                && label.centered == item.centered
                && crate::fonts::same_face(label.style, style)
        })?;
        let saved = self.labels.remove(k)?;
        #[cfg(feature = "diagnostics")]
        let _timing = crate::timing::stage("restore_label");
        let view = Retained::autorelease_ptr(saved.view);
        let (rect, h) = scroll::placement(place, h);
        let mut rect = appkit_frame(rect, h);
        fit_label(&mut rect, &item.text, style);
        let _: () = msg_send![view,setFrame:rect];
        let _: () = msg_send![view,setStringValue:&*ns(&item.text)];
        // A scrolled caption can switch between plain text and inline ink.
        // Restore the base color even if its font and style did not change.
        if style != saved.style || place.0.is_some() {
            let _: () = msg_send![view,setTextColor:color(style.rgb())];
        }
        labels::highlight(view, item, style, ui.theme);
        let _: () = msg_send![view,setWantsLayer:true];
        Some(view)
    }

    // Scrub only after setSubviews: has detached the old view. Retain
    // neither the previous string nor its layer backing between mounts.
    pub(super) unsafe fn store_labels(&mut self, labels: Vec<SavedLabel>) {
        #[cfg(feature = "diagnostics")]
        let _timing = (!labels.is_empty()).then(|| crate::timing::stage("retire_labels"));
        for saved in labels {
            let view = Retained::as_ptr(&saved.view).cast_mut();
            let parent: Id = msg_send![view, superview];
            if !parent.is_null() {
                continue;
            }
            let _: () = msg_send![view,setWantsLayer:false];
            let cell: Id = msg_send![view, cell];
            let _: () = msg_send![cell,setStringValue:objc2_foundation::ns_string!("")];
            if self.labels.len() == Self::CAPTIONS {
                self.labels.pop_front();
            }
            self.labels.push_back(saved);
        }
    }

    // Retain before setSubviews: releases removed views. Never save a
    // live sibling, the pressed button or a keyboard/VoiceOver focus owner.
    pub(super) unsafe fn collect(
        &mut self,
        old: &Ui,
        before: &[Id],
        after: &[Id],
        window: Id,
    ) -> Vec<SavedLabel> {
        let mut labels = vec![];
        if after.len() >= before.len() || before.len() != old.items.len() {
            return labels;
        }
        let mut focus = None;
        let remaining = std::cell::LazyCell::new(|| {
            after
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
        });
        for (i, &view) in before.iter().enumerate() {
            let it = &old.items[i];
            #[cfg(feature = "diagnostics")]
            if self.fresh_labels && matches!(it.kind, Kind::Text(_)) {
                continue;
            }
            if !matches!(
                it.kind,
                Kind::Btn(Button::Plain | Button::Normal | Button::Primary | Button::Danger)
                    | Kind::Text(_)
            ) || after.get(i) == Some(&view)
                || remaining.contains(&view)
            {
                continue;
            }
            let caption = Self::caption(old, i);
            let button = Self::button(old, i);
            let class = match (caption, button) {
                (Some(_), _) if labels.len() < Self::CAPTIONS => static_text::label_class(),
                (_, Some(Button::Plain)) => picker_class(),
                (_, Some(_)) => push_class(),
                _ => continue,
            };
            if !msg_send![view,isMemberOfClass:class] {
                continue;
            }
            if view == *focus.get_or_insert_with(|| msg_send![window, firstResponder])
                || (caption.is_none() && msg_send![view, isHighlighted])
                || msg_send![view, isAccessibilityFocused]
            {
                continue;
            }
            let cell: Id = msg_send![view, cell];
            if msg_send![cell, isAccessibilityFocused] {
                continue;
            }
            let Some(retained) = Retained::retain(view) else {
                continue;
            };
            if let Some(style) = caption {
                labels.push(SavedLabel {
                    area: old.place(i).0.map(Into::into),
                    style,
                    centered: it.centered,
                    view: retained,
                });
                continue;
            }
            let Some(style) = button else { continue };
            if self.buttons.len() == Self::LIMIT {
                self.buttons.pop_front();
            }
            self.buttons.push_back(SavedButton {
                style,
                action: it.action.clone(),
                text: it.text.clone(),
                area: old.place(i).0.map(str::to_owned),
                theme: old.theme,
                view: retained,
            });
        }
        labels
    }

    pub(super) unsafe fn take(&mut self, ui: &Ui, i: usize) -> Option<Id> {
        if self.buttons.is_empty() {
            return None;
        }
        let it = &ui.items[i];
        let style = Self::button(ui, i)?;
        let at = self.buttons.iter().rposition(|b| {
            b.style == style
                && b.action == it.action
                && b.text == it.text
                && b.theme == ui.theme
                && b.area.as_deref() == ui.place(i).0
        })?;
        let saved = self.buttons.remove(at)?;
        let parent: Id = msg_send![&*saved.view, superview];
        if !parent.is_null() {
            return None;
        }
        Some(Retained::autorelease_ptr(saved.view))
    }
}

// Give each NSButton an independent native text cell with its final metrics
// before it has a control view. AppKit's default init also prepares a title
// that would immediately be replaced. Keep stock bezel drawing for pushes.
unsafe fn text_cell(cell: Id, bordered: bool) -> Id {
    let c: Id =
        msg_send![super(cell,class!(NSButtonCell)),initTextCell:objc2_foundation::ns_string!("")];
    if !c.is_null() {
        if bordered {
            let _: () = msg_send![c,setBezelStyle:1_usize];
        } else {
            let _: () = msg_send![c,setBordered:false];
        }
        let _: () = msg_send![c,setFont:font(Style::Body)];
        let _: () = msg_send![c,setLineBreakMode:4_isize];
    }
    c
}

pub(super) fn push_class() -> &'static AnyClass {
    extern "C" fn cell_class(_: &AnyClass, _: Sel) -> &'static AnyClass {
        static CELL: OnceLock<&AnyClass> = OnceLock::new();
        CELL.get_or_init(|| unsafe {
            extern "C" fn initialize(cell: Id, _: Sel) -> Id {
                unsafe { text_cell(cell, true) }
            }
            let mut cls = ClassBuilder::new(c"OnbitPushCell", class!(NSButtonCell)).unwrap();
            cls.add_method(sel!(init), initialize as extern "C" fn(Id, Sel) -> Id);
            cls.register()
        })
    }
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitPushButton", class!(NSButton)).unwrap();
        cls.add_class_method(sel!(cellClass), cell_class as extern "C" fn(_, _) -> _);
        cls.register()
    })
}

// Borderless rows and tabs already have their own layer background. Use the
// cell's text-only drawing path, retaining native press feedback and focus.
pub(super) extern "C" fn borderless_cell(_: &AnyClass, _: Sel) -> &'static AnyClass {
    extern "C" fn draw(cell: Id, _: Sel, rect: NSRect, view: Id) {
        #[cfg(test)]
        BUTTON_DRAWN.set(BUTTON_DRAWN.get() + 1);
        #[cfg(feature = "diagnostics")]
        let _cost = list_measure::span("row_button");
        unsafe {
            let pressed: bool = msg_send![cell, isHighlighted];
            if pressed {
                let _: () =
                    msg_send![super(cell,class!(NSButtonCell)),drawWithFrame:rect,inView:view];
            } else {
                let enabled: bool = msg_send![view, isEnabled];
                let alignment: isize = msg_send![cell, alignment];
                // The labels of a list row are separate fields. Its empty
                // button still draws native press feedback and a focus ring.
                if alignment == 0 {
                    let title: Id = msg_send![cell, title];
                    let len: usize = msg_send![title, length];
                    let image: Id = msg_send![cell, image];
                    if len == 0 && image.is_null() {
                        return;
                    }
                }
                // At 1x AppKit rounds the title baseline before drawing it.
                // Drawing the attributed title separately can shift it a pixel.
                let pixel: NSSize = msg_send![view, convertSizeToBacking:NSSize::new(1., 1.)];
                if enabled && alignment == 0 && pixel.height.abs() == 2. {
                    let title: Id = msg_send![cell, attributedTitle];
                    let (title_rect, line) = title_layout(cell, view, rect, title);
                    if let Some(line) = line {
                        button_title::draw_row(&line, title_rect);
                    } else {
                        let _: () = msg_send![title,drawInRect:title_rect];
                    }
                } else {
                    let _: () = msg_send![super(cell,class!(NSButtonCell)),drawInteriorWithFrame:rect,inView:view];
                }
            }
        }
    }
    static CELL: OnceLock<&AnyClass> = OnceLock::new();
    CELL.get_or_init(|| unsafe {
        extern "C" fn initialize(cell: Id, _: Sel) -> Id {
            unsafe { text_cell(cell, false) }
        }
        let mut cls = ClassBuilder::new(c"OnbitBorderlessCell", class!(NSButtonCell)).unwrap();
        cls.add_method(sel!(init), initialize as extern "C" fn(Id, Sel) -> Id);
        cls.add_method(
            sel!(drawWithFrame:inView:),
            draw as extern "C" fn(Id, Sel, NSRect, Id),
        );
        cls.register()
    })
}

#[test]
fn shifted_controls_follow_their_action_once_in_the_same_parent() {
    let page = |extra: bool, key: &str| {
        let mut ui = Ui::default();
        if extra {
            ui.panel([0, 0, 80, 20], Fill::Card, 4);
        }
        ui.scroll_area(
            [0, 0, 240, 160],
            key,
            ScrollAxes::Vertical,
            [0, 300],
            |ui, _| {
                ui.check(
                    [if extra { 20 } else { 60 }, 10, 150, 32],
                    if extra { "Compact" } else { "Expanded" },
                    Action::message(extra).id("setting"),
                    extra,
                );
                ui.button(
                    [10, 45, 200, 32],
                    "Examples",
                    Action::message(extra).id("row"),
                    if extra {
                        Button::ActiveRow
                    } else {
                        Button::Row
                    },
                );
            },
        );
        ui
    };
    let old = page(false, "list");
    for key in ["list", "other"] {
        let ui = page(true, key);
        let mut slots = ui.reuse_from(&old);
        assert_eq!(slots, [None; 3]);
        match_slots(&ui, &old, &mut slots);
        if key == "list" {
            assert_eq!(slots, [None, Some(0), Some(1)]);
            assert_eq!(ui.items[1].handler.get::<bool>(), Some(&true));
            assert_eq!(ui.items[1].text, "Compact");
        } else {
            assert_eq!(slots, [None; 3]);
        }
    }
}

#[test]
fn moving_choices_keep_their_group_range_name_and_scroll_parent() {
    let page = |left, parent: &str| {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 240, 160],
            parent,
            ScrollAxes::Vertical,
            [0, 300],
            |ui, _| {
                ui.radio_group(
                    [left, 0, 196, 28],
                    &[("a", "Apple"), ("b", "Berry")],
                    "fruit",
                    "a",
                );
                ui.switch([left, 40, 64, 28], "Live", Action::none().id("live"), true);
                ui.range_slider(
                    [left, 80, 150, 28],
                    "Level",
                    "level",
                    forms::SliderRange::new(0, 100, 42).unwrap(),
                );
            },
        );
        ui
    };
    let old = page(0, "form");
    let slots = |ui: &Ui| {
        let mut slots = ui.reuse_from(&old);
        match_slots(ui, &old, &mut slots);
        slots
    };
    let mut ui = page(16, "form");
    assert_eq!(slots(&ui), [Some(0), Some(1), Some(2), Some(3)]);
    assert_eq!(slots(&page(16, "other")), [None; 4]);
    if let Kind::Radio { group, .. } = &mut ui.items[0].kind {
        *group = "another".into();
    }
    ui.segments.insert(1);
    ui.label_action("live", "Live preview");
    ui.items[3].kind = Kind::Range(forms::SliderRange::new(0, 200, 42).unwrap());
    assert_eq!(slots(&ui), [None; 4]);
}

/// Extra decorations between unchanged controls do not change tab order.
type FocusStop<'a> = (Id, (Option<&'a str>, [i32; 4]), bool);
pub(super) fn same_focus_order(old: &Ui, prev: &[Id], ui: &Ui, views: &[Id]) -> bool {
    fn order<'a>(ui: &'a Ui, views: &'a [Id]) -> impl Iterator<Item = FocusStop<'a>> + 'a {
        ui.items
            .iter()
            .zip(views)
            .enumerate()
            .filter_map(|(i, (item, &v))| {
                if item.action.is_empty()
                    && matches!(item.kind, Kind::Text(_) | Kind::Box(..) | Kind::Icon(..))
                {
                    None
                } else {
                    Some((v, ui.place(i), ui.disables(i)))
                }
            })
    }
    old.scrolls.len() == ui.scrolls.len()
        && old
            .scrolls
            .iter()
            .zip(&ui.scrolls)
            .all(|(a, b)| a.key == b.key && a.rect == b.rect)
        && order(old, prev).eq(order(ui, views))
}

#[test]
fn decorations_leave_the_focus_order_intact_but_a_new_control_does_not() {
    let mut old = Ui::default();
    old.button(
        [0, 0, 100, 30],
        "Show",
        Action::none().id("go"),
        Button::Row,
    );
    let mut ui = old.clone();
    ui.text([0, 35, 100, 30], "Extra", Style::Body);
    let view = std::ptr::dangling_mut::<Obj>();
    assert!(same_focus_order(&old, &[view], &ui, &[view, null_mut()]));
    ui.field([0, 70, 100, 30], "Edit", "field", false);
    assert!(!same_focus_order(
        &old,
        &[view],
        &ui,
        &[view, null_mut(), null_mut()]
    ));
}

#[test]
fn borderless_cells_have_the_final_style_before_the_button_attaches() {
    autoreleasepool(|_| unsafe {
        let cell: Retained<Obj> = msg_send![borderless_cell(picker_class(), sel!(cellClass)), new];
        let owner: Id = msg_send![&*cell, controlView];
        assert!(owner.is_null());
        let bordered: bool = msg_send![&*cell, isBordered];
        let mode: isize = msg_send![&*cell, lineBreakMode];
        let face: Id = msg_send![&*cell, font];
        assert!(!bordered);
        assert_eq!(mode, 4);
        let same: bool = msg_send![face,isEqual:font(Style::Body)];
        assert!(same);
        let mut ui = Ui::default();
        ui.gestures.push(Gesture::Choice {
            trigger: "trigger".into(),
            editor: None,
            open: false,
            options: Vec::new(),
        });
        for (key, style, bordered) in [
            ("day", Button::Plain, false),
            ("picked", Button::Selected, false),
            ("trigger", Button::Normal, true),
        ] {
            let i = ui.items.len();
            ui.button([0, 0, 60, 34], "21", Action::none().id(key), style);
            ui.label_action(key, "21일");
            let b = make_button(
                &ui,
                i,
                frame(0., 0., 60., 34.),
                &ns("21"),
                false,
                null_mut(),
            );
            let actual: bool = msg_send![b, isBordered];
            let mask: usize = msg_send![b, focusRingType];
            let title: *const NSString = msg_send![b, title];
            let name: *const NSString = msg_send![b, accessibilityLabel];
            assert_eq!(actual, bordered);
            assert_eq!(mask, 2);
            assert!(!name.is_null() && !title.is_null());
            assert_eq!((*title).to_string().trim(), "21");
            assert_eq!((*name).to_string(), "21일");
        }
    });
}

#[test]
fn push_cells_match_stock_buttons_and_keep_native_actions() {
    autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        for (text, kind, enabled, pressed, theme) in [
            ("열기", Button::Normal, true, false, Theme::Light),
            ("Apply", Button::Primary, true, false, Theme::Dark),
            ("Remove", Button::Danger, true, false, Theme::Light),
            (
                "Download the selected file",
                Button::Normal,
                false,
                false,
                Theme::Dark,
            ),
            ("다음", Button::Normal, true, true, Theme::Dark),
        ] {
            let mut ui = Ui {
                theme,
                ..Ui::default()
            };
            ui.button([0, 0, 120, 36], text, Action::none().id("act"), kind);
            let frame = frame(0., 0., 120., 36.);
            let title = ns(text);
            let candidate = make_button(&ui, 0, frame, &title, false, null_mut());
            let stock = make(class!(NSButton), frame);
            let _: () = msg_send![stock,setTitle:&*title];
            let _: () = msg_send![stock,setAction:sel!(activate:)];
            let _: () = msg_send![stock,setFont:font(Style::Body)];
            let _: () = msg_send![stock,setBezelStyle:1_usize];
            button_appearance(stock, &ui, kind, text);
            let c: Id = msg_send![stock, cell];
            let _: () = msg_send![c,setLineBreakMode:4_isize];
            let _: () = msg_send![stock,setAccessibilityLabel:&*title];
            let props = |view: Id| {
                let _: () = msg_send![view,setEnabled:enabled];
                let cell: Id = msg_send![view, cell];
                let _: () = msg_send![cell,setHighlighted:pressed];
                let label: *const NSString = msg_send![view, accessibilityLabel];
                let displayed: *const NSString = msg_send![view, title];
                let action: Sel = msg_send![view, action];
                assert_eq!(action, sel!(activate:));
                assert!(!label.is_null() && !displayed.is_null());
                assert_eq!((*label).to_string(), text);
                assert_eq!((*displayed).to_string(), text);
                let font_used: Id = msg_send![view, font];
                let same: bool = msg_send![font_used,isEqual:font(Style::Body)];
                assert!(same);
                let break_mode: isize = msg_send![cell, lineBreakMode];
                assert_eq!(break_mode, 4);
                let bordered: bool = msg_send![view, isBordered];
                let bounds: NSRect = msg_send![view, frame];
                let mask: usize = msg_send![view, focusRingType];
                let cell_type: usize = msg_send![cell, type];
                let position: usize = msg_send![cell, imagePosition];
                let highlight: usize = msg_send![cell, highlightsBy];
                let state: usize = msg_send![cell, showsStateBy];
                (
                    bordered, bounds, mask, cell_type, position, highlight, state,
                )
            };
            assert_eq!(props(candidate), props(stock), "{kind:?}");
        }
    });
}

#[test]
fn borderless_button_drawing_matches_native() {
    use objc2::rc::autoreleasepool;
    extern "C" fn native(cell: Id, _: Sel, bounds: NSRect, view: Id) {
        unsafe {
            let pressed: bool = msg_send![cell, isHighlighted];
            if pressed {
                let _: () =
                    msg_send![super(cell,class!(NSButtonCell)),drawWithFrame:bounds,inView:view];
            } else {
                let _: () = msg_send![super(cell,class!(NSButtonCell)),drawInteriorWithFrame:bounds,inView:view];
            }
        }
    }
    autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let mut builder = ClassBuilder::new(c"OnbitNativeProbeCell", class!(NSButtonCell)).unwrap();
        builder.add_method(
            sel!(drawWithFrame:inView:),
            native as extern "C" fn(Id, Sel, NSRect, Id),
        );
        let native_class = builder.register();
        for (text, width, height, style, theme, enabled, pressed) in [
            (
                "Item 00001   •   Record 00001",
                380.,
                32.,
                Button::Row,
                Theme::Light,
                true,
                false,
            ),
            (
                "한글 테스트",
                180.,
                24.,
                Button::Row,
                Theme::Dark,
                true,
                false,
            ),
            (
                "AVATAR",
                100.,
                24.,
                Button::Plain,
                Theme::Light,
                true,
                false,
            ),
            (
                "😀",
                100.,
                24.,
                Button::ActiveRow,
                Theme::Light,
                true,
                false,
            ),
            (
                "متن عربي",
                180.,
                32.,
                Button::Selected,
                Theme::Dark,
                true,
                false,
            ),
            (
                "First line\nSecond line",
                180.,
                40.,
                Button::Row,
                Theme::Light,
                true,
                false,
            ),
            (
                "AVATAR",
                180.,
                32.,
                Button::Selected,
                Theme::Dark,
                true,
                false,
            ),
            (
                "한글 테스트",
                180.,
                32.,
                Button::ActiveRow,
                Theme::Dark,
                true,
                false,
            ),
            (
                "متن عربي",
                180.,
                32.,
                Button::Row,
                Theme::Light,
                true,
                false,
            ),
            (
                "Long text that should be truncated",
                70.,
                24.,
                Button::Row,
                Theme::Light,
                true,
                false,
            ),
            ("Tiny", 5., 3., Button::Row, Theme::Light, true, false),
            (
                "항목 115",
                800.,
                24.,
                Button::Row,
                Theme::Light,
                true,
                false,
            ),
            ("File 128", 320., 25., Button::Row, Theme::Dark, true, false),
            (
                "onbit UI / V2",
                250.,
                27.,
                Button::ActiveRow,
                Theme::Light,
                true,
                false,
            ),
            ("AVgj!_Y", 250., 27., Button::Row, Theme::Dark, true, false),
            (
                "Disabled",
                180.,
                24.,
                Button::Row,
                Theme::Light,
                false,
                false,
            ),
            ("Pressed", 180., 24., Button::Row, Theme::Light, true, true),
        ] {
            let create = |fast: bool| {
                let b = make(picker_class(), frame(0., 0., width, height));
                if !fast {
                    let cell: Id = msg_send![native_class, new];
                    let _: () = msg_send![b,setCell:cell];
                    let _: () = msg_send![cell, release];
                }
                let _: () = msg_send![b,setBordered:false];
                let _: () = msg_send![b,setFont:font(Style::Body)];
                if matches!(style, Button::Row | Button::ActiveRow) {
                    let _: () = msg_send![b,setAlignment:0_isize];
                }
                let _: () = msg_send![b,setEnabled:enabled];
                let mut ui = Ui::default();
                ui.theme = theme;
                button_appearance(b, &ui, style, text);
                let cell: Id = msg_send![b, cell];
                let _: () = msg_send![cell,setLineBreakMode:4_isize];
                let _: () = msg_send![cell,setHighlighted:pressed];
                b
            };
            let native = create(false);
            let candidate = create(true);
            let capture = |child: Id, scale: isize, high_contrast: bool| {
                let root = make(class!(NSView), frame(0., 0., width, height));
                let appearance_name = ns(if theme.is_dark() {
                    "NSAppearanceNameDarkAqua"
                } else {
                    "NSAppearanceNameAqua"
                });
                let name: *const NSString = if high_contrast {
                    if theme.is_dark() {
                        NSAppearanceNameAccessibilityHighContrastDarkAqua
                    } else {
                        NSAppearanceNameAccessibilityHighContrastAqua
                    }
                } else {
                    &*appearance_name
                };
                let appearance: Id = msg_send![class!(NSAppearance),appearanceNamed:name];
                assert!(!appearance.is_null(), "appearance unavailable");
                let _: () = msg_send![root,setAppearance:appearance];
                let _: () = msg_send![root,addSubview:child];
                let bounds: NSRect = msg_send![root, bounds];
                let probe: Id = msg_send![root,bitmapImageRepForCachingDisplayInRect:bounds];
                let natural_width: isize = msg_send![probe, pixelsWide];
                let backing_scale = natural_width as f64 / width;
                let enlarged = frame(
                    0.,
                    0.,
                    width * scale as f64 / backing_scale,
                    height * scale as f64 / backing_scale,
                );
                let bitmap: Id = msg_send![root,bitmapImageRepForCachingDisplayInRect:enlarged];
                let pixel_width: isize = msg_send![bitmap, pixelsWide];
                assert_eq!(pixel_width, width as isize * scale);
                let _: () = msg_send![bitmap,setSize:NSSize::new(width,height)];
                let data: *mut u8 = msg_send![bitmap, bitmapData];
                let stride: usize = msg_send![bitmap, bytesPerRow];
                let high: usize = msg_send![bitmap, pixelsHigh];
                data.write_bytes(0, stride * high);
                let _: () = msg_send![root,cacheDisplayInRect:bounds,toBitmapImageRep:bitmap];
                let pixels = std::slice::from_raw_parts(data, stride * high).to_vec();
                pixels
            };
            for (scale, high_contrast) in [(1, false), (2, false), (1, true), (2, true)] {
                let expected = capture(native, scale, high_contrast);
                // Exercise the first draw and the cached layout with the same appearance.
                let first = capture(candidate, scale, high_contrast);
                assert_eq!(
                    first.iter().zip(&expected).filter(|(a, b)| a != b).count(),
                    0
                );
                let got = capture(candidate, scale, high_contrast);
                if width >= 70. && height >= 24. {
                    let colors: std::collections::HashSet<_> = expected
                        .chunks_exact(4)
                        .map(|pixel| [pixel[0], pixel[1], pixel[2], pixel[3]])
                        .collect();
                    assert!(colors.len() > 1, "native title was not rendered");
                }
                let differences = expected.iter().zip(&got).filter(|(a, b)| a != b).count();
                assert_eq!(
                    differences, 0,
                    "text={text:?} width={width} height={height} style={style:?} theme={theme:?} enabled={enabled} pressed={pressed} scale={scale} high_contrast={high_contrast}"
                );
            }
        }
    });
}

#[test]
fn title_rect_cache_avoids_repeated_native_layout() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn title_rect(cell: Id, _: Sel, bounds: NSRect) -> NSRect {
        CALLS.fetch_add(1, Ordering::Relaxed);
        unsafe { msg_send![super(cell,class!(NSButtonCell)),titleRectForBounds:bounds] }
    }
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        TITLE_RECTS.with(|cache| cache.borrow_mut().clear());
        SEEN_TITLES.with(|seen| seen.borrow_mut().fill(None));
        let mut builder =
            ClassBuilder::new(c"OnbitTitleRectProbeCell", class!(NSButtonCell)).unwrap();
        builder.add_method(
            sel!(titleRectForBounds:),
            title_rect as extern "C" fn(Id, Sel, NSRect) -> NSRect,
        );
        let cell: Id = msg_send![builder.register(), new];
        let view = make(class!(NSButton), frame(0., 0., 180., 24.));
        let _: () = msg_send![view,setCell:cell];
        let _: () = msg_send![cell, release];
        let _: () = msg_send![view,setBordered:false];
        let _: () = msg_send![view,setFont:font(Style::Body)];
        let title_text = ns("Repeated title");
        let _: () = msg_send![view,setTitle:&*title_text];
        let title: Id = msg_send![cell, attributedTitle];
        let bounds = frame(0., 0., 180., 24.);
        CALLS.store(0, Ordering::Relaxed);
        let first = cached_title_rect(cell, view, bounds, title);
        let second = cached_title_rect(cell, view, bounds, title);
        let third = cached_title_rect(cell, view, bounds, title);
        assert_eq!(first, second);
        assert_eq!(second, third);
        assert_eq!(CALLS.load(Ordering::Relaxed), 2);
        let _: () = msg_send![cell,setState:1_isize];
        let _ = cached_title_rect(cell, view, bounds, title);
        assert_eq!(CALLS.load(Ordering::Relaxed), 3);
    });
}

#[test]
fn title_rect_cache_requires_matching_attributes_and_geometry() {
    objc2::rc::autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        TITLE_RECTS.with(|cache| cache.borrow_mut().clear());
        SEEN_TITLES.with(|seen| seen.borrow_mut().fill(None));
        let view = make(picker_class(), frame(0., 0., 180., 24.));
        let _: () = msg_send![view,setBordered:false];
        let _: () = msg_send![view,setFont:font(Style::Body)];
        let _: () = msg_send![view,setAlignment:0_isize];
        let text = ns("Cache test 한글");
        let _: () = msg_send![view,setTitle:&*text];
        let cell: Id = msg_send![view, cell];
        let bounds = frame(0., 0., 180., 24.);
        let title: Id = msg_send![cell, attributedTitle];
        let expected: NSRect = msg_send![cell,titleRectForBounds:bounds];
        assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
        let (rect, line) = title_layout(cell, view, bounds, title);
        assert_eq!(rect, expected);
        assert!(line.is_some());
        let narrow = frame(0., 0., 12., 24.);
        assert!(title_layout(cell, view, narrow, title).1.is_none());
        assert!(title_layout(cell, view, bounds, title).1.is_some());
        TITLE_RECTS.with(|cache| assert_eq!(cache.borrow().len(), 1));

        let _: () = msg_send![cell,setState:1_isize];
        let expected: NSRect = msg_send![cell,titleRectForBounds:bounds];
        assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
        TITLE_RECTS.with(|cache| assert_eq!(cache.borrow().values().next().unwrap().state, 1));

        let new_font: Id = msg_send![class!(NSFont),systemFontOfSize:20.0_f64];
        let _: () = msg_send![view,setFont:new_font];
        let title: Id = msg_send![cell, attributedTitle];
        let resized = frame(0., 0., 180., 40.);
        let expected: NSRect = msg_send![cell,titleRectForBounds:resized];
        assert_eq!(cached_title_rect(cell, view, resized, title), expected);
        TITLE_RECTS.with(|cache| {
            assert_eq!(
                Retained::as_ptr(&cache.borrow().values().next().unwrap().font),
                new_font
            )
        });

        let attributed_font: Id = msg_send![class!(NSFont),systemFontOfSize:30.0_f64];
        let values = [attributed_font];
        let keys = [NSFontAttributeName];
        let attrs: Id = msg_send![class!(NSDictionary),dictionaryWithObjects:values.as_ptr(),forKeys:keys.as_ptr(),count:1_usize];
        let alloc: Id = msg_send![class!(NSAttributedString), alloc];
        let attributed: Id = msg_send![alloc,initWithString:&*text,attributes:attrs];
        let _: () = msg_send![view,setAttributedTitle:attributed];
        let title: Id = msg_send![cell, attributedTitle];
        let expected: NSRect = msg_send![cell,titleRectForBounds:resized];
        assert_eq!(cached_title_rect(cell, view, resized, title), expected);
        TITLE_RECTS.with(|cache| {
            let cache = cache.borrow();
            let saved = cache.values().next().unwrap();
            let equal: bool = msg_send![&*saved.title,isEqualToAttributedString:title];
            assert!(equal);
        });
        let _: () = msg_send![attributed, release];

        TITLE_RECTS.with(|cache| cache.borrow_mut().clear());
        let image: Id = msg_send![class!(NSImage), new];
        let _: () = msg_send![view,setImage:image];
        let title: Id = msg_send![cell, attributedTitle];
        let expected: NSRect = msg_send![cell,titleRectForBounds:bounds];
        assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
        assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
        TITLE_RECTS.with(|cache| assert!(cache.borrow().is_empty()));
        let _: () = msg_send![view,setImage:null_mut::<Obj>()];
        let _: () = msg_send![image, release];

        TITLE_RECTS.with(|cache| cache.borrow_mut().clear());
        let long = ns(&"x".repeat(513));
        let _: () = msg_send![view,setTitle:&*long];
        let title: Id = msg_send![cell, attributedTitle];
        let expected: NSRect = msg_send![cell,titleRectForBounds:bounds];
        assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
        assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
        TITLE_RECTS.with(|cache| assert!(cache.borrow().is_empty()));

        for index in 0..300 {
            let text = ns(&format!("Row {index}"));
            let _: () = msg_send![view,setTitle:&*text];
            let title: Id = msg_send![cell, attributedTitle];
            let expected: NSRect = msg_send![cell,titleRectForBounds:bounds];
            assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
            assert_eq!(cached_title_rect(cell, view, bounds, title), expected);
        }
        TITLE_RECTS.with(|cache| assert!(cache.borrow().len() <= 256));
    });
}

// AppKit can expose the cell instead of its owning NSControl.
#[cfg(any(test, feature = "diagnostics"))]
pub(super) unsafe fn exposed(view: Id) -> Id {
    unsafe extern "C" {
        fn NSAccessibilityUnignoredDescendant(element: Id) -> Id;
    }
    NSAccessibilityUnignoredDescendant(view)
}

#[test]
fn spoken_names_and_picker_state_reach_the_exposed_button() {
    autoreleasepool(|_| unsafe {
        let _: Id = msg_send![class!(NSApplication), sharedApplication];
        let mut ui = Ui::default();
        ui.gestures.push(Gesture::Choice {
            trigger: "open".into(),
            editor: None,
            open: true,
            options: vec!["option".into()],
        });
        for (key, b, text, name, role) in [
            ("icon", Button::Plain, "", "사진 선택", "AXButton"),
            ("edit", Button::Normal, "이름", "이름 바꾸기", "AXButton"),
            ("default", Button::Normal, "Apply", "Apply", "AXButton"),
            ("open", Button::Plain, "Choose", "Choose", "AXPopUpButton"),
            ("option", Button::ActiveRow, "Red", "Red", "AXMenuItem"),
        ] {
            let i = ui.items.len();
            ui.button([0, 0, 100, 36], text, Action::none().id(key), b);
            if text != name {
                ui.label_action(key, name);
            }
            let button = make_button(
                &ui,
                i,
                frame(0., 0., 100., 36.),
                &ns(text),
                false,
                null_mut(),
            );
            let target = exposed(button);
            assert!(!target.is_null());
            let actual: *const NSString = msg_send![target, accessibilityRole];
            let spoken: *const NSString = msg_send![target, accessibilityTitle];
            let shown: *const NSString = msg_send![button, title];
            assert_eq!(actual.as_ref().unwrap().to_string(), role);
            assert_eq!(spoken.as_ref().unwrap().to_string(), name);
            assert_eq!(shown.as_ref().unwrap().to_string().trim(), text);
            if key == "open" {
                let expanded: bool = msg_send![target, isAccessibilityExpanded];
                assert!(expanded);
                picker_accessibility(button, forms::PickerPart::Trigger(false));
                let expanded: bool = msg_send![target, isAccessibilityExpanded];
                assert!(!expanded);
            }
            if key == "option" {
                let selected: bool = msg_send![target, isAccessibilitySelected];
                assert!(selected);
                picker_accessibility(button, forms::PickerPart::Option(false));
                let selected: bool = msg_send![target, isAccessibilitySelected];
                assert!(!selected);
            }
        }
    });
}
