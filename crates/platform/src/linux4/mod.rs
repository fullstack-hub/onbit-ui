//! GTK 4 backend. Each window owns a retained set of native controls.
//! GTK signs up for frame callbacks only while the model requests them.
use crate::{
    content, surface,
    windows_state::{Field, WindowId, Windows},
};
use gtk4::{self as gtk, gdk, gio, glib, prelude::*};
use onbit_core::*;
use std::{
    cell::RefCell,
    ffi::{CStr, c_char, c_void},
    ptr::{NonNull, null_mut},
    time::{Duration, Instant},
};
mod caption;
pub(crate) mod controls;
mod digits;
mod events;
#[path = "../linux/fullscreen.rs"]
mod fullscreen;
mod menus;
mod row_caption;
mod row_paint;
mod row_shift;
pub(crate) use menus::{active, context_menu};
#[cfg(feature = "diagnostics")]
mod diagnostics;
#[path = "../linux/tray.rs"]
mod tray;
#[cfg(feature = "diagnostics")]
pub use diagnostics::{benchmark, measure_actions, measure_list, verify};

// Raw object pointers are used only at the shared tray and native handle boundaries.
type Ptr = *mut c_void;
type Str = *const c_char;
unsafe extern "C" {
    fn gtk_widget_get_settings(w: Ptr) -> Ptr;
    fn g_object_get(obj: Ptr, property: Str, ...);
    fn g_free(p: Ptr);
    fn g_timeout_add(interval: u32, callback: unsafe extern "C" fn(Ptr) -> i32, data: Ptr) -> u32;
}
unsafe fn gtk_widget_destroy(window: Ptr) {
    // Tray quit bypasses hide-on-close.
    let id = WINDOWS.with(Windows::current);
    if WINDOWS.with(|w| w.native(id)) == Some(window as usize) {
        close(id);
    }
}

fn handle(widget: &impl IsA<gtk::Widget>) -> NativeHandle {
    NativeHandle::Gtk(NonNull::new(widget.as_ref().as_ptr().cast()).unwrap())
}

#[derive(Default)]
pub(crate) struct WindowState {
    host: RefCell<Option<Host>>,
    fullscreen_restore: RefCell<Option<fullscreen::Restore>>,
    fullscreen_monitor: std::cell::Cell<Option<gdk::Monitor>>,
    pub(crate) observer: RefCell<Option<content::Observer>>,
    pub(crate) surfaces: RefCell<surface::Registry>,
    pub(crate) announced: RefCell<crate::accessibility::Tracker>,
    pub(crate) drag: RefCell<crate::drag::Tracker>,
    pub(crate) dialog: RefCell<crate::dialog::Slot>,
    pub(crate) wake: crate::wake::WakeQueue,
    pub(crate) frame: crate::frame::Frame,
    pub(crate) focus: crate::focus::Pending,
    pub(crate) button_ids: crate::focus::buttons::Ids,
    pub(crate) field_focus: crate::field_events::Focused,
    pub(crate) raw_keyboard: std::cell::Cell<bool>,
    pub(crate) limits: crate::limits::Stored,
}
thread_local! {pub(crate) static WINDOWS:Windows=Windows::default();}
const HOST: Field<RefCell<Option<Host>>> = Field::new(|state| &state.host);
const WAKE: Field<crate::wake::WakeQueue> = Field::new(|state| &state.wake);
fn in_window<T>(id: WindowId, f: impl FnOnce() -> T) -> Option<T> {
    WINDOWS.with(|w| w.scope(id, f))
}
fn with<T>(id: WindowId, f: impl FnOnce(&mut Host) -> T) -> Option<T> {
    in_window(id, || {
        HOST.with(|s| Some(f(s.try_borrow_mut().ok()?.as_mut()?)))
    })
    .flatten()
}

struct Ticker(Option<gtk::TickCallbackId>);
impl Drop for Ticker {
    fn drop(&mut self) {
        if let Some(id) = self.0.take() {
            id.remove()
        }
    }
}

struct Host {
    id: WindowId,
    model: Box<dyn Application>,
    window: gtk::Window,
    body: gtk::Box,
    canvas: gtk::Fixed,
    ui: Ui,
    styles: controls::Styles,
    icon_scale: i32,
    seen: std::collections::HashMap<String, (usize, String)>,
    widgets: Vec<gtk::Widget>,
    names: row_caption::Names,
    areas: Vec<controls::Area>,
    scroll: crate::scroll::Tracker,
    clock: crate::playback::Clock,
    pointer: crate::pointer::Pointer,
    window_press: crate::window_press::Capture,
    frames: crate::frames::Slot<Ticker>,
    caption: Option<caption::Layer>,
    step: bool,
    menus: Vec<crate::menu::Titled>,
    bar: Option<gtk::PopoverMenuBar>,
    tip: Option<(gtk::Popover, String)>,
    im: gtk::IMMulticontext,
    dirty: std::collections::HashSet<String>,
    chooser: Option<gtk::FileChooserNative>,
    size: (i32, i32),
    dispatched: usize,
    main_loop: glib::MainLoop,
}

impl Host {
    fn dispatch(&mut self, event: Action) {
        self.clock.1.input(&self.ui, event.key());
        let trigger = self.ui.choice_trigger(event.key());
        self.model.dispatch(&event);
        self.dispatched += 1;
        self.render();
        if let Some(i) = trigger.and_then(|id| self.ui.choice_focus(&id)) {
            self.widgets[i].grab_focus();
        }
    }
    fn render(&mut self) {
        for _ in 0..=crate::scroll::SETTLE {
            #[cfg(feature = "diagnostics")]
            let layout_start = crate::timing::layout_start();
            let mut next = self.model.render().settled(
                &self.ui,
                self.model.size(),
                &crate::fonts::label_width,
            );
            #[cfg(feature = "diagnostics")]
            crate::timing::layout_end(layout_start, next.items.len());
            #[cfg(any(feature = "svg", feature = "png"))]
            content::resolve_images(&mut next, || self.window.scale_factor() as f64);
            surface::release(&mut *self.model, &next);
            self.clock.1.paint(
                &self.ui,
                &mut next,
                !self.window.settings().is_gtk_enable_animations(),
            );
            self.clock.sync(&self.ui, &next);
            next.keep_scroll(&self.ui);
            crate::scroll::take_requests(&mut *self.model, &mut next);
            self.mount(next);
            if !self.scroll.report(&mut *self.model, &self.ui) {
                break;
            }
        }
        if crate::frame::title_changed(self.model.title()) {
            self.window.set_title(Some(self.model.title()));
        }
        if crate::limits::read(&*self.model) {
            self.limits();
        }
        self.menu();
        self.accessibility();
        if crate::raw_keyboard::change(self.ui.raw_keyboard) == Some(true) {
            let im = self.im.clone();
            glib::idle_add_local_once(move || im.reset());
        }
        if let Some([x, y, w, h]) = self.model.ime_cursor_area() {
            self.im
                .set_cursor_location(&gdk::Rectangle::new(x, y, w, h));
        }
        unsafe {
            tray::sync(self.window.as_ptr().cast(), &*self.model);
        }
        surface::sync(
            &mut *self.model,
            &self.ui,
            self.window.is_mapped(),
            self.window.scale_factor() as f64,
        );
        let id = self.id;
        if crate::focus::collect(&mut *self.model) {
            glib::idle_add_local_once(move || {
                with(id, |h| h.apply_focus());
            });
        }
        if crate::dialog::take(&mut *self.model) {
            glib::idle_add_local_once(move || {
                with(id, |h| h.dialog());
            });
        }
        crate::field_events::rendered(&self.ui);
        self.timers();
    }
    fn limits(&self) {
        let limits = self.model.window_limits();
        self.window.set_resizable(limits.resizable);
        let (w, h) = limits.min_size.unwrap_or((-1, -1));
        self.body.set_size_request(w, h);
    }
    fn frame_tick(&mut self) {
        if let Some(layer) = self.caption.as_mut() {
            match layer.ready() {
                Some(true) => {}
                Some(false) => return,
                None => {
                    self.caption = None;
                    return;
                }
            }
        }
        let frame = self.frames.begin(
            Instant::now(),
            self.model.wants_animation_frames(),
            self.window.is_mapped(),
            !self.window.settings().is_gtk_enable_animations(),
        );
        if let Some(frame) = frame {
            self.commit_fields();
            if self.model.animation_frame(frame) {
                self.render()
            } else {
                self.caption = None;
                self.timers()
            }
            self.frames.end();
        } else {
            self.timers();
        }
    }
    fn timers(&mut self) {
        let id = self.id;
        let window = &self.window;
        self.frames.sync(
            self.model.wants_animation_frames(),
            window.is_mapped(),
            || !window.settings().is_gtk_enable_animations(),
            || {
                Some(Ticker(Some(window.add_tick_callback(move |_, _| {
                    with(id, Host::frame_tick);
                    glib::ControlFlow::Continue
                }))))
            },
        );
        let pulse = self
            .ui
            .items
            .iter()
            .any(|i| matches!(i.kind, Kind::IndeterminateProgress));
        if !self.step
            && self.window.is_mapped()
            && (self.clock.active() || self.model.animating() || pulse)
        {
            self.step = true;
            let delay = if self.clock.1.active() { 16 } else { 100 };
            glib::timeout_add_local_once(Duration::from_millis(delay), move || {
                with(id, |h| {
                    h.step = false;
                    if !h.window.is_mapped() {
                        return;
                    }
                    if pulse {
                        for (w, i) in h.widgets.iter().zip(&h.ui.items) {
                            if matches!(i.kind, Kind::IndeterminateProgress)
                                && let Some(p) = w.downcast_ref::<gtk::ProgressBar>()
                            {
                                p.pulse();
                            }
                        }
                    }
                    let changed = h.clock.advance(&h.ui, &mut *h.model);
                    if h.model.animating() {
                        h.model.tick();
                        h.render();
                    } else if changed || h.clock.1.active() {
                        h.render();
                    } else {
                        h.timers();
                    }
                });
            });
        }
    }
}

