//! Closing a window whose application stays without a tray, and opening it
//! again. Like the tests of `window_tests`, these need a desktop session.
use super::*;
use std::rc::Rc;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    fn gtk_events_pending() -> i32;
    fn gtk_main_iteration() -> i32;
    fn gtk_window_close(window: Ptr);
    fn gtk_window_is_active(window: Ptr) -> i32;
    fn gtk_window_get_size(window: Ptr, width: *mut i32, height: *mut i32);
    fn gtk_window_resize(window: Ptr, width: i32, height: i32);
    fn gtk_window_maximize(window: Ptr);
    fn gtk_window_unmaximize(window: Ptr);
    fn gtk_window_is_maximized(window: Ptr) -> i32;
    fn gtk_window_fullscreen(window: Ptr);
    fn gtk_window_fullscreen_on_monitor(window: Ptr, screen: Ptr, monitor: i32);
    fn gtk_window_unfullscreen(window: Ptr);
    fn gtk_widget_get_visible(widget: Ptr) -> i32;
}

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_screen_get_n_monitors(screen: Ptr) -> i32;
    fn gdk_screen_get_monitor_at_window(screen: Ptr, window: Ptr) -> i32;
    fn gdk_window_get_state(window: Ptr) -> u32;
}

#[derive(Default)]
struct State {
    defer: bool,
    hide: Option<bool>,
    activate: bool,
    token: Option<String>,
    quit: bool,
    closes: usize,
    hidden: usize,
    mode: WindowMode,
    changes: usize,
    request_mode: Option<WindowMode>,
    redraw: Option<onbit_core::RedrawHandle>,
}

struct Model(Rc<RefCell<State>>);

impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn window_ready(&mut self, redraw: onbit_core::RedrawHandle) {
        self.0.borrow_mut().redraw = Some(redraw);
    }
    fn tray_config(&self) -> Option<TrayConfig> {
        Some(TrayConfig::new("Open", "Quit"))
    }
    fn defer_window_close(&self) -> bool {
        self.0.borrow().defer
    }
    fn window_close_requested(&mut self) {
        let mut state = self.0.borrow_mut();
        state.closes += 1;
        state.hide = Some(false);
    }
    fn window_content_bounds_changed(&mut self, _: Option<[i32; 4]>, visible: bool) {
        if !visible {
            self.0.borrow_mut().hidden += 1;
        }
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        if matches!(
            event,
            WindowEvent::ModeChanged(_) | WindowEvent::Resized { .. }
        ) {
            self.0.borrow_mut().changes += 1;
        }
        if let WindowEvent::ModeChanged(mode) = event {
            self.0.borrow_mut().mode = mode;
        }
        false
    }
    fn take_window_mode_request(&mut self) -> Option<WindowMode> {
        self.0.borrow_mut().request_mode.take()
    }
    fn take_window_visibility_request(&mut self) -> Option<bool> {
        self.0.borrow_mut().hide.take()
    }
    fn take_window_close_request(&mut self) -> bool {
        self.0.borrow().quit
    }
    fn take_activation_request(&mut self) -> bool {
        std::mem::take(&mut self.0.borrow_mut().activate)
    }
    fn take_activation_token(&mut self) -> Option<String> {
        self.0.borrow_mut().token.take()
    }
    fn title(&self) -> &str {
        "Onbit close test"
    }
    fn size(&self) -> (i32, i32) {
        (320, 200)
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        Ui::default()
    }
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

fn exists(window: Ptr) -> bool {
    WINDOWS.with(|windows| windows.id_for_native(window as usize).is_some())
}

unsafe fn open(defer: bool) -> (Ptr, Rc<RefCell<State>>) {
    assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
    let state = Rc::new(RefCell::new(State {
        defer,
        ..State::default()
    }));
    let window = insert_window(Box::new(Model(state.clone())), true);
    pump(500);
    assert_ne!(gtk_widget_get_visible(window), 0);
    (window, state)
}

fn request(state: &Rc<RefCell<State>>, change: impl FnOnce(&mut State)) {
    change(&mut state.borrow_mut());
    let redraw = state.borrow().redraw.clone();
    redraw.expect("open window").request();
}

