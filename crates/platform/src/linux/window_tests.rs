//! Windows on a real display. The ignored tests show windows for a moment and
//! need a desktop session: `cargo test -p onbit-platform -- --ignored`.
use super::*;
use std::{cell::Cell, rc::Rc};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration() -> i32;
    fn gtk_window_resize(window: Ptr, width: i32, height: i32);
    fn gtk_window_maximize(window: Ptr);
    fn gtk_window_unmaximize(window: Ptr);
    fn gtk_window_is_maximized(window: Ptr) -> i32;
    fn gtk_window_has_toplevel_focus(window: Ptr) -> i32;
    fn gtk_window_get_focus(window: Ptr) -> Ptr;
    fn gtk_window_move(window: Ptr, x: i32, y: i32);
    fn gtk_widget_get_allocation(widget: Ptr, allocation: *mut [i32; 4]);
    fn gtk_widget_translate_coordinates(
        source: Ptr,
        target: Ptr,
        x: i32,
        y: i32,
        target_x: *mut i32,
        target_y: *mut i32,
    ) -> i32;
}

/// A document window that lays its items out from the size it is given, and a
/// popup with one field.
struct Model {
    popup: Option<Popup>,
    title_bar: bool,
    size: (i32, i32),
    text: Rc<std::cell::RefCell<String>>,
    insets: Rc<Cell<TitleBarInsets>>,
    limits: Rc<Cell<WindowLimits>>,
    menu: bool,
    reopen: Rc<Cell<bool>>,
    redraw: Rc<RefCell<Option<RedrawHandle>>>,
}

impl Model {
    fn new(popup: Option<Popup>, title_bar: bool) -> Self {
        Self {
            popup,
            title_bar,
            size: (560, 320),
            text: Default::default(),
            insets: Default::default(),
            limits: Default::default(),
            menu: false,
            reopen: Default::default(),
            redraw: Default::default(),
        }
    }
}

impl Application for Model {
    fn window_limits(&self) -> WindowLimits {
        self.limits.get()
    }
    fn menu_bar(&self) -> Option<MenuBar> {
        self.menu
            .then(|| MenuBar::new().menu(Menu::new("File", vec![MenuItem::new("save", "Save")])))
    }
    fn window_ready(&mut self, redraw: RedrawHandle) {
        *self.redraw.borrow_mut() = Some(redraw);
    }
    fn take_window_visibility_request(&mut self) -> Option<bool> {
        self.reopen.get().then_some(true)
    }
    fn take_window_bounds_request(&mut self) -> Option<[i32; 4]> {
        self.reopen.get().then_some([0, 0, 650, 420])
    }
    fn take_window_maximized_request(&mut self) -> Option<bool> {
        self.reopen.replace(false).then_some(true)
    }
    fn observes_window_events(&self) -> bool {
        true
    }
    fn popup(&self) -> Option<Popup> {
        self.popup
    }
    fn title_bar(&self) -> Option<TitleBar> {
        self.title_bar.then(|| TitleBar::new(40))
    }
    fn title_bar_insets_changed(&mut self, insets: TitleBarInsets) {
        self.insets.set(insets);
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        if let WindowEvent::Resized { width, height, .. } = event {
            self.size = (width, height);
        }
        false
    }
    fn title(&self) -> &str {
        "Onbit window test"
    }
    fn size(&self) -> (i32, i32) {
        self.size
    }
    fn value(&self, _: &str) -> &str {
        // The tests change the value outside the window's callbacks.
        unsafe { &*self.text.as_ptr() }
    }
    fn edit(&mut self, _: &str, value: String) {
        *self.text.borrow_mut() = value;
    }
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        let (width, height) = self.size;
        let mut ui = Ui::default();
        ui.panel([0, 0, width, height], Fill::Card, 0);
        ui.panel([0, 0, width, 40], Fill::Sidebar, 0);
        let right = self.insets.get().right;
        ui.button(
            [width - right - 84, 4, 72, 32],
            "Close",
            Action::none().id("close"),
            Button::Normal,
        );
        ui.field([24, 60, width - 48, 34], "Type here", "text", false);
        ui.text_area([24, 100, width - 48, 60], "Notes", "text");
        ui.text(
            [24, height - 30, width - 48, 24],
            format!("{width} {height}"),
            Style::Body,
        );
        ui
    }
}

unsafe fn start() {
    assert_ne!(
        gtk_init_check(null_mut(), null_mut()),
        0,
        "no display: run this test inside a desktop session"
    );
    pointer::install();
}

