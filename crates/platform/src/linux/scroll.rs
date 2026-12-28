//! A scroll area is a `GtkScrolledWindow` in the place of its items. The items
//! are children of its own overlay, positioned as in the window's overlay. GTK
//! scrolls, shows the focused control and handles the page keys. The host
//! learns the new position from the adjustments.
use super::*;
use crate::scroll::Key;
use std::cell::Cell;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_adjustment_configure(
        adjustment: Ptr,
        value: f64,
        lower: f64,
        upper: f64,
        step: f64,
        page_step: f64,
        page: f64,
    );
    fn gtk_adjustment_get_page_size(adjustment: Ptr) -> f64;
    fn gtk_adjustment_get_value(adjustment: Ptr) -> f64;
    fn gtk_adjustment_set_value(adjustment: Ptr, value: f64);
    fn gtk_scrolled_window_get_hadjustment(view: Ptr) -> Ptr;
    fn gtk_scrolled_window_get_vadjustment(view: Ptr) -> Ptr;
    fn gtk_scrolled_window_get_hscrollbar(view: Ptr) -> Ptr;
    fn gtk_scrolled_window_get_vscrollbar(view: Ptr) -> Ptr;
    fn gtk_scrolled_window_set_policy(view: Ptr, horizontal: i32, vertical: i32);
    fn gtk_viewport_set_shadow_type(viewport: Ptr, shadow: i32);
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_get_event_type(event: Ptr) -> i32;
    fn gdk_event_get_keyval(event: Ptr, key: *mut u32) -> i32;
    fn gdk_event_get_state(event: Ptr, state: *mut u32) -> i32;
    fn gdk_event_get_window(event: Ptr) -> Ptr;
    fn gdk_window_get_toplevel(window: Ptr) -> Ptr;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_idle_add_full(
        priority: i32,
        callback: unsafe extern "C" fn(Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    ) -> u32;
}

const SCHEDULED: Field<Cell<bool>> = Field::new(|state| &state.scrolled);

#[derive(Clone, Copy)]
pub(super) struct Area {
    /// The overlay child. It has no window of its own, so that later controls
    /// are drawn above the area. See `Kind::NativeSurface`.
    pub(super) holder: Ptr,
    pub(super) view: Ptr,
    pub(super) overlay: Ptr,
    surface: Ptr,
}

impl Area {
    unsafe fn adjustments(self) -> [Ptr; 2] {
        [
            gtk_scrolled_window_get_hadjustment(self.view),
            gtk_scrolled_window_get_vadjustment(self.view),
        ]
    }

    unsafe fn read(self, area: &mut ScrollArea) {
        let axes = [area.axes.horizontal(), area.axes.vertical()];
        for (axis, adjustment) in self.adjustments().into_iter().enumerate() {
            area.viewport[axis] = gtk_adjustment_get_page_size(adjustment).floor() as i32;
            area.offset[axis] = if axes[axis] {
                gtk_adjustment_get_value(adjustment)
            } else {
                0.
            };
        }
    }

    pub(super) unsafe fn move_to(self, offset: [f64; 2]) {
        for (adjustment, value) in self.adjustments().into_iter().zip(offset) {
            gtk_adjustment_set_value(adjustment, value);
        }
    }

    /// GTK learns the new extent only with the next allocation. Until then a
    /// request could not go beyond the old one.
    unsafe fn configure(self, area: &ScrollArea) {
        for (axis, adjustment) in self.adjustments().into_iter().enumerate() {
            let page = f64::from(area.viewport[axis]);
            let upper = page.max(area.content[axis].into());
            let value = area.offset[axis];
            gtk_adjustment_configure(adjustment, value, 0., upper, page * 0.1, page * 0.9, page);
        }
    }
}

unsafe extern "C" fn moved(_: Ptr, data: Ptr) {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| match slot.try_borrow_mut() {
            Ok(mut slot) => {
                if let Some(host) = slot.as_mut() {
                    host.areas_moved();
                }
            }
            // A render reads the positions itself. For anything else that
            // keeps the application busy, look again later.
            Err(_) => schedule(),
        });
    });
}

// The position also changes while GTK allocates. Widgets must not change then.
unsafe fn schedule() {
    if !SCHEDULED.with(|scheduled| scheduled.replace(true)) {
        let id = WINDOWS.with(Windows::current).0 as Ptr;
        g_idle_add_full(100, step, id, None);
    }
}

