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

pub(super) fn list_button(item: &Item) -> bool {
    matches!(item.kind, Kind::Btn(Button::Row | Button::ActiveRow))
        && item.text.is_empty()
        && matches!(
            item.handler.get::<onbit_core::RowAction>(),
            Some(onbit_core::RowAction::Activate(_))
        )
}

pub(super) unsafe fn rebind(view: Id, ui: &Ui, i: usize) {
    let name = ns(ui.accessible_name(i));
    let identifier = ns(&ui.items[i].action);
    // The list exposes the native cell as its AXButton. The view also
    // handles focus and is used to look up controls by identifier.
    let cell: Id = msg_send![view, cell];
    for target in [view, cell] {
        let _: () = msg_send![target,setAccessibilityIdentifier:&*identifier];
        let _: () = msg_send![target,setAccessibilityTitle:&*name];
        let _: () = msg_send![target,setAccessibilityLabel:&*name];
    }
}

// Draw a native row button and its decorations into a row-sized backing store.
// The list, the button and every label remain separate AppKit controls.
// Never allocate a layer the size of the scrollable document.
fn row_group() -> &'static AnyClass {
    extern "C" fn flipped(_: Id, _: Sel) -> objc2::runtime::Bool {
        objc2::runtime::Bool::YES
    }
    static GROUP: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    GROUP.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitListRow", class!(NSView)).unwrap();
        cls.add_method(
            sel!(isFlipped),
            flipped as extern "C" fn(Id, Sel) -> objc2::runtime::Bool,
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

// The button, labels and icons all use local coordinates. Only the
// row's backing view moves when a complete row is recycled.
pub(super) struct Layout<'a> {
    ui: &'a Ui,
    pub(super) widths: Vec<Option<usize>>,
}

impl<'a> Layout<'a> {
    pub(super) fn new(ui: &'a Ui) -> Self {
        Self {
            ui,
            widths: ui
                .scrolls
                .iter()
                .map(|area| group_width(ui, area))
                .collect(),
        }
    }

    /// Only a rotation of complete groups can keep the existing key loop
    /// during a wheel burst. All other controls must still occupy their slots.
    pub(super) fn rotated(&self, old: &Layout<'_>, slots: &[Option<usize>]) -> bool {
        if self.widths != old.widths
            || self.ui.items.len() != old.ui.items.len()
            || !self.widths.iter().any(Option::is_some)
            || !self
                .ui
                .scrolls
                .iter()
                .zip(&old.ui.scrolls)
                .all(|(a, b)| a.key == b.key && a.rect == b.rect && a.items == b.items)
        {
            return false;
        }
        slots.iter().enumerate().all(|(i, &slot)| {
            let Some(j) = slot else { return false };
            if let Some(index) = self.ui.scroll_of(i)
                && let Some(width) = self.widths[index]
            {
                self.ui.scrolls[index].items.contains(&j) && i.abs_diff(j).is_multiple_of(width)
            } else {
                i == j
                    && self.ui.place(i) == old.ui.place(i)
                    && self.ui.disables(i) == old.ui.disables(i)
            }
        })
    }

    pub(super) fn place(&self, i: usize) -> (Option<&'a str>, [i32; 4]) {
        let [x, y, w, h] = self.ui.items[i].rect;
        let Some(index) = self.ui.scroll_of(i) else {
            return (None, [x, y, w, h]);
        };
        let area = &self.ui.scrolls[index];
        if let Some(width) = self.widths[index] {
            let offset = (i - area.items.start) % width;
            let origin = self.ui.items[i - offset].rect;
            return (
                Some(&area.key),
                [
                    x.saturating_sub(origin[0]),
                    y.saturating_sub(origin[1]),
                    w,
                    h,
                ],
            );
        }
        (Some(&area.key), area.relative([x, y, w, h]))
    }

    pub(super) fn placement(&self, i: usize, height: i32) -> ([i32; 4], i32) {
        scroll::placement(self.place(i), height)
    }
}

// A shared backing store owns the row's selected background. Keep
// native highlighting, keyboard focus and accessibility on the button.
pub(super) unsafe fn background(view: Id) -> Id {
    let parent: Id = msg_send![view, superview];
    if !parent.is_null() && msg_send![parent,isMemberOfClass:row_group()] {
        parent
    } else {
        view
    }
}

pub(super) unsafe fn arrange(
    document: Id,
    ui: &Ui,
    area: &ScrollArea,
    previous: Option<&str>,
    width: Option<usize>,
    views: &[Id],
) {
    let name = label(ui, area);
    announce(document, previous, name);
    let views = &views[area.items.clone()];
    let Some(width) = width else {
        // A list can grow an editor or an overhanging caption.
        // Restore independent layer ownership before detaching the row.
        if previous.is_some() {
            for (&view, item) in views.iter().zip(&ui.items[area.items.clone()]) {
                match item.kind {
                    Kind::Text(_)
                        if msg_send![view,isMemberOfClass:static_text::label_class()]
                            && background(view) != view =>
                    {
                        let _: () = msg_send![view,setWantsLayer:true];
                    }
                    Kind::Btn(Button::ActiveRow) if background(view) != view => {
                        paint_selection(view, ui, Button::ActiveRow);
                    }
                    _ => {}
                }
            }
        }
        scroll::set_children(document, views);
        return;
    };
    let mut children = Vec::with_capacity(views.len() / width);
    for (index, content) in views.chunks_exact(width).enumerate() {
        let button = content[0];
        let item = &ui.items[area.items.start + index * width];
        let [x, y, w, h] = area.relative(item.rect);
        let rect = frame(x.into(), y.into(), w.into(), h.into());
        let parent: Id = msg_send![button, superview];
        let group = if !parent.is_null()
            && msg_send![parent,isMemberOfClass:row_group()]
            && scroll::same_children(parent, content)
        {
            parent
        } else {
            #[cfg(feature = "diagnostics")]
            let _create = list_measure::span("create");
            let group = make(row_group(), rect);
            let _: () = msg_send![group,setAccessibilityElement:false];
            let _: () = msg_send![group,setClipsToBounds:true];
            for &view in content {
                let _: () = msg_send![view,setWantsLayer:false];
            }
            let _: () = msg_send![group,setWantsLayer:true];
            let _: () = msg_send![group,setCanDrawSubviewsIntoLayer:true];
            scroll::set_children(group, content);
            if matches!(item.kind, Kind::Btn(Button::ActiveRow)) {
                paint_selection(group, ui, Button::ActiveRow);
            }
            group
        };
        let current: NSRect = msg_send![group, frame];
        if current != rect {
            let _: () = msg_send![group,setFrame:rect];
        }
        children.push(group);
    }
    scroll::set_children(document, &children);
}
