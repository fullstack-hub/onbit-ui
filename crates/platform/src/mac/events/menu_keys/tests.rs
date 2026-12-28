//! Real key events through `NSApplication` in a process of its own, which has
//! no Dock icon and never shows its window.
use super::*;
use onbit_core::RedrawHandle;
use std::process::Command;
use std::time::Duration;

const MODE: &str = "ONBIT_TEST_MENU_KEYS";
const COMMAND: usize = 1 << 20;

/// Sends itself Command+Q, Command+C and the end of both.
struct Model {
    mode: String,
    sent: bool,
}
impl Application for Model {
    fn title(&self) -> &str {
        "Keys"
    }
    fn size(&self) -> (i32, i32) {
        (400, 300)
    }
    fn initially_visible(&self) -> bool {
        false
    }
    fn observes_window_events(&self) -> bool {
        true
    }
    fn takes_keys_before_menus(&self) -> bool {
        self.mode != "default"
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        Ui::default()
    }
    fn window_ready(&mut self, redraw: RedrawHandle) {
        redraw.request();
    }
    fn take_window_close_request(&mut self) -> bool {
        if !std::mem::replace(&mut self.sent, true) {
            unsafe {
                // The window has the keyboard inside this process only, and
                // stays hidden.
                let app: Id = msg_send![class!(NSApplication), sharedApplication];
                let windows: Id = msg_send![app, windows];
                let window: Id = msg_send![windows, firstObject];
                let _: () = msg_send![app, _setKeyWindow: window];
                if self.mode == "flags" {
                    const CONTROL: usize = 1 << 18;
                    // A modifier-only notification can have no physical key.
                    for (modifier, code, letter) in [(0, 8, "c"), (59, 9, "v"), (62, 11, "b")] {
                        post(window, 12, modifier, "", CONTROL);
                        post(window, 10, code, letter, CONTROL);
                        post(window, 11, code, letter, CONTROL);
                        post(window, 12, modifier, "", 0);
                    }
                    // Zero is still a real A for key down and up.
                    post(window, 10, 0, "a", 0);
                    post(window, 11, 0, "a", 0);
                    post(window, 10, 53, "\u{1b}", 0);
                    return false;
                }
                post(window, 12, 55, "", COMMAND);
                post(window, 10, 40, "k", COMMAND);
                post(window, 11, 40, "k", COMMAND);
                post(window, 10, 12, "q", COMMAND);
                post(window, 11, 12, "q", COMMAND);
                post(window, 12, 55, "", 0);
                // Ends a run that the shortcut did not end.
                post(window, 10, 53, "\u{1b}", 0);
            }
        }
        false
    }
    fn defer_quit(&mut self) -> Option<Duration> {
        println!("quit");
        None
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        let WindowEvent::Key { code, pressed, .. } = event else {
            return false;
        };
        println!("{code} {}", if pressed { "down" } else { "up" });
        if code == "Escape" {
            std::process::exit(0);
        }
        matches!(self.mode.as_str(), "take" | "flags")
    }
}

/// Put a key into the event queue of this process only.
unsafe fn post(window: Id, kind: usize, code: u16, text: &str, flags: usize) {
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    let text = ns(text);
    let number: isize = msg_send![window, windowNumber];
    let event: Id = msg_send![
        class!(NSEvent),
        keyEventWithType: kind,
        location: NSPoint::new(0., 0.),
        modifierFlags: flags,
        timestamp: f64::from(code),
        windowNumber: number,
        context: null_mut::<Obj>(),
        characters: &*text,
        charactersIgnoringModifiers: &*text,
        isARepeat: false,
        keyCode: code
    ];
    let _: () = msg_send![app, postEvent: event, atStart: false];
}

/// AppKit passes over a hidden window when it looks for a shortcut.
extern "C" fn eligible(_: Id, _: Sel) -> Bool {
    Bool::YES
}

// AppKit needs the main thread, which never runs a test. A process with `MODE`
// becomes the application before the test harness starts.
#[used]
#[unsafe(link_section = "__DATA,__mod_init_func")]
static APPLICATION: extern "C" fn() = application;

extern "C" fn application() {
    let Ok(mode) = std::env::var(MODE) else {
        return;
    };
    let model = Model { mode, sent: false };
    WINDOWS.with(|windows| unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        // No Dock icon, no menu bar and no focus.
        let _: bool = msg_send![app, setActivationPolicy: 2_isize];
        let name = sel!(_containedMenusAreEligibleForKeyEquivalents);
        assert!(class!(NSWindow).instance_method(name).is_some());
        let added = objc2::ffi::class_addMethod(
            std::ptr::from_ref(pointer::window_class(false)).cast_mut(),
            name,
            std::mem::transmute::<extern "C" fn(Id, Sel) -> Bool, objc2::runtime::Imp>(eligible),
            c"B@:".as_ptr(),
        );
        assert!(added.as_bool());
        standard_menu(app);
        let root = windows.insert();
        windows.scope(root, || run_root(app, Box::new(model), &[], None, None));
    });
    std::process::exit(1);
}

fn run(mode: &str) -> Vec<String> {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .env(MODE, mode)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > end {
            child.kill().unwrap();
            panic!("{mode} did not end");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{mode}");
    let text = String::from_utf8(output.stdout).unwrap();
    text.lines().map(str::to_owned).collect()
}

#[test]
fn a_shortcut_reaches_the_window_before_the_menu_only_when_asked() {
    // The Quit menu item keeps its shortcut.
    assert_eq!(run("default"), ["MetaLeft down", "KeyK down", "quit"]);
    // What the window does not use still goes to the menu, and is heard once.
    assert_eq!(
        run("offer"),
        ["MetaLeft down", "KeyK down", "KeyQ down", "quit"]
    );
    // AppKit never reported the releases.
    assert_eq!(
        run("take"),
        [
            "MetaLeft down",
            "KeyK down",
            "KeyQ down",
            "KeyK up",
            "KeyQ up",
            "MetaLeft up",
            "Escape down"
        ]
    );
}

#[test]
fn a_modifier_notification_without_a_key_is_not_a_letter() {
    assert_eq!(
        run("flags"),
        [
            "KeyC down",
            "KeyC up",
            "ControlLeft down",
            "KeyV down",
            "KeyV up",
            "ControlLeft up",
            "ControlRight down",
            "KeyB down",
            "KeyB up",
            "ControlRight up",
            "KeyA down",
            "KeyA up",
            "Escape down"
        ]
    );
}