unsafe extern "C" fn step(data: Ptr) -> i32 {
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                g_timeout_add(16, step, data);
                return;
            };
            SCHEDULED.with(|scheduled| scheduled.set(false));
            if let Some(host) = slot.as_mut() {
                host.areas_moved();
                if std::mem::take(&mut host.wants_rows) {
                    host.commit_fields();
                    host.render();
                }
            }
        });
    });
    0
}

unsafe fn create(root: Ptr, area: &ScrollArea) -> Area {
    let holder = gtk_box_new(0, 0);
    let view = gtk_scrolled_window_new(null_mut(), null_mut());
    // GTK_POLICY_AUTOMATIC or GTK_POLICY_NEVER.
    let policy = |scrolls: bool| if scrolls { 1 } else { 2 };
    gtk_scrolled_window_set_policy(
        view,
        policy(area.axes.horizontal()),
        policy(area.axes.vertical()),
    );
    indicators::watch(view);
    // Adds a viewport that follows the keyboard focus.
    let (overlay, surface) = make_overlay(view);
    gtk_viewport_set_shadow_type(gtk_bin_get_child(view), 0);
    gtk_box_pack_start(holder, view, 1, 1, 0);
    g_object_set_data_full(
        holder,
        RECT_KEY.as_ptr(),
        Box::into_raw(Box::new(area.rect)).cast(),
        free_rect,
    );
    gtk_widget_show(overlay);
    gtk_widget_show(view);
    gtk_widget_show(holder);
    gtk_overlay_add_overlay(root, holder);
    let native = Area {
        holder,
        view,
        overlay,
        surface,
    };
    let id = WINDOWS.with(Windows::current).0 as Ptr;
    for adjustment in native.adjustments() {
        for signal in [c"value-changed", c"changed"] {
            g_signal_connect_data(
                adjustment,
                signal.as_ptr(),
                moved as *const c_void,
                id,
                null_mut(),
                0,
            );
        }
    }
    native
}

impl Host {
    /// Create, size and remove the containers. The items follow.
    pub(super) unsafe fn mount_areas(&mut self, next: &mut Ui) -> Vec<Area> {
        for (native, area) in self.areas.iter().zip(&mut self.ui.scrolls) {
            native.read(area);
        }
        next.keep_scroll(&self.ui);
        let mut areas = Vec::with_capacity(next.scrolls.len());
        for area in &mut next.scrolls {
            // The axes belong to the container, as the key does.
            let prior = self
                .ui
                .scrolls
                .iter()
                .position(|old| old.key == area.key)
                .filter(|&index| index < self.areas.len());
            let native = match prior {
                Some(index) => {
                    let old = &self.ui.scrolls[index];
                    // Keep the space of a scroll bar until GTK allocates.
                    for axis in 0..2 {
                        let bar = old.rect[axis + 2] - old.viewport[axis];
                        area.viewport[axis] = (area.rect[axis + 2] - bar.max(0)).max(0);
                    }
                    let native = self.areas[index];
                    if old.axes != area.axes {
                        let policy = |scrolls: bool| if scrolls { 1 } else { 2 };
                        gtk_scrolled_window_set_policy(
                            native.view,
                            policy(area.axes.horizontal()),
                            policy(area.axes.vertical()),
                        );
                    }
                    if old.rect != area.rect {
                        self.resize_slot(native.holder, area.rect);
                    }
                    native
                }
                None => {
                    area.viewport = [area.rect[2], area.rect[3]];
                    create(self.overlay, area)
                }
            };
            area.offset = area.clamp(area.offset);
            let extent = |axis: usize, scrolls: bool| {
                if scrolls {
                    area.content[axis].max(0)
                } else {
                    0
                }
            };
            gtk_widget_set_size_request(
                native.surface,
                extent(0, area.axes.horizontal()),
                extent(1, area.axes.vertical()),
            );
            native.configure(area);
            for widget in [
                native.view,
                gtk_scrolled_window_get_hscrollbar(native.view),
                gtk_scrolled_window_get_vscrollbar(native.view),
            ] {
                self.theme.apply(widget, next.dark);
            }
            areas.push(native);
        }
        areas
    }