fn close(id: WindowId) {
    let root = WINDOWS.with(|w| w.root() == Some(id));
    if root {
        let others = WINDOWS.with(|w| w.ids());
        for other in others.into_iter().filter(|i| *i != id) {
            close(other);
        }
    }
    in_window(id, || {
        if let Some(mut h) = HOST.with(|s| s.borrow_mut().take()) {
            if root {
                unsafe { tray::remove() };
                h.main_loop.quit();
            }
            fullscreen::cancel(h.window.as_ptr().cast());
            h.caption = None;
            h.frames.close();
            WAKE.with(|w| w.close());
            crate::dialog::close();
            if let Some(d) = h.chooser.take() {
                d.destroy();
            }
            h.hide_tip();
            surface::close(&mut *h.model);
            content::stop();
            h.window.destroy();
        }
    });
    WINDOWS.with(|w| w.remove(id));
}

fn wake(id: WindowId) {
    let Some((window, requests, main_loop)) = with(id, |h| {
        h.commit_fields();
        if !WAKE.with(|q| q.deliver(&mut *h.model)) {
            return None;
        }
        let req = crate::wake::deliver_redraw(&mut *h.model);
        if !req.close {
            h.render();
        }
        Some((h.window.clone(), req, h.main_loop.clone()))
    })
    .flatten() else {
        return;
    };
    if requests.close {
        close(id);
        return;
    }
    if let Some([_, _, w, h]) = requests.bounds {
        window.set_default_size(w, h);
    }
    if let Some(v) = requests.maximized {
        if v {
            window.maximize()
        } else {
            window.unmaximize()
        }
    }
    match requests.mode {
        Some(WindowMode::Fullscreen) if in_window(id, fullscreen::pending) != Some(true) => {
            window.fullscreen()
        }
        Some(WindowMode::Windowed) => events::leave_fullscreen(id, &window),
        _ => {}
    }
    let mapped = requests.activate && window.is_mapped();
    if let Some(v) = requests.visible {
        window.set_visible(v);
    }
    if requests.activate {
        in_window(id, || {
            events::activate(
                &window,
                mapped,
                requests.activation_token.as_deref(),
                requests.mode != Some(WindowMode::Windowed),
            );
        });
    }
    if requests.minimize {
        window.minimize();
    }
    for child in requests.new_windows {
        open(child, &main_loop, Some(&window));
    }
}

// GTK chooses its renderer when the native window is realized. For 2D
// controls, sending small damaged regions through Cairo avoids a GPU
// submission for every label update. Leave embedded surfaces and explicit
// renderer preferences alone.
fn realize_controls(window: &gtk::Window) {
    if window.is_realized() || std::env::var_os("GSK_RENDERER").is_some() {
        return;
    }
    let display = WidgetExt::display(window);
    // GTK's per-display renderer hint is read synchronously. Only install
    // it in an empty slot and remove only our own static string afterwards.
    let replace = |from, to| unsafe {
        glib::gobject_ffi::g_object_replace_data(
            display.as_ptr().cast(),
            c"gsk-renderer".as_ptr(),
            from,
            to,
            None,
            null_mut(),
        ) != 0
    };
    let cairo = c"cairo".as_ptr().cast_mut().cast();
    if replace(null_mut(), cairo) {
        WidgetExt::realize(window);
        replace(cairo, null_mut());
    }
}

fn open(
    mut model: Box<dyn Application>,
    main_loop: &glib::MainLoop,
    parent: Option<&gtk::Window>,
) -> WindowId {
    let id = WINDOWS.with(|w| w.insert());
    in_window(id, || {
        crate::frame::open(&*model);
        let (w, h) = model.size();
        let window = gtk::Window::builder()
            .title(model.title())
            .default_width(w)
            .default_height(h)
            .build();
        if let Some(parent) = parent {
            window.set_transient_for(Some(parent));
        }
        if let Some([_, _, w, h]) = model.initial_window_bounds() {
            window.set_default_size(w, h);
        }
        if let Some(p) = model.popup() {
            window.set_decorated(false);
            window.set_focusable(p.focusable);
        }
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let root = gtk::Overlay::new();
        root.set_vexpand(true);
        let canvas = row_paint::new();
        canvas.set_overflow(gtk::Overflow::Hidden);
        let sizing = gtk::DrawingArea::new();
        root.set_child(Some(&sizing));
        root.add_overlay(&canvas);
        body.append(&root);
        window.set_child(Some(&body));
        let native = window.as_ptr().cast();
        WINDOWS.with(|w| w.bind_native(id, native as usize));
        let config = parent.is_none().then(|| model.tray_config()).flatten();
        let visible = model.initially_visible();
        if model.initial_window_mode() == WindowMode::Fullscreen {
            window.fullscreen();
        }
        let im = events::install(id, &window, &canvas, &sizing, &*model);
        // A pre-tinted row image has no icon-name for GTK to refresh.
        gtk::IconTheme::for_display(&WidgetExt::display(&window)).connect_closure(
            "changed",
            false,
            glib::closure_local!(
                #[watch]
                window,
                move |_: gtk::IconTheme| {
                    with(id, |host| {
                        let scale = window.scale_factor();
                        for (i, item) in host.ui.items.iter().enumerate() {
                            if matches!(item.kind, Kind::Icon(..))
                                && crate::gtk_shared::in_rows(&host.ui, i)
                            {
                                host.update(&host.widgets[i], &host.ui, i, None, scale);
                            }
                        }
                    });
                }
            ),
        );
        surface::open(&mut *model, handle(&window));
        content::start(
            &mut *model,
            WAKE.with(|q| {
                q.handle(move |_| {
                    glib::idle_add_once(move || wake(id));
                    true
                })
            }),
        );
        let mut host = Host {
            id,
            window: window.clone(),
            model,
            canvas,
            body,
            styles: Default::default(),
            icon_scale: 0,
            seen: Default::default(),
            widgets: vec![],
            names: Default::default(),
            areas: vec![],
            ui: Ui::default(),
            clock: Default::default(),
            frames: Default::default(),
            caption: None,
            scroll: Default::default(),
            pointer: Default::default(),
            window_press: Default::default(),
            step: false,
            tip: None,
            im,
            dirty: Default::default(),
            chooser: None,
            menus: vec![],
            bar: None,
            size: (0, 0),
            dispatched: 0,
            main_loop: main_loop.clone(),
        };
        host.limits();
        host.render();
        let embedded = host
            .ui
            .items
            .iter()
            .any(|i| matches!(i.kind, Kind::NativeSurface(_)));
        HOST.with(|s| s.replace(Some(host)));
        let hidden = config.is_some_and(|c| unsafe { tray::install(native, c) });
        if visible && !hidden {
            if !embedded {
                realize_controls(&window);
            }
            window.present();
        }
    });
    id
}

