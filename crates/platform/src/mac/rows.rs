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

// Keep a native cell's decorative children on a row-sized backing store.
// The list, the button and every label remain separate AppKit controls.
// Never allocate a layer the size of the scrollable document.
fn decoration_group() -> &'static AnyClass {
    extern "C" fn flipped(_: Id, _: Sel) -> objc2::runtime::Bool {
        objc2::runtime::Bool::YES
    }
    static GROUP: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    GROUP.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitRowDecorations", class!(NSView)).unwrap();
        cls.add_method(
            sel!(isFlipped),
            flipped as extern "C" fn(Id, Sel) -> objc2::runtime::Bool,
        );
        cls.add_method(
            sel!(hitTest:),
            pass_through as extern "C" fn(Id, Sel, NSPoint) -> Id,
        );
        cls.register()
    })
}

fn group_width(ui: &Ui, area: &ScrollArea) -> Option<usize> {
    if !ui.slides.is_empty() {
        return None;
    }
    let (_, width) = template(ui, area)?;
    if width < 3 {
        return None;
    }
    for row in ui.items[area.items.clone()].chunks_exact(width) {
        let [x, y, w, h] = row[0].rect;
        if w <= 0
            || h <= 0
            || w > area.rect[2]
            || h > area.rect[3]
            || !row[1..].iter().all(|item| {
                let [a, b, c, d] = item.rect;
                a >= x
                    && b >= y
                    && a.saturating_add(c) <= x.saturating_add(w)
                    && b.saturating_add(d) <= y.saturating_add(h)
            })
        {
            return None;
        }
    }
    Some(width)
}

pub(super) unsafe fn arrange(document: Id, ui: &Ui, area: &ScrollArea, views: &[Id]) {
    let views = &views[area.items.clone()];
    let Some(width) = group_width(ui, area) else {
        scroll::set_children(document, views);
        return;
    };
    let mut children = Vec::with_capacity(views.len() / width * 2);
    for row in views.chunks_exact(width) {
        let button = row[0];
        let content = &row[1..];
        let rect: NSRect = msg_send![button, frame];
        let parent: Id = msg_send![content[0], superview];
        let group = if !parent.is_null()
            && msg_send![parent,isMemberOfClass:decoration_group()]
            && {
                // A different template can split an old group. Its other
                // children must still be owned when we visit the next row.
                let subviews: Id = msg_send![parent, subviews];
                let count: usize = msg_send![subviews, count];
                count == content.len()
            }
            && content.iter().all(|&v| {
                let owner: Id = msg_send![v, superview];
                owner == parent
            }) {
            parent
        } else {
            #[cfg(feature = "diagnostics")]
            let _create = list_measure::span("create");
            let group = make(decoration_group(), rect);
            let _: () = msg_send![group,setAccessibilityElement:false];
            let _: () = msg_send![group,setWantsLayer:true];
            let _: () = msg_send![group,setCanDrawSubviewsIntoLayer:true];
            group
        };
        // Children use the same flipped coordinates as the document, including
        // after a recycled row moves to a different offset.
        let current: NSRect = msg_send![group, frame];
        if current != rect {
            let _: () = msg_send![group,setFrame:rect];
        }
        let bounds: NSRect = msg_send![group, bounds];
        if bounds.origin != rect.origin {
            let _: () = msg_send![group,setBoundsOrigin:rect.origin];
        }
        scroll::set_children(group, content);
        children.extend([button, group]);
    }
    scroll::set_children(document, &children);
}