    /// Set the order of the children of every overlay. `stacked` is the current
    /// order of a view without areas.
    pub(super) unsafe fn stack_children(
        &self,
        next: &Ui,
        areas: &[Area],
        stacked: Vec<Ptr>,
        ordered: &[Ptr],
    ) -> usize {
        let mut root = Vec::with_capacity(ordered.len() + areas.len());
        // A radio group is one stop. `route` moves inside it with the arrow keys.
        let mut stops = Vec::with_capacity(root.capacity());
        for index in 0..=ordered.len() {
            for (area, native) in next.scrolls.iter().zip(areas) {
                if area.items.start == index {
                    root.push(native.holder);
                    stops.push(native.holder);
                }
            }
            if index < ordered.len() && next.scroll_of(index).is_none() {
                root.push(ordered[index]);
                if next.tab_stops_at(index, None) {
                    stops.push(ordered[index]);
                }
            }
        }
        tab_order(self.overlay, &stops);
        if areas.is_empty() {
            return reorder(self.overlay, stacked, &root);
        }
        let mut reordered = reorder(self.overlay, children(self.overlay, self.surface), &root);
        for (area, native) in next.scrolls.iter().zip(areas) {
            let current = children(native.overlay, native.surface);
            let ordered = &ordered[area.items.clone()];
            let stops: Vec<_> = (area.items.clone().zip(ordered))
                .filter(|&(index, _)| next.tab_stops_at(index, None))
                .map(|(_, &widget)| widget)
                .collect();
            tab_order(native.overlay, &stops);
            reordered += reorder(native.overlay, current, ordered);
        }
        reordered
    }

    /// Take over the positions from GTK.
    unsafe fn areas_moved(&mut self) {
        let before: Vec<_> = self.ui.scrolls.iter().map(ScrollArea::position).collect();
        for (native, area) in self.areas.iter().zip(&mut self.ui.scrolls) {
            native.read(area);
        }
        if self.ui.scrolls.iter().map(ScrollArea::position).eq(before) {
            return;
        }
        if self.scroll.report(&mut *self.model, &self.ui) {
            self.wants_rows = true;
            schedule();
        }
        if !surface::empty() {
            let (shown, scale) = events::surface_state(self.window);
            surface::sync(&mut *self.model, &self.ui, shown, scale);
        }
        chrome::shape(self.window, &self.ui);
        cursor::refresh(self.window, self.overlay, &self.ui, self.size);
        self.hover();
    }

    /// Before surfaces learn whether they can be seen.
    pub(super) unsafe fn apply_scroll_requests(&mut self) {
        for index in crate::scroll::take_requests(&mut *self.model, &mut self.ui) {
            self.areas[index].move_to(self.ui.scrolls[index].offset);
        }
    }
}

#[repr(C)]
struct List {
    data: Ptr,
    next: *mut List,
    previous: *mut List,
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_container_get_children(container: Ptr) -> *mut List;
    fn gtk_container_get_focus_chain(container: Ptr, chain: *mut *mut List) -> i32;
    fn gtk_container_set_focus_chain(container: Ptr, chain: *mut List);
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_list_free(list: *mut List);
    fn g_list_prepend(list: *mut List, data: Ptr) -> *mut List;
}

/// Let Tab follow the order of the items. GTK sorts by the position in the
/// parent window, but an overlay gives each child a window of its own. All
/// children then lie at its origin, and GTK would sort them by height.
unsafe fn tab_order(overlay: Ptr, ordered: &[Ptr]) {
    let mut chain = null_mut();
    if gtk_container_get_focus_chain(overlay, &raw mut chain) != 0 {
        let mut node = chain;
        let mut same = true;
        for &widget in ordered {
            same = same && !node.is_null() && (*node).data == widget;
            if !same {
                break;
            }
            node = (*node).next;
        }
        same = same && node.is_null();
        g_list_free(chain);
        if same {
            return;
        }
    }
    let list = ordered
        .iter()
        .rev()
        .fold(null_mut(), |list, &widget| g_list_prepend(list, widget));
    gtk_container_set_focus_chain(overlay, list);
    g_list_free(list);
}

/// The current order of an overlay's children above its own content.
pub(super) unsafe fn children(overlay: Ptr, content: Ptr) -> Vec<Ptr> {
    let list = gtk_container_get_children(overlay);
    let mut found = Vec::new();
    let mut node = list;
    while let Some(entry) = node.as_ref() {
        if entry.data != content {
            found.push(entry.data);
        }
        node = entry.next;
    }
    g_list_free(list);
    found
}

unsafe fn reorder(overlay: Ptr, mut stacked: Vec<Ptr>, ordered: &[Ptr]) -> usize {
    if stacked == ordered {
        return 0;
    }
    let mut reordered = 0;
    for (i, &widget) in ordered.iter().enumerate() {
        if stacked[i] == widget {
            continue;
        }
        let from = i + stacked[i..].iter().position(|&w| w == widget).unwrap();
        // Moving toward the front does not unmap or reparent the child.
        gtk_overlay_reorder_overlay(overlay, widget, i as i32);
        reordered += 1;
        stacked[i..=from].rotate_right(1);
    }
    // GTK 3 updates widget order and keyboard traversal separately
    // from the stacking order of the overlay's GDK child windows.
    for &widget in ordered {
        let layer = gtk_widget_get_parent_window(widget);
        if !layer.is_null() {
            gdk_window_raise(layer);
        }
    }
    reordered
}