// X11 otherwise asks for a GL context while opening the display, before
// the first window can select Cairo. On GTK 4.14 that also maps the Mesa
// compiler and the GL vendor libraries into plain 2D applications.
fn init() {
    if !gtk::is_initialized()
        && x11_session(
            std::env::var_os("GDK_BACKEND").as_deref(),
            std::env::var_os("DISPLAY").is_some(),
            std::env::var_os("WAYLAND_DISPLAY").is_some()
                || std::env::var_os("WAYLAND_SOCKET").is_some(),
        )
        && ["GDK_DEBUG", "GDK_DISABLE", "GSK_RENDERER"]
            .iter()
            .all(|k| std::env::var_os(k).is_none())
    {
        let (var, value) = if gtk::minor_version() >= 16 {
            ("GDK_DISABLE", "gl")
        } else {
            ("GDK_DEBUG", "gl-disable")
        };
        unsafe extern "C" {
            fn dlsym(lib: Ptr, name: Str) -> Ptr;
        }
        // SAFETY: Only set a startup default if glibc can prove the process
        // is still single-threaded. Never edit the environment after GTK
        // starts its workers. Other libcs and existing hosts keep their setup.
        unsafe {
            let single = dlsym(null_mut(), c"__libc_single_threaded".as_ptr()).cast::<c_char>();
            if !single.is_null() && *single != 0 {
                std::env::set_var(var, value);
            }
        }
    }
    gtk::init().expect("GTK 4 display");
}

fn x11_session(backend: Option<&std::ffi::OsStr>, display: bool, wayland: bool) -> bool {
    display && backend.map_or(!wayland, |b| b == "x11")
}