#[test]
#[ignore = "needs a Wayland compositor with minimization"]
fn wayland_activation_restores_without_hiding_or_closing_the_window() {
    gtk_test(|| unsafe {
        let (window, state) = open(true);
        assert!(chrome::is_wayland());
        gtk_window_resize(window, 900, 500);
        pump(400);
        let size = || {
            let (mut w, mut h) = (0, 0);
            gtk_window_get_size(window, &mut w, &mut h);
            (w, h)
        };
        assert_eq!(size(), (900, 500));
        let screen = gtk_widget_get_screen(window);
        let monitor =
            || gdk_screen_get_monitor_at_window(screen, pointer::gtk_widget_get_window(window));
        for (maximized, fullscreen) in [(false, false), (false, true), (false, true), (true, false)]
        {
            if maximized {
                gtk_window_maximize(window);
            }
            if fullscreen && gdk_screen_get_n_monitors(screen) > 1 {
                gtk_window_fullscreen_on_monitor(window, screen, 1);
            } else if fullscreen {
                gtk_window_fullscreen(window);
            }
            pump(500);
            let before = size();
            let original_monitor = monitor();
            assert_ne!(gtk_window_is_active(window), 0);
            screen_gaps::minimize(window);
            pump(500);
            assert_eq!(gtk_window_is_active(window), 0);
            let hidden = state.borrow().hidden;
            let changes = state.borrow().changes;
            if maximized || fullscreen {
                request(&state, |s| s.activate = true);
            } else {
                events::activate_window(window); // Tray Open
            }
            pump(600);
            assert_ne!(gtk_window_is_active(window), 0);
            assert_eq!(size(), before);
            assert_eq!(gtk_window_is_maximized(window) != 0, maximized);
            assert_eq!(state.borrow().mode == WindowMode::Fullscreen, fullscreen);
            assert_eq!(state.borrow().hidden, hidden);
            if fullscreen {
                assert_eq!(state.borrow().changes, changes);
                assert_eq!(monitor(), original_monitor);
                assert!(!fullscreen::pending());
            }
            assert_eq!(state.borrow().closes, 0);
            if maximized {
                gtk_window_unmaximize(window);
            }
            if fullscreen {
                gtk_window_unfullscreen(window);
            }
            pump(400);
            assert_eq!(size(), (900, 500));
        }
        let hidden = state.borrow().hidden;
        gtk_window_close(window);
        pump(300);
        assert_eq!(state.borrow().closes, 1);
        assert_eq!(state.borrow().hidden, hidden + 1);
        request(&state, |s| s.quit = true);
        pump(200);
    });
}

#[test]
#[ignore = "needs a Wayland compositor with minimization"]
fn wayland_fullscreen_restore_stops_on_exit_hide_or_close() {
    gtk_test(|| unsafe {
        let (window, state) = open(true);
        assert!(chrome::is_wayland());
        let fullscreen =
            || gdk_window_get_state(pointer::gtk_widget_get_window(window)) & (1 << 4) != 0;
        let remap = || {
            gtk_window_fullscreen(window);
            pump(400);
            assert!(fullscreen());
            screen_gaps::minimize(window);
            pump(400);
            events::activate_window(window);
            assert!(fullscreen::pending());
        };

        remap();
        fullscreen::withhold_frames(window);
        pump(500);
        assert!(fullscreen() && !fullscreen::pending());
        gtk_window_unfullscreen(window);
        pump(350);

        remap();
        request(&state, |s| s.request_mode = Some(WindowMode::Windowed));
        pump(500);
        assert!(!fullscreen() && !fullscreen::pending());
        assert_eq!(state.borrow().mode, WindowMode::Windowed);

        remap();
        events::leave_fullscreen(window); // Standard fullscreen menu command
        pump(500);
        assert!(!fullscreen() && !fullscreen::pending());

        remap();
        request(&state, |s| s.hide = Some(false));
        pump(500);
        assert_eq!(gtk_widget_get_visible(window), 0);
        assert!(!fullscreen::pending());
        request(&state, |s| s.activate = true);
        pump(400);
        assert!(!fullscreen());

        remap();
        gtk_window_close(window);
        pump(500);
        assert_eq!(state.borrow().closes, 1);
        assert_eq!(gtk_widget_get_visible(window), 0);
        assert!(!fullscreen::pending());
        request(&state, |s| s.quit = true);
        pump(200);
    });
}

#[test]
#[ignore = "shows a window"]
fn a_deferred_close_hides_the_window_without_a_tray_until_it_is_activated() {
    gtk_test(|| unsafe {
        let (window, state) = open(true);
        for (round, token) in [None, Some("onbit-token_TIME1")].into_iter().enumerate() {
            gtk_window_close(window);
            pump(500);
            assert_eq!(state.borrow().closes, round + 1);
            assert!(exists(window));
            assert_eq!(gtk_widget_get_visible(window), 0);
            request(&state, |state| {
                state.activate = true;
                state.token = token.map(str::to_owned);
            });
            pump(500);
            assert_ne!(gtk_widget_get_visible(window), 0, "round {round}");
            assert_eq!(state.borrow().token, None);
        }
        // Behind other windows, but not hidden.
        request(&state, |state| {
            state.activate = true;
            state.token = Some("onbit-second_TIME2".into());
        });
        pump(300);
        gtk_window_close(window);
        pump(300);
        request(&state, |state| state.quit = true);
        pump(300);
        assert!(!exists(window), "quits while hidden");
    });
}

#[test]
#[ignore = "shows a window"]
fn a_close_without_a_tray_still_ends_an_application_that_does_not_ask_to_stay() {
    gtk_test(|| unsafe {
        let (window, state) = open(false);
        gtk_window_close(window);
        pump(500);
        assert_eq!(state.borrow().closes, 0);
        assert!(!exists(window));
    });
}