/// GTK moves the focus with arrow keys and scrolls with the page keys while a
/// control inside an area has the focus. Without a focus the keys scroll the
/// only area of the window.
pub(super) unsafe fn key(event: Ptr) -> bool {
    if gdk_event_get_event_type(event) != 8 {
        return false;
    }
    let (mut code, mut state) = (0, 0);
    gdk_event_get_keyval(event, &mut code);
    gdk_event_get_state(event, &mut state);
    // Shift, control, alt and the super keys.
    if state & (1 | 4 | 8 | (1 << 6) | (1 << 26) | (1 << 28)) != 0 {
        return false;
    }
    let key = match code {
        0xff50 | 0xff95 => Key::Home,
        0xff51 | 0xff96 => Key::Left,
        0xff52 | 0xff97 => Key::Up,
        0xff53 | 0xff98 => Key::Right,
        0xff54 | 0xff99 => Key::Down,
        0xff55 | 0xff9a => Key::PageUp,
        0xff56 | 0xff9b => Key::PageDown,
        0xff57 | 0xff9c => Key::End,
        _ => return false,
    };
    let target = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let source = gdk_event_get_window(event);
        if source.is_null()
            || gdk_window_get_toplevel(source) != pointer::gtk_widget_get_window(host.window)
            || !gtk_window_get_focus(host.window).is_null()
        {
            return None;
        }
        let (index, offset) = crate::scroll::key(&host.ui, None, key)?;
        Some((host.areas[index], offset))
    });
    if let Some((area, offset)) = target {
        area.move_to(offset);
    }
    target.is_some()
}

