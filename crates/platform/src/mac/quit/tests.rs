//! The real `terminate:` in a process of its own, which has no Dock icon and
//! never shows its window.
use super::*;
use onbit_core::RedrawHandle;
use std::process::Command;
use std::time::Instant;

const MODE: &str = "ONBIT_TEST_QUIT";
const LIMIT: Duration = Duration::from_millis(600);
const WORK: Duration = Duration::from_millis(200);

/// Asked to quit as soon as its window is ready.
struct Model {
    mode: String,
    started: Instant,
    redraw: Option<RedrawHandle>,
    done: Option<Instant>,
}
impl Model {
    fn say(&self, what: &str) {
        println!("{what} {}", self.started.elapsed().as_millis());
    }
}
impl Application for Model {
    fn title(&self) -> &str {
        "Quit"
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
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        Ui::default()
    }
    fn window_ready(&mut self, redraw: RedrawHandle) {
        self.redraw = Some(redraw.clone());
        if self.mode == "close" {
            self.done = Some(Instant::now());
            redraw.request();
        } else {
            quit();
        }
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        if event == WindowEvent::Closed {
            self.say("closed");
        }
        false
    }
    fn defer_quit(&mut self) -> Option<Duration> {
        self.say("asked");
        let redraw = self.redraw.clone().unwrap();
        match self.mode.as_str() {
            "default" => return None,
            "finish" => {
                self.done = Some(Instant::now() + WORK);
                std::thread::spawn(move || {
                    std::thread::sleep(WORK);
                    redraw.request();
                });
            }
            _ => {}
        }
        // The key repeats while it is held down.
        quit();
        quit();
        Some(LIMIT)
    }
    fn take_window_close_request(&mut self) -> bool {
        self.done.is_some_and(|done| Instant::now() >= done)
    }
}

/// Cmd+Q, put into the event queue of this process only.
fn quit() {
    unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        let key = ns("q");
        let event: Id = msg_send![
            class!(NSEvent),
            keyEventWithType: 10_usize,
            location: NSPoint::new(0., 0.),
            modifierFlags: 1_usize << 20,
            timestamp: 0_f64,
            windowNumber: 0_isize,
            context: null_mut::<Obj>(),
            characters: &*key,
            charactersIgnoringModifiers: &*key,
            isARepeat: false,
            keyCode: 12_u16
        ];
        let _: () = msg_send![app, postEvent: event, atStart: false];
    }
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
    let model = Model {
        mode,
        started: Instant::now(),
        redraw: None,
        done: None,
    };
    WINDOWS.with(|windows| unsafe {
        let app: Id = msg_send![class!(NSApplication), sharedApplication];
        // No Dock icon, no menu bar and no focus.
        let _: bool = msg_send![app, setActivationPolicy: 2_isize];
        standard_menu(app);
        let root = windows.insert();
        windows.scope(root, || run_root(app, Box::new(model), &[], None, None));
    });
    std::process::exit(1);
}

/// What the application of `mode` heard, with the milliseconds since its start.
fn run(mode: &str) -> Vec<(String, u64)> {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .env(MODE, mode)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > end {
            child.kill().unwrap();
            panic!("{mode} did not quit");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{mode}");
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let (what, at) = line.split_once(' ').unwrap();
            (what.to_owned(), at.parse().unwrap())
        })
        .collect()
}

#[test]
fn a_quit_waits_for_the_application_up_to_its_limit() {
    let names = |heard: &[(String, u64)]| -> Vec<String> {
        heard.iter().map(|(what, _)| what.clone()).collect()
    };
    let held = |heard: &[(String, u64)]| Duration::from_millis(heard[1].1 - heard[0].1);

    let heard = run("default");
    assert_eq!(names(&heard), ["asked", "closed"]);
    assert!(held(&heard) < WORK, "{heard:?}");

    let heard = run("finish");
    assert_eq!(names(&heard), ["asked", "closed"]);
    assert!((WORK..LIMIT).contains(&held(&heard)), "{heard:?}");

    let heard = run("stuck");
    assert_eq!(names(&heard), ["asked", "closed"]);
    assert!(held(&heard) >= LIMIT, "{heard:?}");

    // Closing the root window is not a request to quit.
    assert_eq!(names(&run("close")), ["closed"]);
}
