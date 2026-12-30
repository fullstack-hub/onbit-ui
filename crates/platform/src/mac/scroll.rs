//! A scroll area is an `NSScrollView` in the place of its items. The items are
//! subviews of a flipped document view, and keep their order there. AppKit
//! scrolls the clip view, including momentum and elasticity. The host learns
//! the new position from the clip view's bounds notification.
use super::*;
use crate::scroll::Key;
use std::{cell::Cell, sync::OnceLock};

#[derive(Clone, Copy)]
pub(super) struct Area {
    pub(super) view: Id,
    pub(super) document: Id,
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    static NSViewBoundsDidChangeNotification: *const NSString;
}

thread_local! {
    // A render reads the positions itself after it has laid out the areas.
    static ARRANGING: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn flipped(_: Id, _: Sel) -> objc2::runtime::Bool {
    objc2::runtime::Bool::YES
}

fn document_class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut builder = ClassBuilder::new(c"OnbitScrollDocument", class!(NSView)).unwrap();
        builder.add_method(
            sel!(isFlipped),
            flipped as extern "C" fn(Id, Sel) -> objc2::runtime::Bool,
        );
        builder.register()
    })
}

// Removing an entire scroll view can leave its document and controls
// attached to one another until AppKit drains the autorelease pool.
// Only reclaim a saved control from our own, already unmounted area.
pub(super) unsafe fn detach_retired(view: Id) -> bool {
    let parent: Id = msg_send![view, superview];
    if parent.is_null() {
        return true;
    }
    if !msg_send![parent, isMemberOfClass:document_class()] {
        return false;
    }
    let area: Id = msg_send![parent, enclosingScrollView];
    if area.is_null() || !msg_send![area, isMemberOfClass:area_class()] {
        return false;
    }
    let root: Id = msg_send![area, superview];
    if !root.is_null() {
        return false;
    }
    let _: () = msg_send![view, removeFromSuperview];
    true
}

extern "C" fn scrolled(view: Id, _: Sel, _: Id) {
    if ARRANGING.get() {
        return;
    }
    unsafe {
        let window: Id = msg_send![view, window];
        if window.is_null() {
            return;
        }
        let delivered = in_native(window, || {
            HOST.with(|slot| {
                let Ok(mut slot) = slot.try_borrow_mut() else {
                    return false;
                };
                if let Some(host) = slot.as_mut() {
                    // A render may remove the view that AppKit is scrolling.
                    let pinned: Id = msg_send![view, retain];
                    let _: Id = msg_send![pinned, autorelease];
                    host.area_scrolled(view);
                }
                true
            })
        });
        if delivered == Some(false) {
            // The application is busy. Look again from the run loop.
            let later: Id = null_mut();
            let _: () = msg_send![class!(NSObject),cancelPreviousPerformRequestsWithTarget:view,selector:sel!(onbitScrolled:),object:later];
            let _: () = msg_send![view,performSelector:sel!(onbitScrolled:),withObject:later,afterDelay:0.0_f64];
        }
    }
}

extern "C" fn vertical_bar(view: Id, _: Sel) -> Id {
    unsafe { bars::bar(view, true) }
}

extern "C" fn horizontal_bar(view: Id, _: Sel) -> Id {
    unsafe { bars::bar(view, false) }
}

fn area_class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut builder = ClassBuilder::new(c"OnbitScrollArea", class!(NSScrollView)).unwrap();
        builder.add_method(sel!(onbitScrolled:), scrolled as extern "C" fn(Id, Sel, Id));
        builder.add_method(
            sel!(accessibilityVerticalScrollBar),
            vertical_bar as extern "C" fn(Id, Sel) -> Id,
        );
        builder.add_method(
            sel!(accessibilityHorizontalScrollBar),
            horizontal_bar as extern "C" fn(Id, Sel) -> Id,
        );
        builder.register()
    })
}

/// The rectangle and parent height that place an item in its parent with the
/// bottom-left arithmetic of the window's root. A document has a top-left
/// origin, so the height is chosen to leave the position unchanged.
pub(super) fn placement(place: (Option<&str>, [i32; 4]), height: i32) -> ([i32; 4], i32) {
    match place {
        (None, rect) => (rect, height),
        (Some(_), rect) => (rect, 2 * rect[1] + rect[3]),
    }
}

unsafe fn create(area: &ScrollArea) -> Area {
    let view = make(area_class(), frame(0., 0., 0., 0.));
    let _: () = msg_send![view,setBorderType:0_usize];
    let _: () = msg_send![view,setDrawsBackground:false];
    // The window's title bar does not inset an area below it.
    let _: () = msg_send![view,setAutomaticallyAdjustsContentInsets:false];
    let _: () = msg_send![view,setAccessibilityIdentifier:&*ns(&area.key)];
    let document = make(document_class(), frame(0., 0., 0., 0.));
    let _: () = msg_send![view,setDocumentView:document];
    let clip: Id = msg_send![view, contentView];
    let _: () = msg_send![clip,setPostsBoundsChangedNotifications:true];
    let center: Id = msg_send![class!(NSNotificationCenter), defaultCenter];
    let _: () = msg_send![center,addObserver:view,selector:sel!(onbitScrolled:),name:NSViewBoundsDidChangeNotification,object:clip];
    Area { view, document }
}

unsafe fn position(area: Area) -> [f64; 2] {
    let clip: Id = msg_send![area.view, contentView];
    let bounds: NSRect = msg_send![clip, bounds];
    [bounds.origin.x, bounds.origin.y]
}

pub(super) unsafe fn move_to(area: Area, offset: [f64; 2]) {
    if position(area) != offset {
        let clip: Id = msg_send![area.view, contentView];
        let _: () = msg_send![clip,scrollToPoint:NSPoint::new(offset[0], offset[1])];
        let _: () = msg_send![area.view,reflectScrolledClipView:clip];
    }
}

/// Size the native views. An unchanged geometry leaves the clip view alone,
/// because AppKit may be in the middle of a momentum scroll.
unsafe fn fit(native: Area, area: &mut ScrollArea, height: i32, fresh: bool) {
    let [x, y, w, h] = area.rect;
    let wanted = frame(x.into(), (height - y - h).into(), w.into(), h.into());
    let before: NSRect = msg_send![native.view, frame];
    if fresh || before != wanted {
        let _: () = msg_send![native.view,setFrame:wanted];
    }
    for (axis, scrolls) in [area.axes.horizontal(), area.axes.vertical()]
        .into_iter()
        .enumerate()
    {
        // NSScrollElasticityAutomatic, or none in the fixed direction.
        let elasticity = isize::from(!scrolls);
        if axis == 0 {
            let _: () = msg_send![native.view,setHorizontalScrollElasticity:elasticity];
        } else {
            let _: () = msg_send![native.view,setVerticalScrollElasticity:elasticity];
        }
    }
    // The visible size decides the document in the fixed direction.
    let mut resized = fresh || before.size != wanted.size;
    for _ in 0..2 {
        let clip: Id = msg_send![native.view, contentView];
        let visible: NSRect = msg_send![clip, bounds];
        let visible = [visible.size.width, visible.size.height];
        area.viewport = visible.map(|n| n.floor() as i32);
        let [scroll_x, scroll_y] = [area.axes.horizontal(), area.axes.vertical()];
        let extent = |axis: usize, scrolls: bool| {
            if scrolls {
                visible[axis].max(area.content[axis].into())
            } else {
                visible[axis]
            }
        };
        let size = NSSize::new(extent(0, scroll_x), extent(1, scroll_y));
        let current: NSRect = msg_send![native.document, frame];
        if current.size == size {
            break;
        }
        resized = true;
        let _: () = msg_send![native.document,setFrameSize:size];
        let _: () = msg_send![native.view, tile];
    }
    let current = position(native);
    let wanted = area.clamp(if fresh { area.offset } else { current });
    if resized {
        move_to(native, wanted);
    }
    area.offset = wanted;
}

pub(super) unsafe fn same_children(parent: Id, children: &[Id]) -> bool {
    let current: Id = msg_send![parent, subviews];
    let count: usize = msg_send![current, count];
    if count != children.len() {
        return false;
    }
    // Compare borrowed IDs in batches. Most updates keep the native order.
    let mut batch = [null_mut::<Obj>(); 64];
    children.chunks(64).enumerate().all(|(i, chunk)| {
        let range = objc2_foundation::NSRange::new(i * 64, chunk.len());
        let _: () = msg_send![current,getObjects:batch.as_mut_ptr(),range:range];
        &batch[..chunk.len()] == chunk
    })
}

pub(super) unsafe fn set_children(parent: Id, children: &[Id]) {
    if same_children(parent, children) {
        return;
    }
    let list: Id =
        msg_send![class!(NSArray),arrayWithObjects:children.as_ptr(),count:children.len()];
    // AppKit retains surviving subviews. An active editor stays attached.
    let _: () = msg_send![parent,setSubviews:list];
}

/// Give every item its parent and place the areas between the other items.
pub(super) unsafe fn arrange(
    root: Id,
    ui: &mut Ui,
    old: (&Ui, &[Area]),
    views: &[Id],
    height: i32,
    widths: &[Option<usize>],
    rotated: bool,
) -> Vec<Area> {
    ARRANGING.set(true);
    let mut areas = Vec::with_capacity(ui.scrolls.len());
    for (index, &width) in widths.iter().enumerate() {
        let area = &ui.scrolls[index];
        let prior = old.0.scrolls.iter().position(|it| it.key == area.key);
        let (native, previous, fresh) = match prior {
            Some(i) if i < old.1.len() => (old.1[i], rows::label(old.0, &old.0.scrolls[i]), false),
            _ => (create(area), None, true),
        };
        rows::arrange(
            native.document,
            ui,
            area,
            previous,
            width,
            views,
            rotated && !fresh,
        );
        fit(native, &mut ui.scrolls[index], height, fresh);
        areas.push(native);
    }
    let mut children = Vec::with_capacity(views.len() + areas.len());
    for index in 0..=views.len() {
        for (area, native) in ui.scrolls.iter().zip(&areas) {
            if area.items.start == index {
                children.push(native.view);
            }
        }
        if index < views.len() && ui.scroll_of(index).is_none() {
            children.push(views[index]);
        }
    }
    set_children(root, &children);
    for area in &ui.scrolls {
        rows::values::reveal(ui, area, views);
    }
    ARRANGING.set(false);
    areas
}

