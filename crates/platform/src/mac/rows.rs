//! A row list is an accessibility list around its rows. The names of the rows
//! say their place, the count and the selection.
use super::*;
use onbit_core::Gesture;
pub(super) mod values;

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

pub(super) unsafe fn plan(
    layout: &Layout<'_>,
    old: &Layout<'_>,
    views: &[Id],
    window: Id,
) -> Vec<Option<usize>> {
    let focus = std::cell::LazyCell::new(|| -> Id { msg_send![window, firstResponder] });
    let pinned = |index: usize| {
        let view = views[index];
        view == *focus || msg_send![view, isHighlighted] || msg_send![view, isAccessibilityFocused]
    };
    if let Some(mapping) = layout.shifted(old, pinned) {
        return mapping;
    }
    let (ui, old) = (layout.ui, old.ui);
    let mut mapping = ui.reuse_from(old);
    labels::match_slots(ui, old, &mut mapping);
    controls::match_slots(ui, old, &mut mapping);
    // A new accessible action needs its own native identity, even when
    // the visible title did not change.
    for (i, prior) in mapping.iter_mut().enumerate() {
        if let Some(j) = *prior
            && matches!(ui.items[i].kind, Kind::Btn(_))
            && ui.accessible_name(i) != old.accessible_name(j)
        {
            *prior = None;
        }
    }
    crate::row_slots::recycle(ui, old, &mut mapping, pinned);
    labels::match_moved(ui, old, &mut mapping);
    mapping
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
    #[cfg(feature = "diagnostics")]
    let _timing = list_measure::span("row_rebind");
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

// A grouped row has an empty borderless button with no rollover art.
// Preserve NSView tracking, including explicit tips. Mouse down, tracking
// during a press and accessibility still belong to NSButton.
unsafe fn grouped_button(view: Id) -> bool {
    let parent: Id = msg_send![view, superview];
    !parent.is_null() && msg_send![parent,isMemberOfClass:row_group()]
}

pub(super) extern "C" fn reset_cursor(view: Id, selector: Sel) {
    unsafe {
        if grouped_button(view) {
            passive_cursor(view, selector);
        } else {
            let _: () = msg_send![super(view, class!(NSButton)), resetCursorRects];
        }
    }
}

pub(super) extern "C" fn update_tracking(view: Id, selector: Sel) {
    unsafe {
        if grouped_button(view) {
            passive_tracking(view, selector);
        } else {
            let _: () = msg_send![super(view, class!(NSButton)), updateTrackingAreas];
        }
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

// An image view can install a private layer for its image. AppKit can
// then give every caption above it another layer, even though none asks
// for one. Keep a column of stacked labels together above the image.
// The labels retain their own native cells, frames and accessibility order.
pub(super) fn captions() -> &'static AnyClass {
    static GROUP: std::sync::OnceLock<&AnyClass> = std::sync::OnceLock::new();
    GROUP.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitCaptions", row_group()).unwrap();
        cls.add_method(
            sel!(hitTest:),
            pass_through as extern "C" fn(Id, Sel, NSPoint) -> Id,
        );
        cls.register()
    })
}

unsafe fn install(group: Id, content: &[Id]) {
    let n = content
        .iter()
        .rev()
        .take_while(|&&v| msg_send![v,isMemberOfClass:static_text::label_class()])
        .count();
    let split = content.len() - n;
    if n < 2 || split < 2 {
        scroll::set_children(group, content);
        return;
    }
    // AppKit crops the layer to its ink, including empty space between
    // captions. A distant value in another column must not widen that bitmap.
    let bounds: NSRect = msg_send![group, bounds];
    let mut direct = content[..split].to_vec();
    let left = |v: Id| {
        let frame: NSRect = msg_send![v, frame];
        frame.origin.x
    };
    for column in content[split..].chunk_by(|&a, &b| left(a) == left(b)) {
        if column.len() == 1 {
            direct.push(column[0]);
            continue;
        }
        let labels = make(captions(), bounds);
        let _: () = msg_send![labels,setAccessibilityElement:false];
        let _: () = msg_send![labels,setClipsToBounds:true];
        let _: () = msg_send![labels,setAutoresizingMask:18_usize]; // width and height
        let _: () = msg_send![labels,setWantsLayer:true];
        let _: () = msg_send![labels,setCanDrawSubviewsIntoLayer:true];
        scroll::set_children(labels, column);
        direct.push(labels);
    }
    scroll::set_children(group, &direct);
}

unsafe fn same_content(group: Id, mut content: &[Id]) -> bool {
    let direct: Id = msg_send![group, subviews];
    let count: usize = msg_send![direct, count];
    if count == content.len() {
        return scroll::same_children(group, content);
    }
    if count > content.len() {
        return false;
    }
    for i in 0..count {
        let child: Id = msg_send![direct,objectAtIndex:i];
        if content.first() == Some(&child) {
            content = &content[1..];
        } else if msg_send![child,isMemberOfClass:captions()] {
            let labels: Id = msg_send![child, subviews];
            let n: usize = msg_send![labels, count];
            if n < 2 || n > content.len() || !scroll::same_children(child, &content[..n]) {
                return false;
            }
            content = &content[n..];
        } else {
            return false;
        }
    }
    content.is_empty()
}