pub fn run(model: impl Application + 'static) {
    init();
    let loop_ = glib::MainLoop::new(None, false);
    open(Box::new(model), &loop_, None);
    loop_.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn software_startup_only_on_unambiguous_x11() {
        assert!(x11_session(None, true, false));
        assert!(x11_session(Some("x11".as_ref()), true, true));
        assert!(!x11_session(None, true, true));
        assert!(!x11_session(None, false, false));
        assert!(!x11_session(Some("wayland".as_ref()), true, false));
        assert!(!x11_session(Some("x11,wayland".as_ref()), true, true));
    }
    #[test]
    #[ignore = "requires a display"]
    fn native_control_renderer_is_local_to_one_window() {
        gtk::init().unwrap();
        let window = gtk::Window::new();
        let display = WidgetExt::display(&window);
        let hint = || unsafe {
            glib::gobject_ffi::g_object_get_data(display.as_ptr().cast(), c"gsk-renderer".as_ptr())
        };
        let old = hint();
        realize_controls(&window);
        assert_eq!(hint(), old);
        if std::env::var_os("GSK_RENDERER").is_none() && old.is_null() {
            assert!(window.renderer().unwrap().is::<gtk::gsk::CairoRenderer>());
        } else {
            assert!(!window.is_realized());
        }
        window.destroy();
    }

    #[derive(Default)]
    struct List {
        first: usize,
        text: String,
        changes: Option<std::rc::Rc<std::cell::Cell<usize>>>,
    }

    impl Application for List {
        fn observes_window_events(&self) -> bool {
            self.changes.is_some()
        }
        fn window_content_bounds_changed(&mut self, _: Option<[i32; 4]>, visible: bool) {
            if !visible && let Some(changes) = &self.changes {
                changes.set(changes.get() + 1);
            }
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            if matches!(
                event,
                WindowEvent::ModeChanged(_) | WindowEvent::Resized { .. }
            ) && let Some(changes) = &self.changes
            {
                changes.set(changes.get() + 1);
            }
            false
        }
        fn title(&self) -> &str {
            "List"
        }
        fn size(&self) -> (i32, i32) {
            (800, 600)
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            for i in 0..20 {
                ui.text(
                    [0, i * 24, 780, 24],
                    format!("Row {}", self.first + i as usize),
                    Style::Body,
                );
            }
            ui.items[0].centered = self.first >= 40;
            if (20..=40).contains(&self.first) {
                ui.items[0].syntax = Some(vec![(0..3, Style::Body)].into());
            }
            ui.field([0, 480, 300, 40], "Name", "input", false);
            ui.button(
                [0, 520, 180, 36],
                if self.first >= 40 { "Continue" } else { "Next" },
                Action::message(()).id("next"),
                Button::Normal,
            );
            ui
        }
        fn value(&self, _: &str) -> &str {
            &self.text
        }
        fn edit(&mut self, _: &str, value: String) {
            self.text = value;
        }
        fn dispatch(&mut self, _: &Action) {
            self.first += 20;
        }
    }

    #[test]
    #[ignore = "needs a Wayland compositor with minimization"]
    fn wayland_activation_restores_the_mapped_window() {
        gtk::init().unwrap();
        let main = glib::MainLoop::new(None, false);
        let changes = std::rc::Rc::new(std::cell::Cell::new(0));
        let model = List {
            changes: Some(changes.clone()),
            ..List::default()
        };
        let id = open(Box::new(model), &main, None);
        let window = with(id, |h| h.window.clone()).unwrap();
        let settle = || {
            let stop = main.clone();
            glib::timeout_add_local_once(Duration::from_millis(500), move || stop.quit());
            main.run();
        };
        settle();
        assert_eq!(
            WidgetExt::display(&window).type_().name(),
            "GdkWaylandDisplay"
        );
        let unmapped = std::rc::Rc::new(std::cell::Cell::new(false));
        let observed = unmapped.clone();
        window.connect_unmap(move |_| observed.set(true));
        let geometry = || {
            (
                window.width(),
                window.height(),
                window.is_maximized(),
                window.is_fullscreen(),
            )
        };
        let normal = geometry();
        let display = WidgetExt::display(&window);
        let monitor = || display.monitor_at_surface(&window.surface().unwrap());
        for (maximized, fullscreen) in [(false, false), (false, true), (false, true), (true, false)]
        {
            if maximized {
                window.maximize();
            }
            if fullscreen && let Some(second) = display.monitors().item(1) {
                window.fullscreen_on_monitor(&second.downcast::<gdk::Monitor>().unwrap());
            } else if fullscreen {
                window.fullscreen();
            }
            settle();
            let before = geometry();
            let original_monitor = monitor();
            assert_eq!((before.2, before.3), (maximized, fullscreen));
            assert!(window.is_active());
            window.minimize();
            settle();
            assert!(!window.is_active());
            unmapped.set(false);
            changes.set(0);
            in_window(id, || {
                events::activate(&window, true, Some("onbit-token_TIME1"), true)
            });
            assert!(!unmapped.get());
            in_window(id, || unsafe {
                events::activate_window(window.as_ptr().cast())
            });
            assert!(unmapped.get());
            settle();
            assert!(window.is_active());
            assert_eq!(geometry(), before);
            if fullscreen {
                assert_eq!(monitor(), original_monitor);
                assert_eq!(changes.get(), 0);
                assert_eq!(in_window(id, fullscreen::pending), Some(false));
            }
            if maximized {
                window.unmaximize();
            }
            if fullscreen {
                window.unfullscreen();
            }
            settle();
            assert_eq!(geometry(), normal);
        }
        window.fullscreen();
        settle();
        window.minimize();
        settle();
        in_window(id, || unsafe {
            events::activate_window(window.as_ptr().cast())
        });
        assert_eq!(in_window(id, fullscreen::pending), Some(true));
        menus::command(id, crate::menu::Command::Standard(StandardItem::Fullscreen));
        settle();
        assert_eq!(geometry(), normal);
        assert_eq!(in_window(id, fullscreen::pending), Some(false));
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn focused_button_id_tracks_native_focus_while_the_host_is_busy() {
        gtk::init().unwrap();
        assert_eq!(crate::services::focused_button_id(), None);
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let context = glib::MainContext::default();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while with(id, |h| h.window.is_active()) != Some(true) && std::time::Instant::now() < until
        {
            context.iteration(false);
        }
        with(id, |h| {
            assert!(h.window.is_active());
            let button = h.widgets.last().unwrap();
            assert!(button.grab_focus());
            assert_eq!(
                crate::services::focused_button_id().as_deref(),
                Some("next")
            );
            assert!(h.widgets[20].grab_focus());
            assert_eq!(crate::services::focused_button_id(), None);
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn changing_a_banner_keeps_shifted_controls_and_labels() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let scene = |banner: bool| {
            let mut ui = Ui::default();
            if banner {
                ui.panel([6, 0, 730, 26], Fill::Card, 4);
            }
            for row in 0..12 {
                let y = row * 44 + if banner { 32 } else { 0 };
                ui.text(
                    [8, y, 186, 34],
                    format!("Item {row}{}", if banner { "!" } else { "" }),
                    Style::Body,
                );
                ui.icon([204, y, 28, 28], Icon::Folder, Style::Accent);
                ui.check(
                    [262, y, 176, 34],
                    "Select",
                    Action::none().id(format!("check-{row}")),
                    banner,
                );
                ui.button(
                    [500, y, 99, 34],
                    if banner { "Save" } else { "Edit" },
                    Action::none().id(format!("open-{row}")),
                    Button::Normal,
                );
            }
            ui
        };
        with(id, |h| {
            h.mount(scene(false));
            let widgets = h.widgets.clone();
            for banner in [true, false, true] {
                h.mount(scene(banner));
                let offset = usize::from(banner);
                assert_eq!(&h.widgets[offset..], widgets.as_slice());
                for pair in h.widgets.windows(2) {
                    assert_eq!(pair[1].prev_sibling().as_ref(), Some(&pair[0]));
                }
                for (i, row) in h.widgets[offset..].as_chunks::<4>().0.iter().enumerate() {
                    let label = row[0].downcast_ref::<gtk::Label>().unwrap();
                    let check = row[2].downcast_ref::<gtk::CheckButton>().unwrap();
                    let button = row[3].downcast_ref::<gtk::Button>().unwrap();
                    assert_eq!(
                        label.label().as_str(),
                        format!("Item {i}{}", if banner { "!" } else { "" })
                    );
                    assert_eq!(check.is_active(), banner);
                    assert_eq!(
                        button.label().as_deref(),
                        Some(if banner { "Save" } else { "Edit" })
                    );
                }
            }
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn flat_button_and_check_labels_follow_the_canvas_theme() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        with(id, |h| {
            for theme in [Theme::Dark, Theme::Light] {
                let mut ui = Ui::default();
                ui.button(
                    [0, 0, 80, 30],
                    "12",
                    Action::none().id("day"),
                    Button::Plain,
                );
                ui.button(
                    [0, 40, 80, 30],
                    "Files",
                    Action::none().id("files"),
                    Button::Row,
                );
                ui.check(
                    [0, 80, 140, 30],
                    "Hide reset",
                    Action::none().id("hide"),
                    false,
                );
                ui.radio_group(
                    [0, 120, 180, 30],
                    &[("a", "One"), ("b", "Two")],
                    "group",
                    "a",
                );
                ui.apply_theme(theme);
                h.mount(ui);
                for w in &h.widgets {
                    let label = w.last_child().unwrap().downcast::<gtk::Label>().unwrap();
                    let c = label.style_context().color();
                    let [r, g, b] =
                        [c.red(), c.green(), c.blue()].map(|n| (n * 255.).round() as u32);
                    assert_eq!((r << 16) | (g << 8) | b, theme.ink(Style::Body));
                }
            }
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn unchanged_forms_keep_pending_positions_and_share_css() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        with(id, |h| {
            let providers = h
                .widgets
                .iter()
                .take(20)
                .map(|w| h.styles.installed[w].1.clone())
                .collect::<std::collections::HashSet<_>>();
            let entry = h.widgets[20].clone();
            let layout = h
                .canvas
                .layout_manager()
                .unwrap()
                .layout_child(&entry)
                .downcast::<gtk::FixedLayoutChild>()
                .unwrap();
            let moves = std::rc::Rc::new(std::cell::Cell::new(0));
            let m = moves.clone();
            layout.connect_transform_notify(move |_| m.set(m.get() + 1));
            // No GTK layout pass between these mounts.
            for _ in 0..8 {
                h.mount(h.ui.clone());
            }
            assert_eq!(moves.get(), 0);
            assert_eq!(providers.len(), 1);
            let original = h.ui.clone();
            let mut tinted = original.clone();
            tinted.items[0].kind = Kind::Text(Style::Body.colored(0x065091));
            h.mount(tinted);
            assert!(!providers.contains(&h.styles.installed[&h.widgets[0]].1));
            assert!(providers.contains(&h.styles.installed[&h.widgets[1]].1));
            h.mount(original);
            assert!(providers.contains(&h.styles.installed[&h.widgets[0]].1));
            let mut ui = h.ui.clone();
            ui.items[20].rect = [17, 318, 220, 38];
            h.mount(ui);
            assert_eq!(h.widgets[20], entry);
            assert_eq!(
                h.canvas.child_transform(&entry).unwrap().to_translate(),
                (17., 318.)
            );
            assert_eq!((entry.width_request(), entry.height_request()), (220, 38));
            assert_eq!(moves.get(), 1);
            let mut ui = h.ui.clone();
            ui.items[20].rect = [0, 0, 0, 0];
            h.mount(ui);
            assert!(!entry.is_visible());
            assert_eq!(
                h.canvas
                    .child_transform(&entry)
                    .map(|t| t.to_translate())
                    .unwrap_or_default(),
                (0., 0.)
            );
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn radio_groups_and_pending_editor_text_survive_insertions() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let scene = |extra: bool, key: &str| {
            let mut ui = Ui::default();
            let choices = [("a", "A"), ("b", "B"), ("c", "C")];
            if extra {
                ui.radio_group_vertical([0, 0, 200, 90], &choices, "options", key);
            } else {
                ui.radio_group_vertical([0, 30, 200, 60], &choices[1..], "options", key);
            }
            ui.field([0, 100, 250, 40], "Name", "input", false);
            ui
        };
        with(id, |host| host.mount(scene(false, "b"))).unwrap();
        let entry = with(id, |host| {
            host.widgets[2].clone().downcast::<gtk::Entry>().unwrap()
        })
        .unwrap();
        entry.set_text("입력 중");
        entry.set_position(2);
        with(id, |host| {
            let second = host.widgets[0]
                .clone()
                .downcast::<gtk::CheckButton>()
                .unwrap();
            let changes = std::rc::Rc::new(std::cell::Cell::new(0));
            let count = changes.clone();
            second.connect_label_notify(move |_| count.set(count.get() + 1));
            for key in ["b", "c", "a", "a"] {
                host.mount(scene(true, key));
                assert_eq!(host.widgets[1], second);
                assert_eq!(host.widgets[3], entry);
                assert_eq!(entry.text(), "입력 중");
                assert_eq!(entry.position(), 2);
                assert_eq!(host.seen["input"].0, 3);
                let active = |i: usize| {
                    host.widgets[i]
                        .downcast_ref::<gtk::CheckButton>()
                        .unwrap()
                        .is_active()
                };
                assert_eq!([0, 1, 2].map(active), ["a", "b", "c"].map(|s| s == key));
            }
            assert_eq!(changes.get(), 0);
            second.set_active(true);
            assert!(
                !host.widgets[0]
                    .downcast_ref::<gtk::CheckButton>()
                    .unwrap()
                    .is_active()
            );
            host.mount(scene(false, "b"));
            assert_eq!(host.seen["input"].0, 2);
            assert!(host.dirty.contains("input"));
            host.commit_fields();
            assert_eq!(host.model.value("input"), "입력 중");
            host.mount(Ui::default());
            assert!(host.seen.is_empty() && host.dirty.is_empty());
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn changing_pages_keeps_native_labels_and_entry() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let widgets = with(id, |h| h.widgets.clone()).unwrap();
        let entry = widgets[20].downcast_ref::<gtk::Entry>().unwrap();
        assert_eq!(
            widgets[0].downcast_ref::<gtk::Label>().unwrap().xalign(),
            0.0
        );
        entry.set_text("한글");
        let next = widgets[21].downcast_ref::<gtk::Button>().unwrap();
        let label_changes = std::rc::Rc::new(std::cell::Cell::new(0));
        let changes = label_changes.clone();
        next.connect_notify_local(Some("label"), move |_, _| changes.set(changes.get() + 1));
        next.emit_clicked();
        assert_eq!(label_changes.get(), 0);
        assert!(
            widgets[0]
                .downcast_ref::<gtk::Label>()
                .unwrap()
                .attributes()
                .is_some()
        );
        next.emit_clicked();
        assert_eq!(next.label().as_deref(), Some("Continue"));
        assert_eq!(label_changes.get(), 1);
        assert!(
            widgets[0]
                .downcast_ref::<gtk::Label>()
                .unwrap()
                .attributes()
                .is_some()
        );
        next.emit_clicked();
        assert!(
            widgets[0]
                .downcast_ref::<gtk::Label>()
                .unwrap()
                .attributes()
                .is_none()
        );
        for _ in 0..2 {
            next.emit_clicked();
        }
        assert_eq!(label_changes.get(), 1);
        with(id, |h| {
            assert_eq!(h.widgets, widgets);
            assert_eq!(h.model.value("input"), "한글");
            assert_eq!(
                h.widgets[0].downcast_ref::<gtk::Label>().unwrap().label(),
                "Row 100"
            );
            assert_eq!(
                h.widgets[0].downcast_ref::<gtk::Label>().unwrap().xalign(),
                0.5
            );
        })
        .unwrap();
        close(id);
        assert!(with(id, |_| ()).is_none());
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn removing_a_banner_leaves_the_following_siblings_in_place() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let scene = |banner: bool| {
            let mut ui = Ui::default();
            if banner {
                ui.text([0, 0, 200, 24], "알림", Style::Body);
            }
            ui.field([0, 24, 200, 32], "이름", "input", false);
            for i in 0..8 {
                ui.button(
                    [0, 56 + i * 32, 200, 32],
                    format!("항목 {i}"),
                    Action::none().id(format!("pick{i}")),
                    Button::Normal,
                );
            }
            ui
        };
        with(id, |h| {
            h.mount(scene(true));
            let old = h.widgets.clone();
            let items = h.canvas.observe_children();
            let changed = std::rc::Rc::new(std::cell::Cell::new(0));
            let calls = changed.clone();
            items.connect_items_changed(move |_, _, _, _| calls.set(calls.get() + 1));
            h.mount(scene(false));
            assert_eq!(h.widgets, &old[1..]);
            assert!(old[0].parent().is_none());
            assert_eq!(h.canvas.first_child().as_ref(), h.widgets.first());
            for pair in h.widgets.windows(2) {
                assert_eq!(pair[0].next_sibling().as_ref(), Some(&pair[1]));
            }
            assert_eq!(changed.get(), 1);

            // Inserting the banner before existing controls publishes one
            // addition, with no append followed by a sibling move.
            changed.set(0);
            h.mount(scene(true));
            assert_eq!(&h.widgets[1..], &old[1..]);
            assert_eq!(h.canvas.first_child().as_ref(), h.widgets.first());
            assert_eq!(changed.get(), 1);

            // A matching prefix can still have a retired tail.
            h.mount(Ui::default());
            assert!(h.canvas.first_child().is_none());
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn moving_passive_controls_preserves_textures_and_order() {
        const SQUARE: onbit_core::VectorIcon = onbit_core::VectorIcon {
            view_box: [0., 0., 24., 24.],
            paths: &[onbit_core::VectorPath::fill("M4 4h16v16H4z")],
        };

        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let scene = |x, size, text: &str| {
            let mut ui = Ui::default();
            ui.panel([x, 0, 180 + x, 36], Fill::Canvas, 0);
            ui.icon([x, 2, size, size], SQUARE, Style::Body);
            ui.text([x + 38, 2, 130, 32], text, Style::Body);
            ui
        };
        with(id, |h| {
            h.mount(scene(0, 20, "서울"));
            let before = h.widgets.clone();
            let image = before[1].downcast_ref::<gtk::Image>().unwrap();
            let original = image.paintable().unwrap();
            h.mount(scene(11, 20, "부산"));
            assert_eq!(h.widgets, before);
            assert_eq!(before[0].width_request(), 191);
            assert_eq!(image.prev_sibling().as_ref(), Some(&before[0]));
            assert_eq!(image.next_sibling().as_ref(), Some(&before[2]));
            assert_eq!(image.paintable().unwrap(), original);
            assert_eq!(
                before[2].downcast_ref::<gtk::Label>().unwrap().label(),
                "부산"
            );
            h.mount(scene(22, 30, "부산"));
            assert_eq!(h.widgets, before);
            let larger = image.paintable().unwrap();
            assert_ne!(larger, original);
            assert_eq!(larger.intrinsic_width(), 30 * h.window.scale_factor());
            let mut changed = scene(22, 30, "부산");
            changed.items[1].kind = Kind::Icon("folder".into(), Style::Body);
            h.mount(changed);
            assert_eq!(image.storage_type(), gtk::ImageType::IconName);
            h.mount(scene(22, 30, "부산"));
            assert!(image.paintable().is_some());
            assert!(image.icon_name().is_none());
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn picture_fills_the_core_frame_and_reuses_the_texture_on_resize() {
        gtk::init().unwrap();
        let texture = {
            let image =
                media::Raster::from_rgba(2, 1, vec![255, 0, 0, 128, 0, 0, 255, 255]).unwrap();
            controls::texture(&image)
        };
        let mut pixels = [0; 8];
        texture.download(&mut pixels, 8);
        assert_eq!(pixels[..4], 0x80800000_u32.to_ne_bytes());
        assert_eq!(pixels[4..], 0xff0000ff_u32.to_ne_bytes());

        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let raster = media::Raster::from_rgb(2, 1, vec![0xff0000, 0x0000ff]).unwrap();
        let scene = |stretch: bool| {
            let mut ui = Ui::default();
            ui.raster_image([0, 0, 100, 100], &raster);
            if stretch {
                // A stretched image has a destination independent of the source ratio.
                ui.items[0].rect = [10, 20, 60, 90];
            }
            ui
        };
        with(id, |host| {
            host.mount(scene(false));
            let picture = host.widgets[0].clone().downcast::<gtk::Picture>().unwrap();
            let texture = picture.paintable().unwrap();
            assert!(picture.can_shrink());
            assert!(!picture.is_keep_aspect_ratio());
            assert_eq!(host.ui.items[0].rect, [0, 25, 100, 50]);
            assert_eq!(
                (picture.width_request(), picture.height_request()),
                (100, 50)
            );
            host.mount(scene(true));
            assert_eq!(host.widgets[0], *picture.upcast_ref::<gtk::Widget>());
            assert_eq!(picture.paintable().unwrap(), texture);
            assert_eq!(
                (picture.width_request(), picture.height_request()),
                (60, 90)
            );
            assert!(!picture.is_keep_aspect_ratio());
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn row_list_recycles_complete_rows_and_keeps_native_order() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let mut rows = RowList::new("files").label("Files");
        rows.set_uniform_rows(10_000, 48);
        rows.select(["225"]);
        let mut scene = |first: i32| {
            let mut ui = Ui::default();
            rows.scrolled(
                "files",
                ScrollPosition {
                    offset: [0., f64::from(first * 48)],
                    viewport: [800, 576],
                    content: [800, 480_000],
                },
            );
            rows.show(&mut ui, [0, 12, 800, 576], |ui, [x, y, w, _], row| {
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
                    Style::Body,
                );
                name
            });
            ui
        };
        with(id, |host| {
            host.mount(scene(24));
            let initial = host.widgets.clone();
            assert_eq!(initial.len(), 100);
            let folder = initial[1].downcast_ref::<gtk::Image>().unwrap();
            let texture = folder.paintable().and_downcast::<gdk::MemoryTexture>();
            let theme = gtk::IconTheme::for_display(&WidgetExt::display(folder));
            if theme.has_icon("folder-symbolic") {
                let side = 20 * host.icon_scale;
                let image = texture.as_ref().expect("pre-tinted folder");
                assert_eq!((image.width(), image.height()), (side, side));
                let second = initial[6].downcast_ref::<gtk::Image>().unwrap();
                assert_eq!(
                    second.paintable().and_downcast::<gdk::MemoryTexture>(),
                    texture
                );
            }
            if gtk::check_version(4, 8, 0).is_none() {
                assert_eq!(initial[2].type_().name(), "GtkInscription");
            }
            let document = initial[0]
                .parent()
                .unwrap()
                .parent()
                .and_downcast::<gtk::Fixed>()
                .unwrap();
            let children = document.observe_children();
            let original_rows: Vec<_> = initial
                .as_chunks::<5>()
                .0
                .iter()
                .map(|chunk| chunk[0].parent().unwrap())
                .collect();
            let check_order = |host: &Host| {
                let mut next = document.first_child();
                let (chunks, extra) = host.widgets.as_chunks::<5>();
                assert!(extra.is_empty());
                for chunk in chunks {
                    let row = next.and_downcast::<gtk::Fixed>().unwrap();
                    next = row.next_sibling();
                    assert_eq!(row.first_child().as_ref(), chunk.first());
                    for (n, w) in chunk.iter().enumerate() {
                        assert_eq!(row.upcast_ref::<gtk::Widget>(), &w.parent().unwrap());
                        assert_eq!(w.next_sibling().as_ref(), chunk.get(n + 1));
                    }
                }
                assert!(next.is_none());
            };
            let changes = std::rc::Rc::new(std::cell::Cell::new(0_usize));
            let count = changes.clone();
            children.connect_items_changed(move |_, _, _, _| count.set(count.get() + 1));
            for first in [25, 24, 30, 36, 48, 60, 56, 44, 220, 249, 42, 9950] {
                let old = host.ui.clone();
                let prior = host.widgets.clone();
                changes.set(0);
                host.mount(scene(first));
                // Count changes to GTK's actual sibling model. Overscan
                // can move a different number of rows than the viewport.
                let rotation = prior.iter().position(|w| w == &host.widgets[0]).unwrap();
                let shorter = rotation.min(initial.len() - rotation) / 5;
                assert!(
                    changes.get() <= shorter,
                    "at row {first}: {} changes for {shorter} rows",
                    changes.get()
                );
                let created = host
                    .widgets
                    .iter()
                    .filter(|w| !initial.contains(*w))
                    .count();
                assert_eq!(created, 0, "new widgets at {first}");
                assert_eq!(
                    folder.paintable().and_downcast::<gdk::MemoryTexture>(),
                    texture
                );
                assert_eq!(host.widgets.len(), initial.len());
                check_order(host);
                for (i, w) in host.widgets.iter().enumerate() {
                    assert!(original_rows.contains(&w.parent().unwrap()));
                    let parent = w.parent().and_downcast::<gtk::Fixed>().unwrap();
                    let [x, y, width, height] = host.ui.place(i).1;
                    let position = parent
                        .child_transform(w)
                        .map_or((0., 0.), |t| t.to_translate());
                    let (dx, dy) = document
                        .child_transform(&parent)
                        .map_or((0., 0.), |t| t.to_translate());
                    assert_eq!((position.0 + dx, position.1 + dy), (x as f32, y as f32));
                    assert_eq!((w.width_request(), w.height_request()), (width, height));
                    let item = &host.ui.items[i];
                    if matches!(item.kind, Kind::Text(_)) {
                        assert_eq!(w.accessible_role(), gtk::AccessibleRole::Label);
                        if let Some(label) = w.downcast_ref::<gtk::Label>() {
                            assert_eq!(label.label().as_str(), item.text);
                        } else {
                            assert_eq!(w.type_().name(), "GtkInscription");
                            assert_eq!(w.property::<String>("text"), item.text);
                            assert_eq!(w.property::<f32>("yalign"), 0.5);
                            assert_eq!(w.property::<f32>("xalign"), 0.);
                        }
                    }
                    if w.is::<gtk::Button>() {
                        if let Some(j) = old.items.iter().position(|p| p.action == item.action) {
                            assert_eq!(w, &prior[j]);
                        }
                    }
                    if matches!(item.kind, Kind::Text(_) | Kind::Btn(_)) {
                        let text = std::ffi::CString::new(host.ui.accessible_name(i)).unwrap();
                        let mismatch = unsafe {
                            gtk::ffi::gtk_test_accessible_check_property(
                                w.as_ptr().cast(),
                                gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                                text.as_ptr(),
                            )
                        };
                        assert!(mismatch.is_null());
                    }
                }
            }
            if texture.is_some() {
                let mut next = scene(9950);
                if let Kind::Icon(_, style) = &mut next.items[1].kind {
                    *style = Style::Muted;
                }
                let current = host.widgets[1]
                    .downcast_ref::<gtk::Image>()
                    .unwrap()
                    .clone();
                let original = current.paintable().unwrap();
                host.mount(next);
                assert_ne!(current.paintable().unwrap(), original);
                host.mount(scene(9950));
            }
            let pressed = host.widgets[0].clone();
            let focused = host.widgets[5].clone();
            pressed.set_state_flags(gtk::StateFlags::ACTIVE, false);
            gtk::prelude::GtkWindowExt::set_focus(&host.window, Some(&focused));
            assert_eq!(
                gtk::prelude::GtkWindowExt::focus(&host.window),
                Some(focused.clone())
            );
            host.mount(scene(80));
            assert!(!host.widgets.contains(&pressed));
            assert!(!host.widgets.contains(&focused));
            assert_eq!(
                gtk::prelude::GtkWindowExt::focus(&host.window).as_ref(),
                Some(host.areas[0].view.upcast_ref())
            );
            check_order(host);
            let mut shifted = scene(80);
            shifted.items[2].rect[0] += 4;
            host.mount(shifted);
            let label = &host.widgets[2];
            let row = label.parent().and_downcast::<gtk::Fixed>().unwrap();
            assert_eq!(
                row.child_transform(label).unwrap().to_translate(),
                (48., 2.)
            );
            host.canvas.allocate(800, 600, -1, None);
            assert!(!row.is_focusable());
            let hit = row.pick(8., 24., gtk::PickFlags::DEFAULT).unwrap();
            assert!(hit == host.widgets[0] || hit.is_ancestor(&host.widgets[0]));
            // A decoration outside its button needs a flat document. Switch
            // back while the previous layout is still pending in GTK.
            let kept = host.widgets[5].clone();
            gtk::prelude::GtkWindowExt::set_focus(&host.window, Some(&kept));
            let mut mixed = scene(80);
            mixed.items[2].rect[0] = -4;
            host.mount(mixed);
            assert!(host.widgets[2].is::<gtk::Label>());
            assert_eq!(
                gtk::prelude::GtkWindowExt::focus(&host.window).as_ref(),
                Some(&kept)
            );
            assert_eq!(document.first_child().as_ref(), host.widgets.first());
            for (i, w) in host.widgets.iter().enumerate() {
                assert_eq!(w.parent().as_ref(), Some(document.upcast_ref()));
                assert_eq!(w.next_sibling().as_ref(), host.widgets.get(i + 1));
                let [x, y, _, _] = host.ui.place(i).1;
                assert_eq!(
                    document
                        .child_transform(w)
                        .map_or((0., 0.), |t| t.to_translate()),
                    (x as f32, y as f32)
                );
            }
            host.mount(scene(80));
            assert_eq!(
                gtk::prelude::GtkWindowExt::focus(&host.window).as_ref(),
                Some(&kept)
            );
            check_order(host);
            // Only a recycled, already allocated cell can skip ellipsis.
            use gtk::pango::EllipsizeMode;
            let canvas = host.canvas.clone();
            let allocate = || {
                canvas.measure(gtk::Orientation::Horizontal, -1);
                canvas.measure(gtk::Orientation::Vertical, 800);
                canvas.allocate(800, 600, -1, None);
            };
            allocate();
            gtk::prelude::GtkWindowExt::set_focus(&host.window, None::<&gtk::Widget>);
            let mut first = 80;
            let name = host.widgets[2].clone();
            let mut replace = |host: &mut Host, text: &str, width, fits: bool| {
                first += 20;
                let mut next = scene(first);
                next.items[2].text = text.into();
                next.items[2].rect[2] = width;
                host.mount(next);
                allocate();
                let current = host.widgets[2].clone();
                if width == 620 {
                    assert_eq!(name, current);
                }
                if let Some(label) = current.downcast_ref::<gtk::Label>() {
                    assert_eq!(label.label().as_str(), text);
                    if !fits {
                        assert_eq!(label.ellipsize(), EllipsizeMode::End);
                        assert!(label.layout().is_ellipsized());
                    } else {
                        assert_eq!(label.ellipsize(), EllipsizeMode::None);
                    }
                } else {
                    assert_eq!(current.property::<String>("text"), text);
                    let overflow = current.property_value("text-overflow");
                    let (_, mode) = glib::EnumValue::from_value(&overflow).unwrap();
                    assert_eq!(mode.nick(), "ellipsize-end");
                }
                assert_eq!(current.width(), width);
            };
            replace(host, "문서 A", 620, true);
            // The visible text changed, but the trimmed spoken name stayed the same.
            replace(host, " 문서 A ", 620, true);
            let mismatch = unsafe {
                gtk::ffi::gtk_test_accessible_check_property(
                    name.as_ptr().cast(),
                    gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                    c"문서 A".as_ptr(),
                )
            };
            assert!(mismatch.is_null());
            let long = "문서 🦀 ".repeat(80);
            replace(host, &long, 620, false);
            replace(host, "short filename", 620, true);
            replace(host, "short filename", 42, false);
            if host
                .window
                .renderer()
                .is_some_and(|r| r.is::<gtk::gsk::CairoRenderer>())
            {
                for (first, new_rows) in [
                    (0, 12),
                    (1, 1),
                    (120, 12),
                    (121, 1),
                    (127, 6),
                    (126, 1),
                    (120, 6),
                ] {
                    let mut ui = scene(first);
                    ui.scrolls[0].offset[1] = f64::from(first * 48);
                    host.mount(ui);
                    let view = &host.areas[0].view;
                    allocate();
                    row_paint::check(&host.canvas, view, new_rows);
                }
                let mut updated = scene(120);
                updated.scrolls[0].offset[1] = 120. * 48.;
                let i = updated
                    .items
                    .iter()
                    .position(|it| it.text == "File 124")
                    .unwrap();
                updated.items[i].text = "Renamed".into();
                host.mount(updated);
                allocate();
                row_paint::check(&host.canvas, &host.areas[0].view, 1);
            }
            // A fully named row announces its columns once. Changing the
            // number must draw the same pixels as a separate GTK label.
            if gtk::check_version(4, 8, 0).is_none() {
                let named = |mut ui: Ui, name: &str| {
                    ui.items[2].text = name.to_owned();
                    ui.label_action(
                        ui.items[0].action.clone(),
                        format!(
                            "{name}, {}, {}, selected",
                            ui.items[3].text, ui.items[4].text
                        ),
                    );
                    ui
                };
                let pixels = |w: &gtk::Widget| {
                    let snap = gtk::Snapshot::new();
                    w.parent().unwrap().snapshot_child(w, &snap);
                    let image =
                        gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 800, 48)
                            .unwrap();
                    let cr = gtk::cairo::Context::new(&image).unwrap();
                    snap.to_node().unwrap().draw(&cr);
                    drop(cr);
                    image.take_data().unwrap().to_vec()
                };
                let mut normal = scene(120);
                normal.items[2].text = "File 491".into();
                host.mount(normal.clone());
                allocate();
                let expected = pixels(&host.widgets[2]);
                host.mount(named(normal.clone(), "File 306"));
                allocate();
                let cell = host.widgets[2].clone();
                assert!(cell.is::<row_caption::Caption>());
                assert_eq!(cell.accessible_role(), gtk::AccessibleRole::Presentation);
                assert!(pixels(&cell) != expected);
                host.mount(named(normal.clone(), "File 491"));
                allocate();
                assert_eq!(host.widgets[2], cell);
                assert!(pixels(&cell) == expected);
                let label = std::ffi::CString::new(host.ui.accessible_name(0)).unwrap();
                let mismatch = unsafe {
                    gtk::ffi::gtk_test_accessible_check_property(
                        host.widgets[0].as_ptr().cast(),
                        gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                        label.as_ptr(),
                    )
                };
                assert!(mismatch.is_null());
                host.mount(normal);
                allocate();
                assert_eq!(
                    host.widgets[2].accessible_role(),
                    gtk::AccessibleRole::Label
                );
                check_order(host);
                let named_rows = |mut ui: Ui| {
                    for first in (0..ui.items.len()).step_by(5) {
                        let text = format!(
                            "{}, {}, {}",
                            ui.items[first + 2].text,
                            ui.items[first + 3].text,
                            ui.items[first + 4].text
                        );
                        ui.label_action(ui.items[first].action.clone(), text);
                    }
                    ui
                };
                host.mount(named_rows(scene(200)));
                for first in [212, 224, 236] {
                    host.mount(named_rows(scene(first)));
                    check_order(host);
                }
                assert!(host.names.active());
                host.names.flush();
                for i in (0..host.widgets.len()).step_by(5) {
                    let button = &host.widgets[i];
                    let expected = std::ffi::CString::new(host.ui.accessible_name(i)).unwrap();
                    let mismatch = unsafe {
                        gtk::ffi::gtk_test_accessible_check_property(
                            button.as_ptr().cast(),
                            gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                            expected.as_ptr(),
                        )
                    };
                    assert!(mismatch.is_null());
                }
                host.mount(named_rows(scene(248)));
                assert!(host.names.active());
                host.mount(scene(249));
                assert!(!host.names.active());
                check_order(host);
                // Exercise direct glyph columns as well as the mixed-font rows above.
                let mut ui = scene(3000);
                for item in &mut ui.items {
                    if let Some(number) = item.text.strip_prefix("문서 ") {
                        item.text = format!("Document {number}");
                    }
                }
                ui.scrolls[0].offset[1] = 3000. * 48.;
                host.mount(named_rows(ui));
                allocate();
                row_paint::check(&host.canvas, &host.areas[0].view, 12);
            }
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn scrolling_keeps_overlapping_row_buttons_in_order() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let scene = |first| {
            let mut ui = Ui::default();
            ui.data_list(
                [0, 0, 800, 600],
                24,
                data::Viewport::new(10_000, first, 25),
                |i| (format!("항목 {i}"), Action::message(i), i == 12),
            );
            ui
        };
        with(id, |host| {
            host.mount(scene(0));
            let mut before = 0;
            for first in [1, 2, 7, 4, 0] {
                let old = host.widgets.clone();
                host.mount(scene(first));
                for (i, w) in host.widgets.iter().enumerate() {
                    let index = first + i;
                    if (before..before + 25).contains(&index) {
                        assert_eq!(w, &old[index - before]);
                    }
                    assert_eq!(w.next_sibling().as_ref(), host.widgets.get(i + 1));
                    let title = format!("항목 {index}");
                    let b = w.downcast_ref::<gtk::Button>().unwrap();
                    assert_eq!(b.label().as_deref(), Some(title.as_str()));
                    let expected = std::ffi::CString::new(title).unwrap();
                    let mismatch = unsafe {
                        gtk::ffi::gtk_test_accessible_check_property(
                            b.as_ptr().cast(),
                            gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                            expected.as_ptr(),
                        )
                    };
                    assert!(mismatch.is_null());
                    assert_eq!(host.ui.items[i].event().get::<usize>(), Some(&index));
                }
                before = first;
            }
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a Wayland GTK 4.8+ display with animations enabled"]
    fn animated_caption_uses_display_frames_and_returns_to_gtk() {
        struct Animated {
            number: u32,
            main: glib::MainLoop,
        }
        impl Application for Animated {
            fn title(&self) -> &str {
                "Update"
            }
            fn size(&self) -> (i32, i32) {
                (400, 160)
            }
            fn render(&self) -> Ui {
                let mut ui = Ui::default();
                ui.button(
                    [15, 30, 180, 36],
                    format!("저장 {}", self.number),
                    Action::message(()).id("save"),
                    Button::Normal,
                );
                ui
            }
            fn value(&self, _: &str) -> &str {
                ""
            }
            fn edit(&mut self, _: &str, _: String) {}
            fn dispatch(&mut self, _: &Action) {}
            fn wants_animation_frames(&self) -> bool {
                true
            }
            fn animation_frame(&mut self, _: AnimationFrame) -> bool {
                self.number += 1;
                if self.number == 12 {
                    self.main.quit();
                }
                true
            }
        }
        gtk::init().unwrap();
        let main = glib::MainLoop::new(None, false);
        let id = open(
            Box::new(Animated {
                number: 0,
                main: main.clone(),
            }),
            &main,
            None,
        );
        let stop = main.clone();
        let guard = glib::timeout_add_local_once(Duration::from_secs(4), move || stop.quit());
        main.run();
        with(id, |h| {
            let button = h.widgets[0].downcast_ref::<gtk::Button>().unwrap().clone();
            let label = button.child().unwrap();
            assert_ne!(label.property::<String>("text"), "저장 12");
            assert!(h.caption.is_some());
            assert!(!label.is_child_visible());
            // Render the same caption through GTK again. Compare bytes
            // including the baseline and antialiasing of the glyphs.
            h.caption.as_ref().unwrap().check_digits();
            let pixels = h.caption.as_ref().unwrap().test_pixels();
            h.caption = None;
            assert_eq!(label.property::<String>("text"), "저장 12");
            let rect = label.compute_bounds(&button).unwrap();
            let scene = gtk::Snapshot::new();
            button.snapshot_child(&label, &scene);
            let scene = scene.to_node().unwrap();
            let scale = label.scale_factor();
            let image = gtk::cairo::ImageSurface::create(
                gtk::cairo::Format::ARgb32,
                label.width() * scale,
                label.height() * scale,
            )
            .unwrap();
            image.set_device_scale(scale.into(), scale.into());
            assert_eq!(
                pixels.len(),
                (label.width() * label.height() * 4 * scale * scale) as usize
            );
            let cr = gtk::cairo::Context::new(&image).unwrap();
            cr.translate(-f64::from(rect.x()), -f64::from(rect.y()));
            scene.draw(&cr);
            drop(cr);
            let shown = image.take_data().unwrap();
            assert!(shown.iter().any(|&v| v > 0));
            assert!(shown.as_ref() == pixels.as_slice());
            h.refresh_caption(&h.model.render(), 0).unwrap();
            let mismatch = unsafe {
                gtk::ffi::gtk_test_accessible_check_property(
                    button.as_ptr().cast(),
                    gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                    c"저장 12".as_ptr(),
                )
            };
            assert!(mismatch.is_null());

            // A control covering the caption must take precedence even
            // before GTK allocates the new sibling.
            let mut ui = h.model.render();
            ui.items[0].text = "저장 13".into();
            ui.text([15, 30, 180, 36], "Busy", Style::Body);
            h.mount(ui);
            assert!(h.caption.is_none());
            assert!(label.is_child_visible());
            assert_eq!(label.property::<String>("text"), "저장 13");
            assert_eq!(button.upcast_ref::<gtk::Widget>(), &h.widgets[0]);
        })
        .unwrap();
        guard.remove();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn changing_an_allocated_button_caption_keeps_the_native_button() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        with(id, |h| {
            let scene = |text: &str, spoken: Option<&str>| {
                let mut ui = Ui::default();
                ui.button(
                    [15, 30, 180, 36],
                    text,
                    Action::message(()).id("save"),
                    Button::Normal,
                );
                if let Some(name) = spoken {
                    ui.label_action("save", name);
                }
                ui
            };
            h.mount(scene("저장", None));
            let canvas = h.canvas.clone();
            let allocate = || {
                canvas.measure(gtk::Orientation::Horizontal, -1);
                canvas.measure(gtk::Orientation::Vertical, 800);
                canvas.allocate(800, 600, -1, None);
            };
            allocate();
            let button = h.widgets[0].clone().downcast::<gtk::Button>().unwrap();
            let bounds = (button.width(), button.height());
            assert!(bounds.0 > 0 && bounds.1 > 0);
            let mut previous = None;
            for (text, spoken) in [
                ("저장 9", None),
                ("저장 10", Some("다른 이름")),
                ("저장 123", None),
            ] {
                h.mount(scene(text, spoken));
                allocate();
                assert_eq!(button.upcast_ref::<gtk::Widget>(), &h.widgets[0]);
                assert_eq!((button.width(), button.height()), bounds);
                assert!(button.has_css_class("text-button"));
                let caption = button.child().unwrap();
                if gtk::check_version(4, 8, 0).is_none() {
                    assert_eq!(caption.type_().name(), "GtkInscription");
                    assert_eq!(caption.property::<String>("text"), text);
                    assert_eq!(caption.property::<f32>("xalign"), 0.5);
                } else {
                    assert_eq!(button.label().as_deref(), Some(text));
                }
                if let Some(last) = previous.replace(caption.clone()) {
                    assert_eq!(last, caption);
                }
                let name = std::ffi::CString::new(spoken.unwrap_or(text)).unwrap();
                let mismatch = unsafe {
                    gtk::ffi::gtk_test_accessible_check_property(
                        button.as_ptr().cast(),
                        gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL,
                        name.as_ptr(),
                    )
                };
                assert!(mismatch.is_null());
            }
            h.mount(scene("첫 줄\n다음 줄", None));
            assert_eq!(button.label().as_deref(), Some("첫 줄\n다음 줄"));
        })
        .unwrap();
        close(id);
    }

    #[test]
    #[ignore = "requires a graphical GTK 4 session"]
    fn accessible_button_name_and_description_follow_changes() {
        gtk::init().unwrap();
        let id = open(
            Box::new(List::default()),
            &glib::MainLoop::new(None, false),
            None,
        );
        let scene = |text: &str, spoken: Option<&str>, tip: &str| {
            let mut ui = Ui::default();
            ui.tooltip(tip, |ui| {
                ui.button(
                    [0, 0, 180, 32],
                    text,
                    Action::message(()).id("row"),
                    Button::Row,
                )
            });
            if let Some(spoken) = spoken {
                ui.label_action("row", spoken);
            }
            ui
        };
        with(id, |host| {
            host.mount(scene("첫 번째", None, "도움말"));
            let button = host.widgets[0].clone().downcast::<gtk::Button>().unwrap();
            let check = |property, expected: &std::ffi::CStr| {
                let mismatch = unsafe {
                    gtk::ffi::gtk_test_accessible_check_property(
                        button.as_ptr().cast(),
                        property,
                        expected.as_ptr(),
                    )
                };
                assert!(mismatch.is_null());
            };
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL, c"첫 번째");
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, c"도움말");
            host.mount(scene("두 번째", None, "도움말"));
            assert_eq!(host.widgets[0], *button.upcast_ref::<gtk::Widget>());
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL, c"두 번째");
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, c"도움말");
            host.mount(scene("두 번째", Some("다른 이름"), "새 도움말"));
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL, c"다른 이름");
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, c"새 도움말");
            host.mount(scene("세 번째", None, "새 도움말"));
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_LABEL, c"세 번째");
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, c"새 도움말");

            let overlay = |tip: &str| {
                let mut ui = Ui::default();
                ui.button(
                    [0, 0, 180, 32],
                    "행",
                    Action::message(()).id("row"),
                    Button::Row,
                );
                ui.tooltip(tip, |ui| ui.text([5, 5, 100, 20], "표시", Style::Body));
                ui
            };
            host.mount(overlay("첫 도움말"));
            check(gtk::ffi::GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, c"첫 도움말");
            host.mount(overlay("둘째 도움말"));
            check(
                gtk::ffi::GTK_ACCESSIBLE_PROPERTY_DESCRIPTION,
                c"둘째 도움말",
            );
        })
        .unwrap();
        close(id);
    }
}