impl Host {
    /// Overlay bars for the areas, multiline fields and trees.
    pub(super) unsafe fn sync_bars(&self) {
        let color = crate::bars::color(self.app.scroll_bar_color(), self.ui.theme);
        for area in &self.areas {
            bars::attach(area.view, color);
        }
        for (item, &view) in self.ui.items.iter().zip(&self.views) {
            if matches!(item.kind, Kind::TextArea | Kind::Tree(_)) {
                bars::attach(view, color);
            }
        }
    }

    unsafe fn area_scrolled(&mut self, view: Id) {
        #[cfg(feature = "diagnostics")]
        let _timing = list_measure::span("area_scrolled");
        let Some(index) = self.areas.iter().position(|area| area.view == view) else {
            return;
        };
        let area = &mut self.ui.scrolls[index];
        let offset = area.clamp(position(self.areas[index]));
        if offset == area.offset {
            return;
        }
        area.offset = offset;
        if self.scroll.report(&mut *self.app, &self.ui) {
            self.commit_fields();
            self.render();
            return;
        }
        rows::values::reveal(&self.ui, &self.ui.scrolls[index], &self.views);
        if !surface::empty() {
            let (shown, scale) = surface_state(self.window, self.scale);
            surface::sync(&mut *self.app, &self.ui, shown, scale);
        }
        cursor::apply(self.window, self.root, &self.ui, self.app.size());
        looks::hover(self, true);
    }

    /// Before surfaces learn whether they can be seen.
    pub(super) unsafe fn apply_scroll_requests(&mut self) {
        ARRANGING.set(true);
        for index in crate::scroll::take_requests(&mut *self.app, &mut self.ui) {
            move_to(self.areas[index], self.ui.scrolls[index].offset);
            rows::values::reveal(&self.ui, &self.ui.scrolls[index], &self.views);
        }
        ARRANGING.set(false);
    }

    fn focused_item(&self, focus: Id) -> Option<usize> {
        self.views.iter().position(|&view| view == focus)
    }
}

/// Keyboard focus moved. Clicks do not scroll the control under the pointer.
pub(super) unsafe fn reveal_focus(responder: Id) {
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    let event: Id = msg_send![app, currentEvent];
    let kind: usize = if event.is_null() {
        0
    } else {
        msg_send![event, type]
    };
    if kind == 10 {
        reveal(responder);
    }
}

unsafe fn reveal(responder: Id) {
    if responder.is_null() || !msg_send![responder,isKindOfClass:class!(NSView)] {
        return;
    }
    // From the field editor or outline to the control in the document.
    let mut control = responder;
    loop {
        let parent: Id = msg_send![control, superview];
        if parent.is_null() {
            return;
        }
        if msg_send![parent,isKindOfClass:document_class()] {
            break;
        }
        control = parent;
    }
    let document: Id = msg_send![control, superview];
    let view: Id = msg_send![document, enclosingScrollView];
    let clip: Id = msg_send![view, contentView];
    let visible: NSRect = msg_send![clip, bounds];
    let size: NSRect = msg_send![document, frame];
    let rect: NSRect = msg_send![control, frame];
    let whole = |n: f64| n.round() as i32;
    let extent = [whole(size.size.width), whole(size.size.height)];
    let area = ScrollArea {
        key: String::new(),
        rect: [0; 4],
        content: extent,
        axes: ScrollAxes::Both,
        items: 0..0,
        gestures: 0..0,
        cursors: 0..0,
        drag_regions: 0..0,
        offset: [visible.origin.x, visible.origin.y],
        viewport: [
            visible.size.width.floor() as i32,
            visible.size.height.floor() as i32,
        ],
    };
    let rect = [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ]
    .map(whole);
    move_to(Area { view, document }, crate::scroll::reveal(&area, rect));
}