unsafe fn pump(milliseconds: u64) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(milliseconds);
    while std::time::Instant::now() < end {
        while gtk_events_pending() != 0 {
            gtk_main_iteration();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn id_of(window: Ptr) -> WindowId {
    WINDOWS
        .with(|windows| windows.id_for_native(window as usize))
        .expect("open window")
}

unsafe fn with_host<T>(window: Ptr, f: impl FnOnce(&mut Host) -> T) -> T {
    in_window(id_of(window), || {
        HOST.with(|slot| f(slot.borrow_mut().as_mut().expect("host")))
    })
    .expect("window scope")
}

/// Every control sits at the rectangle of its item.
unsafe fn assert_placed(window: Ptr, stage: &str) {
    let (overlay, width, items) = with_host(window, |h| {
        let items: Vec<_> = h.ui.items.iter().map(|item| item.rect).collect();
        (
            h.overlay,
            h.size.0,
            items.into_iter().zip(h.widgets.clone()).collect::<Vec<_>>(),
        )
    });
    let mut area = [0; 4];
    gtk_widget_get_allocation(chrome::content_widget(window), &mut area);
    assert_eq!(area[2], width, "{stage}: the model has the content width");
    for ([x, y, w, h], widget) in items {
        let mut allocation = [0; 4];
        gtk_widget_get_allocation(widget, &mut allocation);
        let (mut left, mut top) = (-1, -1);
        gtk_widget_translate_coordinates(widget, overlay, 0, 0, &mut left, &mut top);
        assert_eq!(
            [left, top, allocation[2], allocation[3]],
            [x, y, w, h],
            "{stage}"
        );
    }
}

#[test]
#[ignore = "shows a window"]
fn a_maximized_title_bar_window_keeps_its_content() {
    gtk_test(|| unsafe {
        start();
        let model = Model::new(None, true);
        let insets = model.insets.clone();
        let window = insert_window(Box::new(model), true);
        pump(800);
        assert_placed(window, "opened");
        let opened = insets.get();
        let size = content_size(window);
        gtk_window_maximize(window);
        pump(1200);
        assert_ne!(gtk_window_is_maximized(window), 0);
        assert_placed(window, "maximized");
        assert_eq!(insets.get(), opened, "maximized insets");
        gtk_window_unmaximize(window);
        pump(1200);
        assert_placed(window, "restored");
        assert_eq!(content_size(window), size);
        gtk_widget_destroy(window);
        pump(200);
    });
}

unsafe fn content_size(window: Ptr) -> (i32, i32) {
    let mut area = [0; 4];
    let content = with_host(window, |host| host.scroller);
    gtk_widget_get_allocation(content, &mut area);
    (area[2], area[3])
}

#[test]
#[ignore = "needs a window manager"]
fn restore_keeps_the_content_minimum_without_including_the_menu_or_shadow() {
    gtk_test(|| unsafe {
        start();
        for titled in [false, true] {
            let mut model = Model::new(None, titled);
            model.menu = !titled;
            let limits = model.limits.clone();
            limits.set(WindowLimits::new().min_size(430, 280));
            let window = insert_window(Box::new(model), true);
            pump(500);
            assert_eq!(menu::height(window) > 0, !titled);
            gtk_window_resize(window, 200, 200);
            pump(500);
            assert_eq!(content_size(window), (430, 280));
            for _ in 0..2 {
                gtk_window_maximize(window);
                pump(650);
                assert_ne!(gtk_window_is_maximized(window), 0);
                gtk_window_unmaximize(window);
                pump(650);
                assert_eq!(gtk_window_is_maximized(window), 0);
                assert_eq!(content_size(window), (430, 280));
            }
            limits.set(WindowLimits::new());
            with_host(window, |h| h.render());
            pump(200);
            gtk_window_resize(window, 380, 250 + menu::height(window));
            pump(500);
            assert_eq!(content_size(window), (380, 250));
            gtk_widget_destroy(window);
            pump(100);
        }
    });
}

#[test]
#[ignore = "needs a Wayland compositor"]
fn restore_uses_the_requested_bounds_when_reopening_maximized() {
    gtk_test(|| unsafe {
        start();
        if !chrome::is_wayland() {
            return;
        }
        let model = Model::new(None, true);
        let redraw = model.redraw.clone();
        let reopen = model.reopen.clone();
        let window = insert_window(Box::new(model), true);
        pump(500);
        gtk_widget_set_visible(window, 0);
        pump(200);
        reopen.set(true);
        redraw.borrow().as_ref().unwrap().request();
        pump(700);
        assert_ne!(gtk_window_is_maximized(window), 0);
        gtk_window_unmaximize(window);
        pump(700);
        assert_eq!(content_size(window), (650, 420));
        gtk_window_resize(window, 480, 300);
        pump(500);
        gtk_window_maximize(window);
        pump(700);
        gtk_window_unmaximize(window);
        pump(700);
        assert_eq!(content_size(window), (480, 300));
        gtk_widget_destroy(window);
        pump(100);
    });
}

#[test]
#[ignore = "shows a window"]
fn a_focusable_popup_takes_the_keyboard_on_wayland() {
    gtk_test(|| {
        // An X11 window manager may withhold focus from a window that no user
        // event opened.
        let x11 = std::env::var("GDK_BACKEND").is_ok_and(|backend| backend.starts_with("x11"));
        if x11 || std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return;
        }
        unsafe {
            start();
            let parent = insert_window(Box::new(Model::new(None, false)), true);
            pump(800);
            let popup = in_window(id_of(parent), || {
                let spec = Popup::new().anchor(100, 100).close_on_outside_click(true);
                insert_window(Box::new(Model::new(Some(spec), false)), true)
            })
            .unwrap();
            pump(1200);
            let focused = gtk_window_has_toplevel_focus(popup) != 0;
            let parent_focused = gtk_window_has_toplevel_focus(parent) != 0;
            let entry = with_host(popup, |h| h.widgets[h.fields[0]]);
            pointer::gtk_widget_grab_focus(entry);
            pump(100);
            let in_entry = gtk_window_get_focus(popup) == entry;
            gtk_widget_destroy(popup);
            gtk_widget_destroy(parent);
            pump(200);
            assert!(
                focused && !parent_focused && in_entry,
                "popup {focused}, parent {parent_focused}, entry {in_entry}"
            );
        }
    });
}

#[test]
#[ignore = "shows a window"]
fn a_moved_popup_keeps_typed_text() {
    gtk_test(|| {
        unsafe {
            start();
            // On X11 a move changes the content bounds, which asks for a redraw.
            let popup = insert_window(Box::new(Model::new(Some(Popup::new()), false)), true);
            pump(800);
            let entry = with_host(popup, |h| h.widgets[h.fields[0]]);
            gtk_entry_set_text(entry, c"ab".as_ptr());
            gtk_window_move(popup, 40, 40);
            pump(800);
            let text = CStr::from_ptr(gtk_entry_get_text(entry)).to_owned();
            gtk_widget_destroy(popup);
            pump(200);
            assert_eq!(text.as_c_str(), c"ab");
        }
    });
}

#[test]
fn typed_text_survives_a_render_until_the_model_replaces_it() {
    gtk_test(|| {
        unsafe {
            start();
            let model = Model::new(None, false);
            let value = model.text.clone();
            let window = insert_window(Box::new(model), false);
            let (entry, area) =
                with_host(window, |h| (h.widgets[h.fields[0]], h.widgets[h.fields[1]]));
            let typed = || CStr::from_ptr(gtk_entry_get_text(entry)).to_str().unwrap();
            // A redraw, for example after the window moved, before any action.
            gtk_entry_set_text(entry, c"ab".as_ptr());
            editing::set_text(area, "lines");
            with_host(window, |h| h.render());
            assert_eq!(typed(), "ab");
            assert_eq!(editing::text(area), "lines");
            // A replaced value wins.
            *value.borrow_mut() = "reset".into();
            with_host(window, |h| h.render());
            assert_eq!(typed(), "reset");
            assert_eq!(editing::text(area), "reset");
            // Clearing after the text was committed empties the field again.
            *value.borrow_mut() = String::new();
            with_host(window, |h| h.render());
            gtk_entry_set_text(entry, c"sent".as_ptr());
            editing::set_text(area, "sent");
            with_host(window, |h| h.commit_fields());
            value.borrow_mut().clear();
            with_host(window, |h| h.render());
            assert_eq!(typed(), "");
            assert_eq!(editing::text(area), "");
            gtk_widget_destroy(window);
        }
    });
}

#[test]
fn the_content_of_every_window_is_inside_its_decorations() {
    gtk_test(|| unsafe {
        start();
        let first = insert_window(Box::new(Model::new(None, false)), false);
        let second = in_window(id_of(first), || {
            insert_window(Box::new(Model::new(None, false)), false)
        })
        .unwrap();
        for window in [first, second] {
            // A window's own allocation includes client side shadows.
            let content = in_window(id_of(window), || chrome::content_widget(window)).unwrap();
            assert_ne!(content, window);
        }
        gtk_widget_destroy(second);
        gtk_widget_destroy(first);
    });
}
