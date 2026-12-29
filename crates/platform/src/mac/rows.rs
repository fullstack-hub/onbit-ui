//! A row list is an accessibility list around its rows. The names of the rows
//! say their place, the count and the selection.
use super::*;
use onbit_core::Gesture;

pub(super) fn label<'a>(ui: &'a Ui, area: &ScrollArea) -> Option<&'a str> {
    ui.gestures[area.gestures.clone()]
        .iter()
        .rev()
        .find_map(|g| match g {
            Gesture::Rows { label, .. } => Some(label.as_str()),
            _ => None,
        })
}

// A scroll changes row names, not the list that owns them.
unsafe fn announce(document: Id, old: Option<&str>, new: Option<&str>) {
    if old == new {
        return;
    }
    if let Some(name) = new {
        if old.is_none() {
            let _: () = msg_send![document,setAccessibilityElement:true];
            let _: () = msg_send![document,setAccessibilityRole:&*ns("AXList")];
        }
        let _: () = msg_send![document,setAccessibilityLabel:&*ns(name)];
    } else {
        let _: () = msg_send![document,setAccessibilityLabel:null_mut::<Obj>()];
        let _: () = msg_send![document,setAccessibilityRole:null_mut::<Obj>()];
        let _: () = msg_send![document,setAccessibilityElement:false];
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
    let (_, width) = crate::row_slots::template(ui, area)?;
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

pub(super) unsafe fn arrange(
    document: Id,
    ui: &Ui,
    area: &ScrollArea,
    previous: Option<&str>,
    views: &[Id],
) {
    let name = label(ui, area);
    announce(document, previous, name);
    let views = &views[area.items.clone()];
    let Some(width) = name.and_then(|_| group_width(ui, area)) else {
        // A list can grow an editor or a caption outside the row. Give
        // labels leaving a shared backing store their own layers again.
        if previous.is_some() {
            for (&v, item) in views.iter().zip(&ui.items[area.items.clone()]) {
                if matches!(item.kind, Kind::Text(_))
                    && msg_send![v,isMemberOfClass:static_text::label_class()]
                {
                    let parent: Id = msg_send![v, superview];
                    if !parent.is_null()
                        && parent != document
                        && msg_send![parent,isMemberOfClass:decoration_group()]
                    {
                        let _: () = msg_send![v,setWantsLayer:true];
                    }
                }
            }
        }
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
            let _: () = msg_send![group,setClipsToBounds:true];
            for &view in content {
                let _: () = msg_send![view,setWantsLayer:false];
            }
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