// Count native controls under our layout wrappers. Do not descend into
// AppKit's private subviews, which are not model items.
#[cfg(any(test, feature = "diagnostics"))]
pub(super) unsafe fn item_count(parent: Id) -> usize {
    let children: Id = msg_send![parent, subviews];
    let count: usize = msg_send![children, count];
    let mut items = 0;
    for i in 0..count {
        let child: Id = msg_send![children,objectAtIndex:i];
        items += if msg_send![child,isKindOfClass:row_group()] {
            item_count(child)
        } else {
            1
        };
    }
    items
}
pub(super) use crate::row_slots::Layout;

impl Layout<'_> {
    /// Only a rotation of complete groups can keep the existing key loop
    /// during a wheel burst. All other controls must still occupy their slots.
    pub(super) fn rotated(&self, old: &Layout<'_>, slots: &[Option<usize>]) -> bool {
        if slots.len() != self.ui.items.len()
            || self.widths != old.widths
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
                let rows = &self.ui.scrolls[index].items;
                let offset = (i - rows.start) % width;
                // A caption from the same column of a different row is
                // not a rotation, even if its native type still matches.
                rows.contains(&j)
                    && if offset == 0 {
                        (j - rows.start).is_multiple_of(width)
                    } else {
                        j >= offset && slots[i - offset] == Some(j - offset)
                    }
            } else {
                i == j
                    && self.ui.place(i) == old.ui.place(i)
                    && self.ui.disables(i) == old.ui.disables(i)
            }
        })
    }

    pub(super) fn placement(&self, i: usize, height: i32) -> ([i32; 4], i32) {
        scroll::placement(self.place(i), height)
    }
}

// A shared backing store owns the row's selected background. Keep
// native highlighting, keyboard focus and accessibility on the button.
pub(super) unsafe fn background(view: Id) -> Id {
    let parent: Id = msg_send![view, superview];
    if !parent.is_null() && msg_send![parent,isKindOfClass:row_group()] {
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
    rotated: bool,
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
                        static_text::standalone(view);
                        values::restore(view);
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
    #[cfg(feature = "diagnostics")]
    let groups = list_measure::span("row_groups");
    let mut children = Vec::with_capacity(views.len() / width);
    for (index, content) in views.chunks_exact(width).enumerate() {
        let button = content[0];
        let item = &ui.items[area.items.start + index * width];
        let [x, y, w, h] = area.relative(item.rect);
        let rect = frame(x.into(), y.into(), w.into(), h.into());
        let parent: Id = msg_send![button, superview];
        let group = if !parent.is_null()
            && msg_send![parent,isMemberOfClass:row_group()]
            // A rotation proves that every control comes from the same
            // row in the same order, including labels in column wrappers.
            && (rotated || same_content(parent, content))
        {
            parent
        } else {
            #[cfg(feature = "diagnostics")]
            let _create = list_measure::span("create");
            let group = make(row_group(), rect);
            let _: () = msg_send![group,setAccessibilityElement:false];
            let _: () = msg_send![group,setClipsToBounds:true];
            for &view in content {
                // A formerly independent label may have moved into a row.
                if msg_send![view,isMemberOfClass:static_text::label_class()] {
                    let appearance: Id = msg_send![view, appearance];
                    if !appearance.is_null() {
                        let _: () = msg_send![view,setAppearance:null_mut::<Obj>()];
                    }
                }
                let _: () = msg_send![view,setWantsLayer:false];
            }
            let _: () = msg_send![group,setWantsLayer:true];
            let _: () = msg_send![group,setCanDrawSubviewsIntoLayer:true];
            install(group, content);
            if matches!(item.kind, Kind::Btn(Button::ActiveRow)) {
                paint_selection(group, ui, Button::ActiveRow);
            }
            group
        };
        let current: NSRect = msg_send![group, frame];
        if current != rect {
            #[cfg(feature = "diagnostics")]
            let _timing = list_measure::span("row_move");
            if current.size == rect.size {
                let _: () = msg_send![group,setFrameOrigin:rect.origin];
            } else {
                let _: () = msg_send![group,setFrame:rect];
            }
        }
        children.push(group);
    }
    #[cfg(feature = "diagnostics")]
    drop(groups);
    #[cfg(feature = "diagnostics")]
    let _order = list_measure::span("row_order");
    scroll::set_children(document, &children);
}

#[test]
fn separate_columns_keep_the_native_order_and_match_only_their_own_children() {
    autoreleasepool(|_| unsafe {
        let bounds = frame(0., 0., 800., 46.);
        let group = make(row_group(), bounds);
        let mut items = vec![
            make(class!(NSView), bounds),
            make(class!(NSImageView), frame(12., 4., 20., 20.)),
        ];
        for x in [42., 670.] {
            for y in [2., 22.] {
                items.push(make(static_text::label_class(), frame(x, y, 100., 18.)));
            }
        }
        install(group, &items);
        let direct: Id = msg_send![group, subviews];
        let count: usize = msg_send![direct, count];
        assert_eq!(count, 4);
        for index in 2..4_usize {
            let column: Id = msg_send![direct,objectAtIndex:index];
            assert!(scroll::same_children(
                column,
                &items[index * 2 - 2..index * 2]
            ));
        }
        assert!(same_content(group, &items));
        assert!(!same_content(group, &items[..5]));
        items.swap(2, 4);
        assert!(!same_content(group, &items));
        items.swap(2, 4);
        items.swap(0, 1);
        assert!(!same_content(group, &items));
    });
}
