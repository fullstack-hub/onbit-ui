//! A key typed during a composition. The input context and the event are stand-ins,
//! the text input client is the real one.
use super::*;
use std::cell::Cell;
use std::rc::Rc;

/// What the input method does with the key it is given.
#[derive(Clone, Copy)]
struct Reply {
    commit: bool,
    commands: usize,
    handled: bool,
}

#[derive(Clone, Copy)]
struct Stroke {
    kind: usize,
    code: u16,
    flags: usize,
}

thread_local! {
    static REPLY: Cell<Reply> = const { Cell::new(Reply { commit: false, commands: 0, handled: false }) };
    static STROKE: Cell<Stroke> = const { Cell::new(Stroke { kind: 10, code: 0, flags: 0 }) };
    static CLIENT: Cell<Id> = const { Cell::new(null_mut()) };
    static OFFERED: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn handle_event(_: Id, _: Sel, _: Id) -> Bool {
    OFFERED.set(OFFERED.get() + 1);
    let (reply, client) = (REPLY.get(), CLIENT.get());
    unsafe {
        if reply.commit {
            let range = NSRange::new(isize::MAX as usize, 0);
            let value = ns("한");
            let _: () = msg_send![client, insertText: &*value, replacementRange: range];
        }
        for _ in 0..reply.commands {
            let _: () = msg_send![client, doCommandBySelector: sel!(insertNewline:)];
        }
    }
    Bool::new(reply.handled)
}
extern "C" fn kind(_: Id, _: Sel) -> usize {
    STROKE.get().kind
}
extern "C" fn flags(_: Id, _: Sel) -> usize {
    STROKE.get().flags
}
extern "C" fn code(_: Id, _: Sel) -> u16 {
    STROKE.get().code
}
extern "C" fn repeat(_: Id, _: Sel) -> Bool {
    Bool::NO
}
extern "C" fn responder(_: Id, _: Sel) -> Id {
    null_mut()
}

fn classes() -> [&'static AnyClass; 3] {
    static CLASSES: OnceLock<[&AnyClass; 3]> = OnceLock::new();
    *CLASSES.get_or_init(|| unsafe {
        let mut context = ClassBuilder::new(c"OnbitTestInputContext", class!(NSObject)).unwrap();
        context.add_method(
            sel!(handleEvent:),
            handle_event as extern "C" fn(Id, Sel, Id) -> Bool,
        );
        let mut event = ClassBuilder::new(c"OnbitTestKeyEvent", class!(NSObject)).unwrap();
        event.add_method(sel!(type), kind as extern "C" fn(Id, Sel) -> usize);
        event.add_method(
            sel!(modifierFlags),
            flags as extern "C" fn(Id, Sel) -> usize,
        );
        event.add_method(sel!(keyCode), code as extern "C" fn(Id, Sel) -> u16);
        event.add_method(sel!(isARepeat), repeat as extern "C" fn(Id, Sel) -> Bool);
        let mut window = ClassBuilder::new(c"OnbitTestKeyWindow", class!(NSObject)).unwrap();
        window.add_method(
            sel!(firstResponder),
            responder as extern "C" fn(Id, Sel) -> Id,
        );
        [context.register(), event.register(), window.register()]
    })
}

#[derive(Default)]
struct Log {
    events: RefCell<Vec<WindowEvent>>,
    takes_keys: Cell<bool>,
}
struct Model(Rc<Log>);
impl Application for Model {
    fn title(&self) -> &str {
        "Keys"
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
        Ui::default()
    }
    fn observes_window_events(&self) -> bool {
        true
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        self.0.events.borrow_mut().push(event);
        self.0.takes_keys.get()
    }
}

/// Press a key, or release it, and return whether AppKit is kept from it.
struct Keys<'a> {
    log: &'a Log,
    window: Id,
    event: Id,
}
impl Keys<'_> {
    fn send(&self, stroke: Stroke, marked: &str, reply: Reply) -> (bool, Vec<WindowEvent>) {
        mark(marked, NSRange::new(0, 0));
        self.log.events.borrow_mut().clear();
        OFFERED.set(0);
        STROKE.set(stroke);
        REPLY.set(reply);
        let consumed = unsafe { input(self.window, self.event) };
        (consumed, self.log.events.take())
    }
}