/// Scroll with a key that neither the application nor the control uses.
pub(super) unsafe fn key(window: Id, event: Id) -> bool {
    let kind: usize = msg_send![event, type];
    if kind != 10 {
        return false;
    }
    let flags: usize = msg_send![event, modifierFlags];
    // Shift, control, option and command.
    if flags & (0b1111 << 17) != 0 {
        return false;
    }
    let code: u16 = msg_send![event, keyCode];
    let key = match code {
        126 => Key::Up,
        125 => Key::Down,
        123 => Key::Left,
        124 => Key::Right,
        116 => Key::PageUp,
        121 => Key::PageDown,
        115 => Key::Home,
        119 => Key::End,
        _ => return false,
    };
    let focus: Id = msg_send![window, firstResponder];
    let target = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let item = if focus.is_null() || focus == window {
            None
        } else {
            Some(host.focused_item(focus)?)
        };
        let (index, offset) = crate::scroll::key(&host.ui, item, key)?;
        Some((host.areas[index], offset))
    });
    let Some((area, offset)) = target else {
        return false;
    };
    move_to(area, offset);
    let _: () = msg_send![area.view, flashScrollers];
    true
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::rc::Rc;

    // An NSWindow needs the main thread, which the test runner keeps. The host
    // asks its window only for a few properties.
    extern "C" fn responder(_: Id, _: Sel) -> Id {
        FOCUS.get()
    }
    extern "C" fn focus(_: Id, _: Sel, next: Id) -> objc2::runtime::Bool {
        FOCUS.set(next);
        objc2::runtime::Bool::YES
    }
    extern "C" fn recalculate(_: Id, _: Sel) {
        REFRESHES.set(REFRESHES.get() + 1);
    }
    extern "C" fn none(_: Id, _: Sel) -> Id {
        null_mut()
    }
    extern "C" fn ignore(_: Id, _: Sel, _: Id) {}
    extern "C" fn title(_: Id, _: Sel) -> Id {
        Retained::autorelease_ptr(ns("Areas")).cast::<Obj>()
    }
    extern "C" fn no(_: Id, _: Sel) -> objc2::runtime::Bool {
        objc2::runtime::Bool::NO
    }
    extern "C" fn one(_: Id, _: Sel) -> f64 {
        1.
    }
    thread_local! {
        static REFRESHES: Cell<usize> = const { Cell::new(0) };
        static FOCUS: Cell<Id> = const { Cell::new(null_mut()) };
    }

    fn window_class() -> &'static AnyClass {
        static CLASS: OnceLock<&AnyClass> = OnceLock::new();
        CLASS.get_or_init(|| unsafe {
            type Get = extern "C" fn(Id, Sel) -> Id;
            type Set = extern "C" fn(Id, Sel, Id);
            type Flag = extern "C" fn(Id, Sel) -> objc2::runtime::Bool;
            let mut cls = ClassBuilder::new(c"OnbitTestWindow", class!(NSObject)).unwrap();
            cls.add_method(sel!(firstResponder), responder as Get);
            cls.add_method(sel!(onbitKeyLoop:), tabbing::idle as Set);
            cls.add_method(
                sel!(makeFirstResponder:),
                focus as extern "C" fn(Id, Sel, Id) -> objc2::runtime::Bool,
            );
            cls.add_method(sel!(appearance), none as Get);
            cls.add_method(sel!(setAppearance:), ignore as Set);
            cls.add_method(sel!(setContentView:), ignore as Set);
            cls.add_method(sel!(title), title as Get);
            cls.add_method(sel!(setTitle:), ignore as Set);
            cls.add_method(
                sel!(recalculateKeyViewLoop),
                recalculate as extern "C" fn(Id, Sel),
            );
            for flag in [sel!(isKeyWindow), sel!(isVisible), sel!(isMiniaturized)] {
                cls.add_method(flag, no as Flag);
            }
            cls.add_method(
                sel!(backingScaleFactor),
                one as extern "C" fn(Id, Sel) -> f64,
            );
            cls.register()
        })
    }

    #[derive(Default)]
    struct Data {
        rows: Cell<i32>,
        size: Cell<(i32, i32)>,
        label: RefCell<String>,
        name: RefCell<String>,
        request: RefCell<Option<ScrollRequest>>,
        wants_render: Cell<bool>,
        positions: RefCell<Vec<ScrollPosition>>,
        events: RefCell<Vec<SurfaceEvent>>,
        renders: Cell<usize>,
        away: Cell<bool>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn scene_key(&self) -> Option<&str> {
            self.0.away.get().then_some("away")
        }
        fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
            assert_eq!(area, "list");
            self.0.positions.borrow_mut().push(position);
            self.0.wants_render.get()
        }
        fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
            self.0.request.take()
        }
        fn native_surface(&mut self, _: &str, _: NativeHandle, event: SurfaceEvent) {
            self.0.events.borrow_mut().push(event);
        }
        fn title(&self) -> &str {
            "Areas"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            // The model outlives the borrow that the host takes.
            unsafe { &*self.0.name.as_ptr() }
        }
        fn edit(&mut self, _: &str, value: String) {
            *self.0.name.borrow_mut() = value;
        }
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let data = &self.0;
            data.renders.set(data.renders.get() + 1);
            let mut ui = Ui::default();
            ui.panel([0, 0, 400, 300], Fill::Canvas, 0);
            if data.away.get() {
                return ui;
            }
            let (w, h) = data.size.get();
            let rows = data.rows.get();
            ui.scroll_area(
                [20, 40, w, h],
                "list",
                ScrollAxes::Vertical,
                [0, rows * 40],
                |ui, [x, y, w, _]| {
                    ui.text([x, y, w, 40], &*data.label.borrow(), Style::Body);
                    ui.field([x, y + 40, 120, 32], "Name", "name", false);
                    ui.native_surface([x, y + 80, 100, 40], "view");
                    for row in 3..rows {
                        let id = Action::none().id(format!("row-{row}"));
                        let rect = [x, y + row * 40, 120, 40];
                        ui.button(rect, format!("Row {row}"), id, Button::Normal);
                    }
                },
            );
            let id = Action::none().id("add");
            ui.button([300, 40, 60, 30], "Add", id, Button::Normal);
            ui
        }
    }

    fn with_host(test: impl FnOnce(&Data, &dyn Fn(&mut dyn FnMut(&mut Host)))) {
        let data = Rc::new(Data::default());
        data.rows.set(20);
        data.size.set((200, 100));
        *data.label.borrow_mut() = "First".into();
        with_app(Box::new(Model(data.clone())), |run| test(&data, run));
    }

    pub(in crate::mac) fn with_app(
        app: Box<dyn Application>,
        test: impl FnOnce(&dyn Fn(&mut dyn FnMut(&mut Host))),
    ) {
        let id = WINDOWS.with(|windows| windows.insert());
        autoreleasepool(|_| {
            in_window(id, || unsafe {
                let window: Retained<Obj> = msg_send![window_class(), new];
                let window = Retained::as_ptr(&window).cast_mut();
                let container = make(class!(NSView), frame(0., 0., 400., 300.));
                HOST.with(|slot| {
                    *slot.borrow_mut() = Some(Host {
                        clock: Default::default(),
                        appearance_key: None,
                        alternate: None,
                        #[cfg(feature = "diagnostics")]
                        reference: false,
                        #[cfg(feature = "diagnostics")]
                        force_window_theme: false,
                        buttons: Default::default(),
                        detached: Default::default(),
                        shared: Default::default(),
                        scene: None,
                        root: null_mut(),
                        container,
                        cache: Vec::new(),
                        app,
                        ui: Ui::default(),
                        window,
                        target: null_mut(),
                        fields: Vec::new(),
                        scale: 1.,
                        views: Vec::new(),
                        areas: Vec::new(),
                        scroll: Default::default(),
                        full: false,
                        scheduled: false,
                        generation: 0,
                        created: 0,
                        busy: Vec::new(),
                    })
                });
                FOCUS.set(null_mut());
                let run = |f: &mut dyn FnMut(&mut Host)| {
                    HOST.with(|slot| f(slot.borrow_mut().as_mut().unwrap()));
                };
                run(&mut |host| host.render());
                test(&run);
                tabbing::flush(window);
                HOST.with(|slot| slot.borrow_mut().take());
            });
        });
        WINDOWS.with(|windows| windows.remove(id));
    }

    unsafe fn children(parent: Id) -> Vec<Id> {
        let list: Id = msg_send![parent, subviews];
        let count: usize = msg_send![list, count];
        (0..count)
            .map(|index| msg_send![list, objectAtIndex:index])
            .collect()
    }

    #[test]
    fn items_live_in_their_area_and_the_area_between_its_neighbours() {
        with_host(|_, run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let views = &host.views;
                assert_eq!(children(host.root), [views[0], area.view, views[21]]);
                assert_eq!(children(area.document), views[1..21]);
                let placed: NSRect = msg_send![area.view, frame];
                assert_eq!(placed, frame(20., 160., 200., 100.));
                let size: NSRect = msg_send![area.document, frame];
                assert_eq!(size.size.height, 800.);
                // From the top of the content.
                let field: NSRect = msg_send![views[2], frame];
                assert_eq!(field, frame(0., 40., 120., 32.));
                assert_eq!(position(area), [0., 0.]);
                // Clipped content neither shows nor takes clicks.
                let hit =
                    |x: f64, y: f64| -> Id { msg_send![host.root, hitTest:NSPoint::new(x, y)] };
                assert_eq!(hit(30., 300. - 85.), views[2]);
                // The panel behind the area passes the click on.
                assert_eq!(hit(30., 300. - 165.), host.root);
            });
        });
    }

    #[test]
    fn scrolling_moves_the_clip_without_a_render() {
        with_host(|data, run| {
            let mut area = None;
            run(&mut |host| area = Some(host.areas[0]));
            let area = area.unwrap();
            assert_eq!(data.renders.get(), 1);
            assert_eq!(data.positions.borrow().len(), 1);
            unsafe { move_to(area, [0., 90.5]) };
            // The test window has no native registration, so deliver by hand.
            run(&mut |host| unsafe { host.area_scrolled(area.view) });
            assert_eq!(data.renders.get(), 1);
            let last = *data.positions.borrow().last().unwrap();
            assert_eq!((last.offset, last.content), ([0., 90.5], [200, 800]));
            run(&mut |host| {
                // Row 3 is at 120 in the content.
                assert!(host.ui.item_contains(4, 30, 40 + 30));
                assert!(!host.ui.item_contains(1, 30, 45));
            });
            use SurfaceEvent::*;
            assert_eq!(data.events.borrow()[0], Created);
            // Asked by the application, with typed text that it has not seen.
            data.wants_render.set(true);
            run(&mut |host| unsafe {
                let _: () = msg_send![host.views[2],setStringValue:&*ns("한글")];
                move_to(area, [0., 200.]);
                host.area_scrolled(area.view);
                let text: *const NSString = msg_send![host.views[2], stringValue];
                assert_eq!((*text).to_string(), "한글");
                assert_eq!(position(area), [0., 200.]);
            });
            assert_eq!(data.renders.get(), 2);
            assert_eq!(*data.name.borrow(), "한글");
        });
    }

    #[test]
    fn a_render_keeps_views_focus_and_position() {
        with_host(|data, run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                move_to(area, [0., 300.]);
                host.area_scrolled(area.view);
                let views = host.views.clone();
                FOCUS.set(views[2]);
                *data.label.borrow_mut() = "Changed".into();
                host.render();
                assert_eq!(host.views, views);
                assert_eq!(host.areas[0].view, area.view);
                assert_eq!(position(area), [0., 300.]);
                let text: *const NSString = msg_send![views[1], stringValue];
                assert_eq!((*text).to_string(), "Changed");

                // New rows at the end do not disturb the others.
                data.rows.set(24);
                host.render();
                assert_eq!(host.views[..21], views[..21]);
                assert_eq!(children(area.document).len(), 24);
                assert_eq!(host.views[25], views[21]);
                assert_eq!(position(area), [0., 300.]);
                assert_eq!(host.ui.scrolls[0].offset, [0., 300.]);

                // Shorter content moves the position back into it.
                data.rows.set(6);
                host.render();
                assert_eq!(position(area), [0., 140.]);
                assert_eq!(host.ui.scrolls[0].offset, [0., 140.]);

                // A taller area shows more of the same views.
                data.size.set((200, 180));
                host.render();
                assert_eq!(host.views[2], views[2]);
                assert_eq!(position(area), [0., 60.]);
                assert_eq!(host.ui.scrolls[0].viewport[1], 180);
            });
        });
    }

    #[test]
    fn requests_and_focus_reveal_controls() {
        with_host(|data, run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                *data.request.borrow_mut() = Some(ScrollRequest::item("list", "row-10"));
                host.render();
                assert_eq!(position(area), [0., 340.]);
                assert_eq!(host.ui.scrolls[0].offset, [0., 340.]);
                assert_eq!(data.positions.borrow().last().unwrap().offset[1], 340.);
                // Row 19 ends the content. The margin does not leave it.
                reveal(host.views[20]);
                assert_eq!(position(area), [0., 700.]);
                reveal(host.views[4]);
                assert_eq!(position(area), [0., 112.]);
                reveal(host.views[21]);
                reveal(null_mut());
                assert_eq!(position(area), [0., 112.]);
            });
        });
    }

    #[test]
    fn page_keys_scroll_from_a_button_and_leave_editors_alone() {
        with_host(|_, run| unsafe {
            let press = |code: u16, flags: usize| {
                let none = ns("");
                let event: Id = msg_send![class!(NSEvent),keyEventWithType:10_usize,location:NSPoint::new(0., 0.),modifierFlags:flags,timestamp:0.0_f64,windowNumber:0_isize,context:null_mut::<Obj>(),characters:&*none,charactersIgnoringModifiers:&*none,isARepeat:false,keyCode:code];
                let mut window = null_mut();
                run(&mut |host| window = host.window);
                key(window, event)
            };
            let mut area = None;
            let mut views = Vec::new();
            run(&mut |host| {
                area = Some(host.areas[0]);
                views = host.views.clone();
            });
            let area = area.unwrap();
            // Nothing has the focus. The function flag comes with these keys.
            assert!(press(121, 1 << 23));
            assert_eq!(position(area), [0., 60.]);
            FOCUS.set(views[4]);
            assert!(press(119, 1 << 23));
            assert_eq!(position(area), [0., 700.]);
            assert!(!press(121, 1 << 20));
            FOCUS.set(views[21]);
            assert!(!press(115, 0));
            // AppKit's field editor is not a control of the view.
            FOCUS.set(area.document);
            assert!(!press(115, 0));
        });
    }

    #[test]
    fn wheel_events_reach_the_area_from_every_control() {
        with_host(|_, run| {
            run(&mut |host| unsafe {
                let area = host.areas[0].view;
                for &control in &host.views[1..21] {
                    let mut next = control;
                    while next != area {
                        assert!(!next.is_null());
                        next = msg_send![next, nextResponder];
                    }
                }
                let accepts: bool = msg_send![area, acceptsFirstResponder];
                assert!(!accepts, "the area itself is not a tab stop");
            });
        });
    }

    #[test]
    fn layers_keep_their_orientation_in_a_flipped_document() {
        autoreleasepool(|_| unsafe {
            let layer = |parent: Id| {
                let shade = Gradient::new(90).stop(0., 0).stop(1., 0xffffff);
                let view = make(class!(NSView), frame(0., 0., 40., 40.));
                paint(view, Fill::Gradient(shade), 0);
                let _: () = msg_send![parent,setWantsLayer:true];
                let _: () = msg_send![parent,addSubview:view];
                let _: () = msg_send![parent, layoutSubtreeIfNeeded];
                let layer: Id = msg_send![view, layer];
                let flipped: bool = msg_send![layer, contentsAreFlipped];
                flipped
            };
            let size = frame(0., 0., 100., 100.);
            let plain = make(class!(NSView), size);
            assert_eq!(layer(plain), layer(make(document_class(), size)));
        });
    }

    #[test]
    fn reopening_a_scroll_form_reuses_only_its_detached_captions_and_buttons() {
        let form = |caption: Option<&str>| {
            let mut ui = Ui::default();
            ui.scroll_area(
                [0, 0, 130, 160],
                "other",
                ScrollAxes::Vertical,
                [0, 200],
                |ui, _| ui.text([2, 2, 120, 20], "Keep", Style::Body),
            );
            if let Some(caption) = caption {
                ui.scroll_area(
                    [140, 0, 250, 160],
                    "tasks",
                    ScrollAxes::Vertical,
                    [0, 320],
                    |ui, _| {
                        ui.text([144, 8, 80, 24], caption, Style::Body);
                        ui.button(
                            [244, 8, 72, 30],
                            "Save",
                            Action::none().id("save"),
                            Button::Normal,
                        );
                        ui.field([144, 52, 140, 30], "Name", "name", false);
                    },
                );
            }
            ui
        };
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                host.mount(form(Some("Old name")), false, false, false);
                let other = host.areas[0].document;
                let kept = host.views[0];
                assert!(!detach_retired(kept));
                assert!(!detach_retired(host.views[2]));
                // Keep the old hierarchy alive across both mounts, as AppKit
                // can do until the surrounding autorelease pool drains.
                let _retired = Retained::retain(host.areas[1].view).unwrap();
                let before = host.views.clone();
                host.mount(form(None), false, false, false);
                assert_eq!(children(other), [kept]);
                let created = host.created;
                host.mount(form(Some("New name")), false, false, false);
                assert_eq!(host.created - created, 1);
                assert_eq!(host.areas[0].document, other);
                assert_eq!(children(other), [kept]);
                assert_eq!(host.views[..3], before[..3]);
                assert_ne!(host.views[3], before[3]);
                assert_eq!(children(host.areas[1].document), host.views[1..]);
                let name: *const NSString = msg_send![host.views[1], stringValue];
                assert_eq!(name.as_ref().unwrap().to_string(), "New name");
                let cell: Id = msg_send![host.views[2], cell];
                let id: *const NSString = msg_send![cell, accessibilityIdentifier];
                assert_eq!(id.as_ref().unwrap().to_string(), "save");
                let tag: isize = msg_send![host.views[2], tag];
                assert_eq!(tag, 2);
            });
        });
    }

    #[test]
    fn leaving_the_view_drops_the_area() {
        with_host(|data, run| {
            run(&mut |host| unsafe {
                move_to(host.areas[0], [0., 80.]);
                host.area_scrolled(host.areas[0].view);
                data.away.set(true);
                host.render();
                assert!(host.areas.is_empty());
                assert_eq!(children(host.root), host.views);
                data.away.set(false);
                host.render();
                assert_eq!(host.areas.len(), 1);
                assert_eq!(children(host.areas[0].document).len(), 20);
                assert_eq!(position(host.areas[0]), [0., 0.]);
            });
        });
    }

    #[test]
    fn a_bar_over_the_content_leaves_the_viewport_whole() {
        with_host(|data, run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let _: () = msg_send![area.view,setScrollerStyle:0_isize];
                data.size.set((200, 101));
                host.render();
                host.sync_bars();
                assert_eq!(host.ui.scrolls[0].viewport[0], 200);
                let size: NSRect = msg_send![area.document, frame];
                assert_eq!(size.size.width, 200.);
                assert!(!bars::bar(area.view, true).is_null());
                // Nothing to scroll sideways.
                assert_eq!(host.ui.scrolls[0].limit()[0], 0.);
            });
        });
    }

    struct Rows(RowList);
    impl Application for Rows {
        fn title(&self) -> &str {
            "Areas"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
            self.0.scrolled(area, position)
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            self.0.show(&mut ui, [20, 40, 200, 100], |ui, rect, row| {
                ui.text(rect, row.key, Style::Body);
                row.key.to_owned()
            });
            ui
        }
    }

    #[cfg(feature = "diagnostics")]
    #[test]
    fn ordinary_scroll_reports_record_no_verification_data() {
        let mut model = files();
        let ui = model.render();
        let mut tracker = crate::scroll::Tracker::default();
        tracker.report(&mut *model, &ui);
        assert!(tracker.verification.is_none());
    }

    #[cfg(feature = "diagnostics")]
    #[test]
    fn verification_replays_scroll_feedback_between_actions() {
        let files = || {
            let mut list = RowList::new("files");
            list.set_rows((0..10_000).map(|i| (i.to_string(), 30)));
            Rows(list)
        };
        with_app(Box::new(files()), |run| {
            run(&mut |host| unsafe {
                let mut expected = files();
                host.scroll = Default::default();
                host.scroll.verification = Some(Vec::new());
                let compare = |host: &mut Host, expected: &mut Rows| {
                    let steps = host.scroll.verification.as_mut().unwrap();
                    let wanted = verification_ui(expected, steps, &host.ui, host.app.size());
                    assert_eq!(host.ui.items.len(), wanted.items.len());
                    assert_eq!(host.ui.items, wanted.items);
                    steps.clear();
                };
                host.render();
                let area = host.areas[0];
                let count = host.ui.items.len();
                // These movements change overscan direction but need no new rows.
                for offset in [8., 1., 2.] {
                    move_to(area, [0., offset]);
                    host.area_scrolled(area.view);
                }
                assert_eq!(host.ui.items.len(), count);
                compare(host, &mut expected);
                let event = Action::none().id("search");
                expected.dispatch(&event);
                host.dispatch_action(&event);
                assert_ne!(count, host.ui.items.len());
                compare(host, &mut expected);
                move_to(area, [0., 150_000.]);
                host.area_scrolled(area.view);
                compare(host, &mut expected);
            });
        });
    }

    #[test]
    fn a_long_row_list_mounts_only_the_rows_in_view() {
        let mut list = RowList::new("files").label("Files");
        list.set_rows((0..10_000).map(|i| (i.to_string(), 30)));
        with_app(Box::new(Rows(list)), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                // Four rows in view and four after them, each a button and a label.
                assert_eq!(children(area.document).len(), 16);
                let role: *const NSString = msg_send![area.document, accessibilityRole];
                assert_eq!((*role).to_string(), "AXList");
                move_to(area, [0., 150_000.]);
                host.area_scrolled(area.view);
                assert_eq!(children(area.document).len(), 24);
                assert_eq!(position(area), [0., 150_000.]);
                let button = children(area.document)[8];
                let placed: NSRect = msg_send![button, frame];
                assert_eq!(placed.origin.y, 150_002.);
            });
        });
    }

    struct Files(RowList);
    impl Application for Files {
        fn title(&self) -> &str {
            "Areas"
        }
        fn size(&self) -> (i32, i32) {
            (800, 600)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn scrolled(&mut self, key: &str, p: ScrollPosition) -> bool {
            self.0.scrolled(key, p)
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            self.0
                .show(&mut ui, [0, 12, 800, 576], |ui, [x, y, w, _], row| {
                    let name = format!("File {}", row.key);
                    ui.icon([x + 12, y + 13, 20, 20], Icon::Folder, Style::Accent);
                    ui.text([x + 44, y + 2, w - 180, 22], &name, Style::Body);
                    ui.text(
                        [x + 44, y + 24, w - 180, 18],
                        format!("문서 {}", row.key),
                        Style::Muted,
                    );
                    ui.text(
                        [x + w - 122, y + 12, 110, 22],
                        format!("{} KB", row.key),
                        Style::Muted,
                    );
                    name
                });
            ui
        }
    }

    unsafe fn row_controls(group: Id) -> Vec<Id> {
        let mut row = Vec::new();
        for labels in children(group) {
            if !msg_send![labels,isMemberOfClass:rows::captions()] {
                row.push(labels);
                continue;
            }
            let bounds: NSRect = msg_send![group, bounds];
            let frame: NSRect = msg_send![labels, frame];
            assert_eq!(frame, bounds);
            let accessible: bool = msg_send![labels, isAccessibilityElement];
            assert!(!accessible);
            let head: Id = msg_send![labels,hitTest:NSPoint::new(60.,14.)];
            assert!(head.is_null());
            row.extend(children(labels));
        }
        row
    }
    unsafe fn assert_native_rows(document: Id, views: &[Id]) {
        let siblings = children(document);
        assert_eq!(rows::item_count(document), views.len());
        assert_eq!(siblings.len() * 5, views.len());
        for (&group, row) in siblings.iter().zip(views.as_chunks::<5>().0) {
            assert_eq!(row_controls(group), row);
            let frame: NSRect = msg_send![group, frame];
            let bounds: NSRect = msg_send![group, bounds];
            let hit: Id =
                msg_send![group,hitTest:NSPoint::new(frame.origin.x+60.,frame.origin.y+12.)];
            assert_eq!(hit, row[0]);
            assert_eq!(bounds.origin, NSPoint::new(0., 0.));
            assert_eq!(frame.size, bounds.size);
            for &view in row {
                let local: NSRect = msg_send![view, frame];
                let actual: NSRect = msg_send![group,convertRect:local,toView:document];
                assert_eq!(actual.origin.x, local.origin.x + frame.origin.x);
                assert_eq!(actual.origin.y, local.origin.y + frame.origin.y);
            }
        }
    }

    fn files() -> Box<Files> {
        let mut list = RowList::new("files").label("Files");
        list.set_uniform_rows(10_000, 48);
        list.select(["1"]);
        Box::new(Files(list))
    }

    #[test]
    fn shifting_a_form_reuses_its_decorations_and_named_buttons() {
        let form = |shift: i32| {
            let mut ui = Ui::default();
            if shift != 0 {
                ui.text([0, 0, 200, 24], "New heading", Style::Title);
            }
            ui.panel([0, shift, 300, 48], Fill::Card, 6);
            ui.icon([8, shift + 12, 24, 24], "doc", Style::Body);
            ui.text([38, shift, 140, 48], "Document", Style::Body);
            ui.button(
                [198, shift + 8, 96, 32],
                "Save",
                Action::none().id("save"),
                Button::Primary,
            );
            ui
        };
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                host.mount(form(0), false, false, false);
                let views = host.views.clone();
                let initial = host.created;
                for shift in [40, 64, 0] {
                    host.mount(form(shift), false, false, false);
                    assert_eq!(host.created, initial + 1);
                    assert_eq!(&host.views[usize::from(shift != 0)..], &views);
                    assert_eq!(children(host.root), host.views);
                    let tag: isize = msg_send![views[3], tag];
                    assert_eq!(tag, host.views.len() as isize - 1);
                    let frame: NSRect = msg_send![views[1], frame];
                    assert_eq!(frame.origin.y, f64::from(host.app.size().1 - shift - 36));
                }
                let mut renamed = form(40);
                renamed.label_action("save", "Save all documents");
                host.mount(renamed, false, false, false);
                assert_ne!(host.views[4], views[3]);
                let name: *const NSString = msg_send![host.views[4], accessibilityLabel];
                assert_eq!((*name).to_string(), "Save all documents");
            });
        });
    }

    #[test]
    fn a_recycled_value_redraws_only_when_exposed_and_keeps_its_accessible_text() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let _: () = msg_send![host.container,setWantsLayer:true];
                move_to(area, [0., 48. * 40.]);
                host.area_scrolled(area.view);
                let values = |host: &Host| {
                    host.views
                        .iter()
                        .skip(4)
                        .step_by(5)
                        .copied()
                        .collect::<Vec<_>>()
                };
                for v in values(host) {
                    // A layer-backed image makes the following column own a
                    // layer once the real window is attached.
                    let _: () = msg_send![v,setWantsLayer:true];
                    let l: Id = msg_send![v, layer];
                    assert!(rows::values::is_value(l));
                    let _: () = msg_send![l, displayIfNeeded];
                }
                for first in [41, 42, 48, 49, 50, 56, 50, 46, 45, 300, 301, 300] {
                    move_to(area, [0., 48. * f64::from(first)]);
                    host.area_scrolled(area.view);
                    let mut visible = 0;
                    for (i, v) in values(host).into_iter().enumerate() {
                        let item = &host.ui.items[i * 5 + 4];
                        let name: *const NSString = msg_send![v, accessibilityValue];
                        assert_eq!((*name).to_string(), item.text);
                        let l: Id = msg_send![v, layer];
                        assert!(rows::values::is_value(l));
                        let y = (item.rect[1] - host.ui.scrolls[0].rect[1]) / 48;
                        let before = static_text::PAINTED.get();
                        let _: () = msg_send![l, displayIfNeeded];
                        if (first..first + 12).contains(&y) {
                            visible += 1;
                            let pixels: Id = msg_send![l, contents];
                            assert!(!pixels.is_null(), "missing row {y} at {first}");
                        } else {
                            assert_eq!(
                                before,
                                static_text::PAINTED.get(),
                                "painted row {y} at {first}"
                            );
                        }
                    }
                    assert_eq!(visible, 12);
                }
                // A programmatic request can expose the next buffered
                // row without causing another render or bounds callback.
                let i = (4..host.views.len())
                    .step_by(5)
                    .find(|&i| (host.ui.items[i].rect[1] - host.ui.scrolls[0].rect[1]) / 48 == 313)
                    .unwrap();
                let layer: Id = msg_send![host.views[i], layer];
                let old: Id = msg_send![layer, contents];
                assert!(old.is_null());
                let requests = Rc::new(Data::default());
                *requests.request.borrow_mut() = Some(ScrollRequest::to("files", 0., 48. * 302.));
                let model = std::mem::replace(&mut host.app, Box::new(Model(requests)));
                host.apply_scroll_requests();
                host.app = model;
                assert_eq!(position(area)[1], 48. * 302.);
                let _: () = msg_send![layer, displayIfNeeded];
                let shown: Id = msg_send![layer, contents];
                assert!(!shown.is_null());
                let mut ui = host.ui.clone();
                ui.scrolls[0].gestures = 0..0;
                for i in (4..ui.items.len()).step_by(5) {
                    ui.items[i].text = "restored".into();
                }
                host.mount(ui, false, false, false);
                for v in values(host) {
                    let l: Id = msg_send![v, layer];
                    let _: () = msg_send![l, displayIfNeeded];
                    let pixels: Id = msg_send![l, contents];
                    assert!(!pixels.is_null());
                }
            })
        });
    }
    // Native cell geometry can synchronously ask the main thread for
    // layout. Run the same unit test binary before its harness starts.
    macro_rules! appkit_test {
        ($flag:literal,$exercise:ident) => {
            #[used]
            #[unsafe(link_section = "__DATA,__mod_init_func")]
            static INIT: extern "C" fn() = check;
            extern "C" fn check() {
                if std::env::var_os($flag).is_none() {
                    return;
                }
                $exercise();
                std::process::exit(0);
            }
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .env($flag, "1")
                .status()
                .unwrap();
            assert!(status.success());
        };
    }
    pub(in crate::mac) use appkit_test;

    #[test]
    fn choices_move_without_losing_their_native_state_or_action() {
        appkit_test!("ONBIT_TEST_MOVING_CHOICES", exercise);
        fn exercise() {
            let page = |offset| {
                let mut ui = Ui::default();
                if offset > 0 {
                    ui.text([0, 0, 240, 24], "Choices", Style::Title);
                }
                let left = 8 + offset;
                ui.radio_group(
                    [left, 40, 224 + offset, 28],
                    &[("a", "Apple"), ("b", "Berry")],
                    "fruit",
                    if offset > 0 { "b" } else { "a" },
                );
                ui.switch(
                    [left, 80, 64, 28],
                    "Live",
                    Action::none().id("live"),
                    offset > 0,
                );
                ui.range_slider(
                    [left, 120, 180 + offset, 28],
                    "Level",
                    "level",
                    forms::SliderRange::new(0, 100, 42 + offset).unwrap(),
                );
                if offset > 0 {
                    let look = onbit_core::Look::new().accent(Fill::Rgb(0xd14c20), Fill::Card);
                    for i in 1..ui.items.len() {
                        ui.looks.insert(i, look);
                    }
                }
                ui
            };
            with_app(files(), |run| {
                run(&mut |host| unsafe {
                    host.target = host.window;
                    host.mount(page(0), false, false, false);
                    let views = host.views.clone();
                    for selected in ["b", "b", "a"] {
                        let mut change = page(0);
                        for (i, item) in change.items[..2].iter_mut().enumerate() {
                            if let Kind::Radio { on, .. } = &mut item.kind {
                                *on = (i == 0) == (selected == "a");
                            }
                        }
                        host.mount(change, false, false, false);
                        for (i, &v) in views[..2].iter().enumerate() {
                            assert_eq!(host.views[i], v);
                            let value: Id = msg_send![v, accessibilityValue];
                            let on: bool = msg_send![value, boolValue];
                            assert_eq!(on, (i == 0) == (selected == "a"));
                        }
                    }
                    let initial = host.created;
                    let action: Sel = msg_send![views[0], action];
                    for offset in [16, 32, 0] {
                        let _: () = msg_send![views[3], setIntValue: 7_i32];
                        host.mount(page(offset), false, false, false);
                        assert_eq!(host.created, initial + 1);
                        let start = usize::from(offset > 0);
                        assert_eq!(&host.views[start..], &views);
                        for (i, &view) in views.iter().enumerate() {
                            let tag: isize = msg_send![view, tag];
                            assert_eq!(tag as usize, i + start);
                            let rect: NSRect = msg_send![view, frame];
                            assert_eq!(
                                rect,
                                appkit_frame(host.ui.place(i + start).1, host.app.size().1)
                            );
                        }
                        for (i, &view) in views[..2].iter().enumerate() {
                            let current: Sel = msg_send![view, action];
                            let state: isize = msg_send![view, state];
                            assert_eq!(current, action);
                            assert_eq!(state, isize::from(i == start));
                        }
                        let on: isize = msg_send![views[2], state];
                        let value: i32 = msg_send![views[3], intValue];
                        let name: *const NSString = msg_send![views[2], accessibilityLabel];
                        assert_eq!(on, start as isize);
                        assert_eq!(value, 42 + offset);
                        let track: Id = msg_send![views[3], trackFillColor];
                        assert_eq!(track.is_null(), offset == 0);
                        assert_eq!((*name).to_string(), "Live");
                    }
                });
            });
        }
    }

    struct MovingIcon(std::rc::Rc<Cell<usize>>);
    impl Application for MovingIcon {
        fn title(&self) -> &str {
            "Icon"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            let stage = self.0.get();
            if stage == 2 {
                ui.text([0, 0, 100, 20], "Header", Style::Body);
            }
            let side = if stage >= 3 { 18 } else { 24 };
            let x = if stage == 2 { 44 } else { 10 };
            let rect = [x, 30, side, side];
            let style = if stage == 2 {
                Style::Accent
            } else {
                Style::Muted
            };
            if stage == 0 {
                ui.icon(rect, "folder", style);
            } else {
                const ICON: VectorIcon = VectorIcon {
                    view_box: [0., 0., 24., 24.],
                    paths: &[VectorPath::fill("M7 4.5v15l12-7.5z")],
                };
                let mut icon = ICON;
                if stage == 4 {
                    icon.paths = &[];
                }
                ui.icon(rect, icon, style);
            }
            ui
        }
    }
    #[test]
    fn moving_icons_replace_the_template_without_replacing_the_view() {
        let stage = std::rc::Rc::new(Cell::new(0));
        with_app(Box::new(MovingIcon(stage.clone())), |run| {
            run(&mut |host| unsafe {
                let view = host.views[0];
                let image = || -> Id { msg_send![view, image] };
                let first = image();
                assert!(!first.is_null());
                let mut change = |value| {
                    stage.set(value);
                    host.render();
                    assert_eq!(host.views.last(), Some(&view));
                };
                change(1);
                let vector = image();
                assert!(!vector.is_null() && vector != first);
                change(2);
                assert_eq!(image(), vector);
                let tint: Id = msg_send![view, contentTintColor];
                let same: bool = msg_send![tint,isEqual:color(Style::Accent.rgb())];
                assert!(same);
                let bounds: NSRect = msg_send![view, frame];
                assert_eq!(bounds.origin.x, 44.);
                change(3);
                assert_ne!(image(), vector);
                let size: NSSize = msg_send![image(), size];
                assert_eq!(size, NSSize::new(18., 18.));
                change(4);
                assert!(image().is_null());
                change(0);
                assert_eq!(image(), first);
            });
        });
    }
    #[test]
    fn stacked_labels_share_one_layer_above_a_layer_backed_icon() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let _: () = msg_send![host.container,setWantsLayer:true];
                let doc = host.areas[0].document;
                let group = children(doc)[1];
                let row = children(group);
                assert_eq!(row.len(), 4);
                let icon = row[1];
                let _: () = msg_send![icon,setWantsLayer:true];
                let captions = row[2];
                let layer: Id = msg_send![captions, layer];
                assert!(!layer.is_null());
                let sharing: bool = msg_send![captions, canDrawSubviewsIntoLayer];
                assert!(sharing);
                let mut text = children(captions);
                assert_eq!(text.len(), 2);
                // The value in the far column must remain a sibling.
                assert_eq!(row[3], host.views[9]);
                for &v in &text {
                    let l: Id = msg_send![v, layer];
                    assert!(l.is_null());
                }
                let accessible: Id = msg_send![doc, accessibilityChildren];
                let n: usize = msg_send![accessible, count];
                assert_eq!(n, host.views.len());
                text.push(row[3]);
                for (i, &v) in text.iter().enumerate() {
                    let exposed: Id = msg_send![accessible,objectAtIndex:(7+i)];
                    let original: Id = msg_send![v, accessibilityValue];
                    let actual: Id = msg_send![exposed, accessibilityValue];
                    let same: bool = msg_send![original,isEqual:actual];
                    assert!(same);
                }
                // Width and height changes keep the row-local coordinate space.
                let _: () = msg_send![group,setFrameSize:NSSize::new(820.,52.)];
                assert_eq!(row_controls(group).as_slice(), &host.views[5..10]);
                let _: () = msg_send![group,setFrameSize:NSSize::new(800.,46.)];
                assert_native_rows(doc, &host.views);
            })
        });
    }

    #[test]
    fn recycled_columns_keep_control_order_and_accessible_values() {
        appkit_test!("ONBIT_TEST_RECYCLED_COLUMN_ORDER", exercise);
        fn exercise() {
            unsafe {
                let _: Id = msg_send![class!(NSApplication), sharedApplication];
            }
            with_app(files(), |run| {
                run(&mut |host| unsafe {
                    let rect = frame(0., 0., 800., 600.);
                    let alloc: Id = msg_send![class!(NSWindow), alloc];
                    let win: Id = msg_send![alloc,initWithContentRect:rect,styleMask:0_usize,backing:2_usize,defer:false];
                    let _owner = Retained::from_raw(win).unwrap();
                    let _: () = msg_send![win,setReleasedWhenClosed:false];
                    let _: () = msg_send![host.container,setWantsLayer:true];
                    let _: () = msg_send![win,setContentView:host.container];
                    let area = host.areas[0];
                    let group = children(area.document)[1];
                    let row = &host.views[5..10];
                    let column: Id = msg_send![row[2], superview];
                    assert_ne!(column, group);
                    rows::values::invalidate(row[2]);
                    let parent: Id = msg_send![row[2], superview];
                    assert_eq!(parent, column, "one label still shares the column");
                    rows::values::invalidate(row[3]);
                    assert_eq!(children(group), row);
                    for first in [100, 101, 107, 54, 0] {
                        move_to(area, [0., 48. * f64::from(first)]);
                        host.area_scrolled(area.view);
                        assert_native_rows(area.document, &host.views);
                        let ax: Id = msg_send![area.document, accessibilityChildren];
                        let count: usize = msg_send![ax, count];
                        assert_eq!(count, host.views.len());
                        for (i, item) in host.ui.items.iter().enumerate() {
                            if matches!(item.kind, Kind::Text(_)) {
                                let v: Id = msg_send![ax,objectAtIndex:i];
                                let text: *const NSString = msg_send![v, accessibilityValue];
                                assert_eq!((*text).to_string(), item.text);
                            }
                        }
                    }
                    let _: () = msg_send![win,setContentView:null_mut::<Obj>()];
                    let _: () = msg_send![win, close];
                })
            });
        }
    }

    #[test]
    fn shared_row_layers_match_the_separate_views_at_both_scales() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let document = area.document;
                let container = host.container;
                let capture = |scale: f64| {
                    let _: () = msg_send![container, layoutSubtreeIfNeeded];
                    let bounds = frame(0., position(area)[1], 800., 96.);
                    let probe: Id =
                        msg_send![document,bitmapImageRepForCachingDisplayInRect:bounds];
                    let pixels: isize = msg_send![probe, pixelsWide];
                    let factor = 800. * scale / (pixels as f64);
                    let request = frame(0., 0., 800. * factor, 96. * factor);
                    let image: Id =
                        msg_send![document,bitmapImageRepForCachingDisplayInRect:request];
                    let _: () = msg_send![image,setSize:bounds.size];
                    let stride: usize = msg_send![image, bytesPerRow];
                    let height: usize = msg_send![image, pixelsHigh];
                    let data: *mut u8 = msg_send![image, bitmapData];
                    assert_eq!(height, (96. * scale) as usize);
                    data.write_bytes(0, stride * height);
                    let _: () =
                        msg_send![document,cacheDisplayInRect:bounds,toBitmapImageRep:image];
                    std::slice::from_raw_parts(data, stride * height).to_vec()
                };
                for (position, theme) in [
                    (0., Theme::Light),
                    (48. * 157., Theme::Light),
                    (0., Theme::Dark),
                    (48. * 157., Theme::Dark),
                ] {
                    move_to(area, [0., position]);
                    host.area_scrolled(area.view);
                    let mut grouped = host.ui.clone();
                    grouped.apply_theme(theme);
                    let name = if grouped.dark {
                        "NSAppearanceNameDarkAqua"
                    } else {
                        "NSAppearanceNameAqua"
                    };
                    let appearance: Id = msg_send![class!(NSAppearance),appearanceNamed:&*ns(name)];
                    let _: () = msg_send![container,setAppearance:appearance];
                    host.mount(grouped.clone(), false, true, false);
                    let a = capture(1.);
                    let b = capture(2.);
                    let mut flat = grouped.clone();
                    flat.scrolls[0].gestures = 0..0;
                    host.mount(flat, false, false, false);
                    assert_eq!(children(document), host.views);
                    let list: bool = msg_send![document, isAccessibilityElement];
                    assert!(!list);
                    for (scale, actual) in [(1., a), (2., b)] {
                        let reference = capture(scale);
                        assert!(reference.iter().any(|&b| b != 0));
                        assert_eq!(actual.len(), reference.len());
                        let changed = reference
                            .iter()
                            .zip(&actual)
                            .filter(|(a, b)| a != b)
                            .count();
                        assert_eq!(changed, 0, "offset {position}, scale {scale}");
                    }
                    host.mount(grouped, false, false, false);
                    let role: *const NSString = msg_send![document, accessibilityRole];
                    let title: *const NSString = msg_send![document, accessibilityLabel];
                    assert_eq!((*role).to_string(), "AXList");
                    assert_eq!((*title).to_string(), "Files");
                }
            });
        });
    }

    #[test]
    fn selected_background_follows_the_button_and_accessible_content() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let document = host.areas[0].document;
                let grouped = host.ui.clone();
                let selected = grouped
                    .items
                    .iter()
                    .position(|item| matches!(item.kind, Kind::Btn(Button::ActiveRow)))
                    .unwrap();
                let other = selected + 5;
                let mut updated = files();
                updated.0.select(["2"]);
                let changed = updated.render();
                assert!(matches!(
                    changed.items[other].kind,
                    Kind::Btn(Button::ActiveRow)
                ));
                let mut flat = changed.clone();
                flat.scrolls[0].gestures = 0..0;
                for (ui, active, shared) in [
                    (grouped.clone(), selected, true),
                    (changed.clone(), other, true),
                    (flat, other, false),
                    (changed, other, true),
                    (grouped, selected, true),
                ] {
                    host.mount(ui, false, false, false);
                    let accessible: Id = msg_send![document, accessibilityChildren];
                    let count: usize = msg_send![accessible, count];
                    assert_eq!(count, host.views.len());
                    for i in [selected, other] {
                        let button = host.views[i];
                        let owner = rows::background(button);
                        assert_eq!(button != owner, shared);
                        if shared {
                            let backing: Id = msg_send![button, layer];
                            assert!(backing.is_null());
                        }
                        let layer: Id = msg_send![owner, layer];
                        let colored = !layer.is_null() && {
                            let color: *const std::ffi::c_void = msg_send![layer, backgroundColor];
                            !color.is_null()
                        };
                        assert_eq!(colored, i == active);
                        let name: *const NSString = msg_send![button, accessibilityLabel];
                        assert_eq!((*name).to_string(), host.ui.accessible_name(i));
                        // NSButton exposes its cell, while our static
                        // NSControl labels are themselves AX elements.
                        let entry: Id = msg_send![accessible,objectAtIndex:i];
                        let cell: Id = msg_send![button, cell];
                        assert!(entry == cell || entry == button);
                        let role: *const NSString = msg_send![entry, accessibilityRole];
                        assert_eq!((*role).to_string(), "AXButton");
                        let title: *const NSString = msg_send![entry, accessibilityLabel];
                        let axname = title.as_ref().map(ToString::to_string);
                        assert_eq!(axname.as_deref(), Some(host.ui.accessible_name(i)));
                        assert_eq!(
                            host.ui.accessible_name(i).ends_with(", selected"),
                            i == active
                        );
                        let ident: *const NSString = msg_send![entry, accessibilityIdentifier];
                        assert_eq!(ident.as_ref().unwrap().to_string(), host.ui.items[i].action);
                        let caption: Id = msg_send![accessible,objectAtIndex:i+2];
                        assert_eq!(caption, host.views[i + 2]);
                    }
                }
            });
        });
    }

    #[test]
    fn reopened_push_buttons_match_style_and_action_even_after_a_move() {
        appkit_test!("ONBIT_TEST_REOPEN_BUTTONS", exercise);
        fn exercise() {
            let form = |reopen: bool| {
                let mut ui = Ui::default();
                let mut styles = [
                    Button::Normal,
                    Button::Danger,
                    Button::Primary,
                    Button::Normal,
                    Button::Plain,
                    Button::Normal,
                    Button::Normal,
                    Button::Normal,
                ];
                if reopen {
                    styles[3] = Button::Primary;
                    styles[4] = Button::Normal;
                    styles[5] = Button::Plain;
                    ui.text([0, 0, 100, 20], "Header", Style::Body);
                    ui.label_action("6", "Other name");
                    ui.window_press("7");
                }
                for (i, style) in styles.into_iter().enumerate() {
                    ui.button(
                        [if reopen { 10 } else { 0 }, 24 + 32 * i as i32, 90, 28],
                        "Save",
                        Action::none().id(i.to_string()),
                        style,
                    );
                }
                ui
            };
            with_app(files(), |run| {
                run(&mut |host| unsafe {
                    host.mount(form(false), false, false, false);
                    let original = host
                        .views
                        .iter()
                        .map(|&v| Retained::retain(v).unwrap())
                        .collect::<Vec<_>>();
                    host.mount(Ui::default(), false, false, false);
                    host.mount(form(true), false, false, false);
                    for (i, old) in original.iter().enumerate() {
                        let view = host.views[i + 1];
                        assert_eq!(view == Retained::as_ptr(old).cast_mut(), i < 3, "{i}");
                        let tag: isize = msg_send![view, tag];
                        let rect: NSRect = msg_send![view, frame];
                        assert_eq!(tag, (i + 1) as isize);
                        assert_eq!(rect.origin.x, 10.);
                    }
                })
            });
        }
    }

    #[test]
    fn detached_buttons_are_bounded_and_stay_with_their_original_parent() {
        let group = |area: Option<&str>| {
            let mut ui = Ui::default();
            let buttons = |ui: &mut Ui, _| {
                for i in 0..72 {
                    ui.button(
                        [0, i * 24, 72, 22],
                        i.to_string(),
                        Action::none().id(format!("option:{i}")),
                        Button::Plain,
                    );
                }
            };
            if let Some(name) = area {
                ui.scroll_area(
                    [0, 0, 160, 250],
                    name,
                    ScrollAxes::Vertical,
                    [160, 72 * 24],
                    buttons,
                );
            } else {
                buttons(&mut ui, [0; 4]);
            }
            ui
        };
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                host.mount(group(None), false, false, false);
                host.mount(Ui::default(), false, false, false);
                let created = host.created;
                host.mount(group(None), false, false, false);
                assert_eq!(host.created - created, 8);
                host.mount(Ui::default(), false, false, false);
                let created = host.created;
                host.mount(group(Some("options")), false, false, false);
                assert_eq!(host.created - created, 72);
            })
        });
    }
    #[test]
    fn reopening_a_grid_keeps_day_buttons_and_refreshes_their_frames_and_tags() {
        let grid = |shift: bool| {
            let mut ui = Ui::default();
            if shift {
                ui.text([12, 0, 200, 24], "Month", Style::Body);
            }
            let date = onbit_core::forms::Date::new(2026, 12, 20).unwrap();
            ui.month_grid(
                [10, if shift { 32 } else { 0 }, 320, 240],
                date,
                date,
                |_, _| {},
                |_, _| {},
            );
            ui
        };
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                host.mount(grid(false), false, false, false);
                let mut original = Vec::new();
                for (i, it) in host.ui.items.iter().enumerate() {
                    if it.action.starts_with("day:") && it.kind == Kind::Btn(Button::Plain) {
                        original.push((i, Retained::retain(host.views[i]).unwrap()));
                    }
                }
                assert_eq!(original.len(), 30);
                let mut captions = Vec::new();
                let mut remember = |host: &Host| {
                    for (it, &view) in host.ui.items.iter().zip(&host.views) {
                        if matches!(it.kind, Kind::Text(_)) && !captions.contains(&view) {
                            captions.push(view);
                        }
                    }
                    captions.len()
                };
                assert_eq!(remember(host), 8);
                for (round, shift) in [true, false, true].into_iter().enumerate() {
                    host.mount(Ui::default(), false, false, false);
                    let count = host.created;
                    host.mount(grid(shift), false, false, false);
                    // The heading and seven weekday names return every time.
                    // Only the first shifted layout needs an extra caption.
                    assert_eq!(remember(host), 9);
                    let reused = original.len() + 8 + usize::from(shift && round != 0);
                    assert_eq!(host.created - count, host.views.len() - reused);
                    for (it, &view) in host.ui.items.iter().zip(&host.views) {
                        if matches!(it.kind, Kind::Text(_)) {
                            let name: *const NSString = msg_send![view, accessibilityValue];
                            assert_eq!((*name).to_string(), it.text);
                        }
                    }
                    for (i, button) in &original {
                        let index = *i + usize::from(shift);
                        let view = host.views[index];
                        let it = &host.ui.items[index];
                        assert_eq!(view, Retained::as_ptr(button).cast_mut());
                        let actual: NSRect = msg_send![view, frame];
                        let tag: isize = msg_send![view, tag];
                        let cell: Id = msg_send![view, cell];
                        let id: *const NSString = msg_send![cell, accessibilityIdentifier];
                        let title: *const NSString = msg_send![cell, accessibilityTitle];
                        assert_eq!(tag, index as isize);
                        assert_eq!(actual, appkit_frame(it.rect, host.app.size().1));
                        assert_eq!(id.as_ref().unwrap().to_string(), it.action);
                        assert_eq!(title.as_ref().unwrap().to_string(), it.text);
                    }
                }
            });
        });
    }

    #[test]
    fn detached_buttons_never_reassign_focus_pending_presses_or_accessible_identity() {
        let panel = |modified: bool| {
            let mut ui = Ui::default();
            for (i, key) in ["focus", "press", "renamed", "title", "first", "second"]
                .iter()
                .enumerate()
            {
                ui.button(
                    [4, 36 * i as i32, 120, 30],
                    if *key == "title" && modified {
                        "Changed"
                    } else {
                        "Select"
                    },
                    Action::none().id(*key),
                    Button::Plain,
                );
            }
            if modified {
                ui.label_action("renamed", "New accessible name");
            }
            ui
        };
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                host.mount(panel(false), false, false, false);
                let original = host
                    .views
                    .iter()
                    .map(|&v| Retained::retain(v).unwrap())
                    .collect::<Vec<_>>();
                FOCUS.set(host.views[0]);
                let _: () = msg_send![host.views[1],highlight:true];
                host.mount(Ui::default(), false, false, false);
                FOCUS.set(null_mut());
                host.mount(panel(true), false, false, false);
                for (i, old) in original.iter().enumerate() {
                    assert_eq!(
                        host.views[i] == Retained::as_ptr(old).cast_mut(),
                        i >= 4,
                        "{i}"
                    );
                }
            })
        });
    }

    #[test]
    fn relocating_a_row_preserves_local_offsets_and_updates_changed_columns() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let document = host.areas[0].document;
                let original = host.ui.clone();
                let mut adjusted = original.clone();
                for item in &mut adjusted.items[5..10] {
                    item.rect[1] += 4;
                }
                adjusted.items[6].rect[0] += 3;
                adjusted.items[7].rect[0] += 8;
                adjusted.items[7].rect[2] -= 8;
                let same_column = host.views[8];
                let local_before: NSRect = msg_send![same_column, frame];
                for ui in [adjusted, original] {
                    host.mount(ui, false, false, false);
                    assert_native_rows(document, &host.views);
                    assert_eq!(same_column, host.views[8]);
                    let local_now: NSRect = msg_send![same_column, frame];
                    assert_eq!(local_before, local_now);
                    for i in 5..10 {
                        let view = host.views[i];
                        let parent: Id = msg_send![view, superview];
                        let local: NSRect = msg_send![view, frame];
                        let actual: NSRect = msg_send![parent,convertRect:local,toView:document];
                        let item = &host.ui.items[i];
                        let (rect, height) = placement(host.ui.place(i), 600);
                        let mut expected = appkit_frame(rect, height);
                        if let Kind::Text(style) = item.kind {
                            fit_label(&mut expected, &item.text, style);
                        }
                        assert_eq!(actual, expected, "column {i}");
                    }
                }
            });
        });
    }

    #[test]
    fn mixed_content_and_outside_captions_restore_the_flat_order() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let grouped = host.ui.clone();
                let views = host.views.clone();
                for outside in [true, false] {
                    let mut mixed = grouped.clone();
                    if outside {
                        // The label extends beyond the button and must not be clipped.
                        mixed.items[2].rect[0] -= 50;
                    } else {
                        mixed.text([5, 1, 400, 20], "Extra", Style::Body);
                        mixed.scrolls[0].items.end += 1;
                    }
                    host.mount(mixed, false, false, false);
                    assert_eq!(children(area.document), host.views);
                    assert_eq!(host.views[0], views[0]);
                    let (rect, height) = placement(host.ui.place(6), 600);
                    let flat: NSRect = msg_send![host.views[6], frame];
                    assert_eq!(flat, appkit_frame(rect, height));
                    let independent: bool = msg_send![host.views[3], wantsLayer];
                    assert!(independent);
                    let explicit: Id = msg_send![host.views[3], appearance];
                    assert!(!explicit.is_null());
                    host.mount(grouped.clone(), false, false, false);
                    assert_native_rows(area.document, &host.views);
                    let inherited: Id = msg_send![host.views[3], appearance];
                    let own: bool = msg_send![host.views[3], wantsLayer];
                    assert!(inherited.is_null());
                    assert!(!own);
                    assert_eq!(host.views[0], views[0]);
                }
            });
        });
    }

    #[test]
    fn grouped_cursor_and_tracking_updates_keep_tooltips_and_button_hits() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let group = children(area.document)[4];
                let row = row_controls(group);
                for &view in &row {
                    let tracks = || {
                        let areas: Id = msg_send![view, trackingAreas];
                        let n: usize = msg_send![areas, count];
                        n
                    };
                    let original = tracks();
                    let tip = ns("Open document");
                    let _: () = msg_send![view,setToolTip:&*tip];
                    assert_eq!(tracks(), original + 1);
                    for _ in 0..3 {
                        let _: () = msg_send![view, resetCursorRects];
                        let _: () = msg_send![view, updateTrackingAreas];
                        let help: Id = msg_send![view, toolTip];
                        let matches: bool = msg_send![help,isEqualToString:&*tip];
                        assert!(matches);
                        assert_eq!(tracks(), original + 1);
                        let local: NSRect = msg_send![view, frame];
                        let hit: Id = msg_send![view,hitTest:NSPoint::new(local.origin.x+1.,local.origin.y+1.)];
                        if view == row[0] {
                            assert_eq!(hit, view);
                            let button: bool = msg_send![view,isKindOfClass:class!(NSButton)];
                            assert!(button);
                            let _: () = msg_send![view,highlight:true];
                            let pressed: bool = msg_send![view, isHighlighted];
                            assert!(pressed);
                            let _: () = msg_send![view,highlight:false];
                        } else {
                            assert!(hit.is_null());
                        }
                    }
                    let _: () = msg_send![view,setToolTip:null_mut::<Obj>()];
                    let _: () = msg_send![view, resetCursorRects];
                    let _: () = msg_send![view, updateTrackingAreas];
                    assert_eq!(tracks(), original);
                }
                assert_native_rows(area.document, &host.views);
            });
        });
    }

    #[test]
    fn scroll_keeps_the_pixels_of_retained_row_controls() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let _: () = msg_send![host.container, setWantsLayer:true];
                let paint = |host: &Host| {
                    let before = static_text::PAINTED.get();
                    BUTTON_DRAWN.set(0);
                    ICON_DRAWN.set(0);
                    let _: () = msg_send![host.container, layoutSubtreeIfNeeded];
                    let _: () = msg_send![host.container, displayIfNeeded];
                    for v in children(area.document) {
                        let layer: Id = msg_send![v, layer];
                        assert!(!layer.is_null());
                        let _: () = msg_send![v, displayIfNeeded];
                        let _: () = msg_send![layer, displayIfNeeded];
                        for child in children(v) {
                            if !msg_send![child,isMemberOfClass:rows::captions()] {
                                continue;
                            }
                            let l: Id = msg_send![child, layer];
                            let _: () = msg_send![child, displayIfNeeded];
                            let _: () = msg_send![l, displayIfNeeded];
                        }
                    }
                    (
                        BUTTON_DRAWN.get(),
                        ICON_DRAWN.get(),
                        static_text::PAINTED.get() - before,
                    )
                };
                // Twelve visible rows, four buffered on each side. There
                // are three labels per row. Count real native draws, not
                // just assignments of a new string or frame.
                move_to(area, [0., 20. * 48.]);
                host.area_scrolled(area.view);
                assert_eq!(host.views.len(), 20 * 5);
                // The test container has no NSWindow. Install the layers
                // that attaching the hierarchy to a window normally provides.
                let groups = children(area.document);
                assert_eq!(groups.len(), 20);
                for group in groups {
                    let row = row_controls(group);
                    let view = row[0];
                    for v in row {
                        let layer: Id = msg_send![v, layer];
                        assert!(layer.is_null());
                    }
                    let ring: usize = msg_send![view, focusRingType];
                    let mask: NSRect = msg_send![view, focusRingMaskBounds];
                    let bounds: NSRect = msg_send![view, bounds];
                    assert_eq!(ring, 2); // NSFocusRingTypeExterior
                    assert_eq!(mask, bounds);
                }
                assert_eq!(paint(host), (12, 12, 12 * 3));
                let mut previous = 20_i32;
                for row in [21_i32, 22, 28, 27, 21, 1000, 1001] {
                    move_to(area, [0., f64::from(row * 48)]);
                    host.area_scrolled(area.view);
                    let exposed = row.abs_diff(previous).min(12) as usize;
                    let (buttons, icons, labels) = paint(host);
                    assert!(
                        buttons <= exposed && icons <= exposed && labels <= 3 * exposed,
                        "{previous} to {row} painted {buttons} buttons, {icons} icons, {labels} labels"
                    );
                    if row == 1000 {
                        assert_eq!(labels, 36);
                    }
                    assert_eq!(paint(host), (0, 0, 0));
                    previous = row;
                }
            });
        });
    }

    #[test]
    fn only_whole_rows_can_skip_rechecking_native_children() {
        let ui = files().render();
        let layout = rows::Layout::new(&ui);
        let width = layout.widths[0].unwrap();
        let mut slots: Vec<_> = (0..ui.items.len()).map(Some).collect();
        slots.rotate_left(width);
        assert!(layout.rotated(&layout, &slots));
        slots.swap(1, width + 1);
        assert!(!layout.rotated(&layout, &slots));
        slots.swap(1, width + 1);
        slots.swap(2, 3);
        assert!(!layout.rotated(&layout, &slots));
        slots.swap(2, 3);
        slots[0] = None;
        assert!(!layout.rotated(&layout, &slots));
        assert!(!layout.rotated(&layout, &[]));
    }

    #[test]
    fn row_rotations_refresh_the_key_loop_before_navigation_or_at_rest() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let go = |host: &mut Host, row: i32| {
                    move_to(area, [0., f64::from(row * 48)]);
                    host.area_scrolled(area.view);
                };
                go(host, 16);
                tabbing::flush(host.window);
                let window = host.window;
                WINDOWS.with(|windows| windows.bind_native(windows.current(), window as usize));
                let immediate = tabbing::needs_native_navigation();
                REFRESHES.set(0);
                for row in [24, 36, 48, 60] {
                    go(host, row);
                    assert_native_rows(area.document, &host.views);
                }
                let during = REFRESHES.get();
                if immediate {
                    assert!(during > 0);
                } else {
                    assert_eq!(during, 0);
                }
                tabbing::flush(window);
                let after_key = REFRESHES.get();
                assert_eq!(after_key, if immediate { during } else { 1 });
                // A callback already in flight must not rebuild the order twice.
                tabbing::idle(window, sel!(onbitKeyLoop:), null_mut());
                assert_eq!(REFRESHES.get(), after_key);
                go(host, 72);
                tabbing::idle(window, sel!(onbitKeyLoop:), null_mut());
                assert_eq!(REFRESHES.get(), after_key + 1);
                FOCUS.set(host.views[10 * 5]);
                go(host, 80);
                assert_eq!(REFRESHES.get(), after_key + 2, "focused control");
                FOCUS.set(null_mut());
                go(host, 92);
                go(host, 0);
                let resized = REFRESHES.get();
                tabbing::flush(window);
                assert_eq!(
                    REFRESHES.get(),
                    resized,
                    "a changed row count needs an immediate update"
                );
            });
        });
    }

    #[test]
    fn regular_rows_keep_their_views_when_scrolling_both_ways() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let go = |host: &mut Host, row: i32| {
                    move_to(area, [0., f64::from(row * 48)]);
                    host.area_scrolled(area.view);
                };
                go(host, 16);
                let initial = host.created;
                let count = host.views.len();
                assert_eq!(count, 100);
                let layer_owners = || {
                    let mut siblings = children(area.document);
                    siblings.sort_unstable();
                    siblings
                };
                let original = layer_owners();
                let frames: std::collections::HashMap<_, NSRect> = host
                    .views
                    .iter()
                    .map(|&v| (v, msg_send![v, frame]))
                    .collect();
                for row in [24, 36, 48, 60, 72, 70, 63, 54, 30, 1040, 1100] {
                    let old = host.ui.clone();
                    let views = host.views.clone();
                    go(host, row);
                    assert_eq!(host.views.len(), count);
                    assert_eq!(host.created, initial, "new views at {row}");
                    assert_native_rows(area.document, &host.views);
                    assert_eq!(original, layer_owners(), "new backing views at {row}");
                    for (i, (&view, item)) in host.views.iter().zip(&host.ui.items).enumerate() {
                        let (rect, height) = placement(host.ui.place(i), 600);
                        let mut wanted = appkit_frame(rect, height);
                        if let Kind::Text(style) = item.kind {
                            fit_label(&mut wanted, &item.text, style);
                            let native: bool =
                                msg_send![view, isMemberOfClass:static_text::label_class()];
                            assert!(native);
                            let value: *const NSString = msg_send![view, stringValue];
                            assert_eq!((*value).to_string(), item.text);
                        }
                        let parent: Id = msg_send![view, superview];
                        let local: NSRect = msg_send![view, frame];
                        let actual: NSRect =
                            msg_send![parent,convertRect:local,toView:area.document];
                        assert_eq!(actual, wanted);
                        if parent != area.document {
                            assert_eq!(
                                local, frames[&view],
                                "a recycled decoration moved at {row}"
                            );
                        }
                        if !matches!(item.kind, Kind::Btn(_)) {
                            continue;
                        }
                        let caption: *const NSString = msg_send![view, title];
                        assert_eq!((*caption).to_string(), "");
                        let tag: isize = msg_send![view, tag];
                        assert_eq!(tag, i as isize);
                        let key: *const NSString = msg_send![view, accessibilityIdentifier];
                        let name: *const NSString = msg_send![view, accessibilityLabel];
                        let title: *const NSString = msg_send![view, accessibilityTitle];
                        assert_eq!((*key).to_string(), item.action);
                        assert_eq!((*name).to_string(), host.ui.accessible_name(i));
                        assert_eq!((*title).to_string(), host.ui.accessible_name(i));
                        let cell: Id = msg_send![view, cell];
                        let cell_title: *const NSString = msg_send![cell, accessibilityTitle];
                        let cell_key: *const NSString = msg_send![cell, accessibilityIdentifier];
                        assert_eq!(
                            cell_title.as_ref().unwrap().to_string(),
                            host.ui.accessible_name(i)
                        );
                        assert_eq!(cell_key.as_ref().unwrap().to_string(), item.action);
                        if let Some(j) = old.items.iter().position(|was| was.action == item.action)
                        {
                            assert_eq!(views[j], view);
                        }
                    }
                }
            });
        });
    }

    #[test]
    fn recycle_never_assigns_a_focused_button_to_another_file() {
        with_app(files(), |run| {
            run(&mut |host| unsafe {
                let area = host.areas[0];
                let first = host.views[0];
                let _: bool = msg_send![host.window,makeFirstResponder:first];
                move_to(area, [0., 4800.]);
                host.area_scrolled(area.view);
                assert!(!host.views.contains(&first));
                assert_native_rows(area.document, &host.views);
            });
        });
    }

    struct Listed(Rc<RefCell<State>>);
    impl Application for Listed {
        fn title(&self) -> &str {
            "List"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, action: &Action) {
            action.run(&mut self.0.borrow_mut());
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.scroll_area(
                [0, 0, 200, 100],
                "page",
                ScrollAxes::Vertical,
                [0, 600],
                |ui, _| {
                    let names: Vec<_> = (0..30).map(|n| format!("Item {n}")).collect();
                    let items: Vec<_> = names.iter().map(|n| (n.as_str(), n.as_str())).collect();
                    let look = PickerLook {
                        max_height: Some(120),
                        ..PickerLook::default()
                    };
                    let open = self.0.borrow().on("p.open");
                    ui.picker_look(look, |ui| {
                        ui.select([10, 40, 160, 32], "Item 20", open, "p", &items)
                    });
                },
            );
            ui
        }
    }

    #[test]
    fn a_list_lies_over_its_area_and_closes_when_that_scrolls() {
        let state = Rc::new(RefCell::new(State::default()));
        with_app(Box::new(Listed(state.clone())), |run| {
            run(&mut |host| unsafe {
                let page = host.areas[0];
                state.borrow_mut().set("p.open", "1");
                host.render();
                assert_eq!(host.areas.len(), 2);
                let list = host.ui.scrolls[1].clone();
                assert_eq!(list.key, "p:list");
                // Below the clipped page, at the current choice.
                assert!(list.rect[1] >= 72 && list.rect[1] + list.rect[3] > 100);
                let index = |host: &Host, action: &str| {
                    let named = |item: &Item| item.action == action;
                    host.ui.items.iter().position(named).unwrap()
                };
                let chosen = index(host, "p:pick:Item 20");
                assert!(host.ui.visible_rect(chosen).is_some());
                assert!(position(host.areas[1])[1] > 0.);

                // The list's own area scrolls without closing it.
                move_to(host.areas[1], [0., 0.]);
                host.area_scrolled(host.areas[1].view);
                assert!(state.borrow().on("p.open"));

                // The window takes the keyboard when the choices go.
                FOCUS.set(null_mut());
                move_to(page, [0., 20.]);
                host.area_scrolled(page.view);
                assert!(!state.borrow().on("p.open"));
                assert_eq!(host.areas.len(), 1);
                assert_eq!(FOCUS.get(), host.views[index(host, "p:toggle")]);
            });
        });
    }
}