#[cfg(test)]
pub(super) mod tests {
    use super::surface_order::{open_offscreen, paint, with_host};
    use super::*;
    use std::rc::Rc;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_widget_get_parent(widget: Ptr) -> Ptr;
        fn gtk_widget_translate_coordinates(
            from: Ptr,
            to: Ptr,
            x: i32,
            y: i32,
            left: *mut i32,
            top: *mut i32,
        ) -> i32;
    }

    const RED: u32 = 0xff0000;
    const LIME: u32 = 0x00ff00;
    const NAVY: u32 = 0x000080;

    struct Data {
        rows: Cell<i32>,
        label: RefCell<String>,
        name: RefCell<String>,
        request: RefCell<Option<ScrollRequest>>,
        wants_render: Cell<bool>,
        positions: RefCell<Vec<ScrollPosition>>,
        renders: Cell<usize>,
        away: Cell<bool>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
            assert_eq!(area, "list");
            self.0.positions.borrow_mut().push(position);
            self.0.wants_render.get()
        }
        fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
            self.0.request.take()
        }
        fn title(&self) -> &str {
            "Areas"
        }
        fn size(&self) -> (i32, i32) {
            super::surface_order::SIZE
        }
        fn value(&self, _: &str) -> &str {
            // Replaced only by `edit`, between two reads.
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
            ui.panel([0, 0, 800, 600], Fill::Rgb(NAVY), 0);
            if data.away.get() {
                return ui;
            }
            let rows = data.rows.get();
            ui.scroll_area(
                [20, 40, 200, 100],
                "list",
                ScrollAxes::Vertical,
                [0, rows * 40],
                |ui, [x, y, w, _]| {
                    ui.panel([x, y, w - 40, 80], Fill::Rgb(RED), 0);
                    ui.text([x, y, w - 40, 40], &*data.label.borrow(), Style::Body);
                    ui.field([x, y + 40, 120, 32], "Name", "name", false);
                    ui.native_surface([x, y + 80, 100, 40], "view");
                    for row in 3..rows {
                        let id = Action::none().id(format!("row-{row}"));
                        let rect = [x, y + row * 40, 120, 40];
                        ui.button(rect, format!("Row {row}"), id, Button::Normal);
                    }
                },
            );
            // Above the area, as an open menu.
            ui.panel([150, 60, 60, 40], Fill::Rgb(LIME), 0);
            ui
        }
    }

    unsafe fn at(widget: Ptr, overlay: Ptr) -> (i32, i32) {
        let (mut x, mut y) = (0, 0);
        gtk_widget_translate_coordinates(widget, overlay, 0, 0, &mut x, &mut y);
        (x, y)
    }

    pub(in super::super) unsafe fn areas_scroll_in_place() {
        let data = Rc::new(Data {
            rows: Cell::new(20),
            label: RefCell::new("First".into()),
            name: Default::default(),
            request: Default::default(),
            wants_render: Default::default(),
            positions: Default::default(),
            renders: Default::default(),
            away: Default::default(),
        });
        let window = insert_window(Box::new(Model(data.clone())), false);
        let offscreen = open_offscreen(window);
        let pixel = paint(window, offscreen, "areas");
        let host = |f: &mut dyn FnMut(&mut Host)| with_host(window, f);
        let read = || with_host(window, |h| h.ui.scrolls[0].position());
        let (area, overlay, widgets) =
            with_host(window, |h| (h.areas[0], h.overlay, h.widgets.clone()));

        // Order, place and clip.
        host(&mut |h| {
            let root = children(h.overlay, h.surface);
            assert_eq!(root, [widgets[0], area.holder, widgets[22]]);
            assert_eq!(children(area.overlay, area.surface), widgets[1..22]);
        });
        assert_eq!(at(widgets[3], overlay), (20, 80));
        assert_eq!(pixel(170, 50), RED, "inside");
        assert_eq!(pixel(30, 30), NAVY, "above the clip");
        assert_eq!(pixel(60, 150), NAVY, "below the clip");
        assert_eq!(pixel(180, 80), LIME, "a later control covers the area");
        assert_eq!(read().viewport[1], 100);
        assert_eq!(data.positions.borrow().last(), Some(&read()));

        // GTK scrolls without a render.
        let renders = data.renders.get();
        area.move_to([0., 90.]);
        let pixel = paint(window, offscreen, "scrolled");
        assert_eq!(data.renders.get(), renders);
        assert_eq!(read().offset, [0., 90.]);
        assert_eq!(data.positions.borrow().last(), Some(&read()));
        assert_eq!(at(widgets[3], overlay), (20, -10));
        assert_ne!(pixel(170, 50), RED, "scrolled out");
        assert_eq!(pixel(60, 30), NAVY, "clipped");
        area.move_to([0., 400.]);
        let _ = paint(window, offscreen, "surface scrolled out");
        // The window itself stays hidden here, so no visibility is reported.
        host(&mut |h| assert_eq!(h.ui.visible_rect(4), None));

        // A render for new rows keeps typed text, the focus and the position.
        data.wants_render.set(true);
        gtk_entry_set_text(widgets[3], c"한글".as_ptr());
        area.move_to([0., 200.]);
        let _ = paint(window, offscreen, "rows");
        assert!(data.renders.get() > renders);
        assert_eq!(*data.name.borrow(), "한글");
        assert_eq!(read().offset, [0., 200.]);
        data.wants_render.set(false);
        *data.label.borrow_mut() = "Changed".into();
        data.rows.set(24);
        host(&mut |h| h.render());
        let _ = paint(window, offscreen, "more rows");
        host(&mut |h| {
            assert_eq!(h.widgets[..22], widgets[..22]);
            assert_eq!(h.widgets[26], widgets[22]);
            assert_eq!(h.areas[0].holder, area.holder);
        });
        assert_eq!(read().offset, [0., 200.]);

        // A request reaches rows of the same render.
        data.rows.set(40);
        *data.request.borrow_mut() = Some(ScrollRequest::item("list", "row-39"));
        host(&mut |h| h.render());
        let _ = paint(window, offscreen, "request");
        assert_eq!(read().offset, [0., 1500.]);

        // The keyboard focus scrolls to its control.
        pointer::gtk_widget_grab_focus(widgets[5]);
        let _ = paint(window, offscreen, "focus");
        assert_eq!(read().offset, [0., 120.]);

        // Shorter content, then another view.
        data.rows.set(5);
        host(&mut |h| h.render());
        let _ = paint(window, offscreen, "fewer rows");
        assert_eq!(read().offset, [0., 100.]);
        data.away.set(true);
        host(&mut |h| {
            h.render();
            assert!(h.areas.is_empty());
            assert_eq!(gtk_widget_get_parent(h.widgets[0]), h.overlay);
        });
        data.away.set(false);
        host(&mut |h| h.render());
        let _ = paint(window, offscreen, "back");
        assert_eq!(read().offset, [0., 0.]);
        gtk_widget_destroy(offscreen);
        gtk_widget_destroy(window);
    }
}