fn with_keys(test: impl FnOnce(&Keys)) {
    let log = Rc::new(Log::default());
    super::super::scroll::tests::with_app(Box::new(Model(log.clone())), |_| unsafe {
        let [context, event, window] = classes();
        let context: Retained<Obj> = msg_send![context, new];
        let event: Retained<Obj> = msg_send![event, new];
        let window: Retained<Obj> = msg_send![window, new];
        let client: Retained<Obj> = msg_send![ime_client_class(), new];
        let ivar = ime_client_class().instance_variable(IME_WINDOW).unwrap();
        *ivar.load_ptr::<usize>(&client) = WINDOWS.with(Windows::current).0;
        CLIENT.set(Retained::as_ptr(&client).cast_mut());
        INPUT.with(|input| {
            *input.borrow_mut() = Some(Input {
                context,
                _client: client,
                marked_length: 0,
                marked: String::new(),
                size: None,
                held_modifiers: HashSet::new(),
                command_key: None,
                text: Default::default(),
            })
        });
        test(&Keys {
            log: &log,
            window: Retained::as_ptr(&window).cast_mut(),
            event: Retained::as_ptr(&event).cast_mut(),
        });
        INPUT.with(|input| input.borrow_mut().take());
    });
}

const ENTER: u16 = 36;
const TAB: u16 = 48;
const LEFT: u16 = 123;
const C: u16 = 8;
const CONTROL: usize = 1 << 18;
const COMMAND: usize = 1 << 20;

fn down(code: u16) -> Stroke {
    Stroke {
        kind: 10,
        code,
        flags: 0,
    }
}
fn reply(commit: bool, commands: usize, handled: bool) -> Reply {
    Reply {
        commit,
        commands,
        handled,
    }
}
fn key(stroke: Stroke) -> WindowEvent {
    WindowEvent::Key {
        code: crate::physical_key::appkit(stroke.code),
        pressed: stroke.kind == 10,
        repeat: false,
        modifiers: Modifiers {
            control: stroke.flags & CONTROL != 0,
            meta: stroke.flags & COMMAND != 0,
            ..Default::default()
        },
    }
}
fn committed_then(stroke: Stroke) -> Vec<WindowEvent> {
    vec![
        WindowEvent::ImePreedit(String::new()),
        WindowEvent::ImeCommit("한".into()),
        key(stroke),
    ]
}

#[test]
fn a_key_the_input_method_returns_follows_the_committed_text_once() {
    with_keys(|keys| {
        for code in [ENTER, TAB, LEFT] {
            // Twice the command still means one key.
            for commands in [1, 2] {
                let (consumed, events) = keys.send(down(code), "하", reply(true, commands, true));
                assert_eq!(events, committed_then(down(code)), "{code}");
                assert!(consumed);
                assert_eq!(OFFERED.get(), 1);
            }
        }
    });
}

#[test]
fn a_key_the_input_method_leaves_goes_to_the_application_after_it() {
    with_keys(|keys| {
        for flags in [0, CONTROL, COMMAND] {
            let stroke = Stroke { flags, ..down(C) };
            let (consumed, events) = keys.send(stroke, "하", reply(true, 0, false));
            assert_eq!(events, committed_then(stroke), "{flags}");
            assert!(!consumed, "AppKit still gets a key nobody used");
            assert_eq!(OFFERED.get(), 1);
        }
    });
}

#[test]
fn a_key_the_input_method_uses_stays_with_it() {
    with_keys(|keys| {
        // Enter that only picks a Japanese or Chinese candidate.
        for commit in [false, true] {
            let (consumed, events) = keys.send(down(ENTER), "に", reply(commit, 0, true));
            assert!(consumed);
            assert!(!events.iter().any(|e| matches!(e, WindowEvent::Key { .. })));
        }
    });
}

#[test]
fn a_returned_command_shortcut_is_left_to_the_system_unless_taken() {
    with_keys(|keys| {
        let stroke = Stroke {
            flags: COMMAND,
            ..down(C)
        };
        let (consumed, events) = keys.send(stroke, "하", reply(true, 1, true));
        assert_eq!(events, committed_then(stroke));
        assert!(!consumed);
        keys.log.takes_keys.set(true);
        assert!(keys.send(stroke, "하", reply(true, 1, true)).0);
    });
}

#[test]
fn without_a_composition_the_application_gets_the_key_first_and_once() {
    with_keys(|keys| {
        let (consumed, events) = keys.send(down(ENTER), "", reply(false, 1, true));
        assert_eq!(events, [key(down(ENTER))]);
        assert!(consumed);
        assert_eq!(OFFERED.get(), 1);
        keys.log.takes_keys.set(true);
        let (consumed, events) = keys.send(down(ENTER), "", reply(false, 1, true));
        assert_eq!(events, [key(down(ENTER))]);
        assert!(consumed);
        assert_eq!(OFFERED.get(), 0, "a key the application used");
    });
}

#[test]
fn a_release_during_a_composition_goes_to_the_application_only() {
    with_keys(|keys| {
        let up = Stroke {
            kind: 11,
            ..down(ENTER)
        };
        let (consumed, events) = keys.send(up, "하", reply(true, 1, true));
        assert_eq!(events, [key(up)]);
        assert!(!consumed);
        assert_eq!(OFFERED.get(), 0);
    });
}
