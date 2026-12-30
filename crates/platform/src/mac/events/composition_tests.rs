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
    static PINCH: Cell<f64> = const { Cell::new(0.) };
    static STROKE: Cell<Stroke> = const { Cell::new(Stroke { kind: 10, code: 0, flags: 0 }) };
    static CLIENT: Cell<Id> = const { Cell::new(null_mut()) };
    static OFFERED: Cell<usize> = const { Cell::new(0) };
    static CONTEXT_CALLS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static EDITOR: Cell<Id> = const { Cell::new(null_mut()) };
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
extern "C" fn discard_marked(_: Id, _: Sel) {
    CONTEXT_CALLS.with_borrow_mut(|calls| calls.push("discard"));
}
extern "C" fn activate(_: Id, _: Sel) {
    CONTEXT_CALLS.with_borrow_mut(|calls| calls.push("activate"));
}
extern "C" fn deactivate(_: Id, _: Sel) {
    CONTEXT_CALLS.with_borrow_mut(|calls| calls.push("deactivate"));
}
extern "C" fn kind(_: Id, _: Sel) -> usize {
    STROKE.get().kind
}
extern "C" fn flags(_: Id, _: Sel) -> usize {
    STROKE.get().flags
}
extern "C" fn magnification(_: Id, _: Sel) -> f64 {
    PINCH.get()
}
extern "C" fn location(_: Id, _: Sel) -> NSPoint {
    NSPoint::new(95., 120.)
}
extern "C" fn content(_: Id, _: Sel) -> Id {
    HOST.with(|slot| slot.borrow().as_ref().unwrap().container)
}
extern "C" fn code(_: Id, _: Sel) -> u16 {
    STROKE.get().code
}
extern "C" fn repeat(_: Id, _: Sel) -> Bool {
    Bool::NO
}
extern "C" fn responder(_: Id, _: Sel) -> Id {
    EDITOR.get()
}
/// A stand-in for a field editor answers as a text view does.
extern "C" fn text_view(_: Id, _: Sel, _: &AnyClass) -> Bool {
    Bool::YES
}

fn classes() -> [&'static AnyClass; 4] {
    static CLASSES: OnceLock<[&AnyClass; 4]> = OnceLock::new();
    *CLASSES.get_or_init(|| unsafe {
        let mut context = ClassBuilder::new(c"OnbitTestInputContext", class!(NSObject)).unwrap();
        context.add_method(
            sel!(handleEvent:),
            handle_event as extern "C" fn(Id, Sel, Id) -> Bool,
        );
        context.add_method(
            sel!(discardMarkedText),
            discard_marked as extern "C" fn(Id, Sel),
        );
        context.add_method(sel!(activate), activate as extern "C" fn(Id, Sel));
        context.add_method(sel!(deactivate), deactivate as extern "C" fn(Id, Sel));
        let mut event = ClassBuilder::new(c"OnbitTestKeyEvent", class!(NSObject)).unwrap();
        event.add_method(sel!(type), kind as extern "C" fn(Id, Sel) -> usize);
        event.add_method(
            sel!(modifierFlags),
            flags as extern "C" fn(Id, Sel) -> usize,
        );
        event.add_method(
            sel!(magnification),
            magnification as extern "C" fn(Id, Sel) -> f64,
        );
        event.add_method(
            sel!(locationInWindow),
            location as extern "C" fn(Id, Sel) -> NSPoint,
        );
        event.add_method(sel!(keyCode), code as extern "C" fn(Id, Sel) -> u16);
        event.add_method(sel!(isARepeat), repeat as extern "C" fn(Id, Sel) -> Bool);
        let mut window = ClassBuilder::new(c"OnbitTestKeyWindow", class!(NSObject)).unwrap();
        window.add_method(sel!(contentView), content as extern "C" fn(Id, Sel) -> Id);
        window.add_method(
            sel!(firstResponder),
            responder as extern "C" fn(Id, Sel) -> Id,
        );
        let mut editor = ClassBuilder::new(c"OnbitTestFieldEditor", class!(NSObject)).unwrap();
        editor.add_method(
            sel!(isKindOfClass:),
            text_view as extern "C" fn(Id, Sel, &'static AnyClass) -> Bool,
        );
        [
            context.register(),
            event.register(),
            window.register(),
            editor.register(),
        ]
    })
}

#[derive(Default)]
struct Log {
    events: RefCell<Vec<WindowEvent>>,
    takes_keys: Cell<bool>,
    picker_open: Cell<Option<bool>>,
    focus: Cell<Option<FocusRequest>>,
    pinches: RefCell<Vec<[f64; 3]>>,
    takes_pinch: Cell<bool>,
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
    fn dispatch(&mut self, action: &Action) {
        if action.key() == "period:pick:w" {
            self.0.picker_open.set(Some(false));
            self.0.focus.set(Some(FocusRequest::window()));
        }
    }
    fn take_focus_request(&mut self) -> Option<FocusRequest> {
        self.0.focus.take()
    }
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        if let Some(open) = self.0.picker_open.get() {
            ui.select(
                [0, 0, 180, 32],
                "Weekly",
                open,
                "period",
                &[("w", "Weekly")],
            );
        }
        ui
    }
    fn observes_window_events(&self) -> bool {
        true
    }
    fn magnify(&mut self, x: f64, y: f64, change: f64) -> bool {
        self.0.pinches.borrow_mut().push([x, y, change]);
        self.0.takes_pinch.get()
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
    /// Render a view with or without raw keys.
    raw: &'a dyn Fn(bool),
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
    super::super::scroll::tests::with_app(Box::new(Model(log.clone())), |run| unsafe {
        let [context, event, window, _] = classes();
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
                window_press: Default::default(),
                command_key: None,
                menu_keys: Default::default(),
                text: Default::default(),
            })
        });
        CONTEXT_CALLS.take();
        test(&Keys {
            log: &log,
            window: Retained::as_ptr(&window).cast_mut(),
            event: Retained::as_ptr(&event).cast_mut(),
            raw: &|raw| run(&mut |host| host.ui.raw_keyboard = raw),
        });
        INPUT.with(|input| input.borrow_mut().take());
    });
}

const ENTER: u16 = 36;
const TAB: u16 = 48;
const LEFT: u16 = 123;
const C: u16 = 8;
const SHIFT: usize = 1 << 17;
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
            shift: stroke.flags & SHIFT != 0,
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
fn tab_from_the_window_stays_from_the_input_method() {
    with_keys(|keys| {
        for flags in [0, SHIFT] {
            let stroke = Stroke { flags, ..down(TAB) };
            // The input method would answer it as `insertTab:`.
            let (consumed, events) = keys.send(stroke, "", reply(false, 1, true));
            assert_eq!(events, [key(stroke)], "{flags}");
            assert!(!consumed, "the window moves the keyboard");
            assert_eq!(OFFERED.get(), 0);
        }
        // Other chords with Tab are no navigation.
        let chord = Stroke {
            flags: CONTROL,
            ..down(TAB)
        };
        assert!(keys.send(chord, "", reply(false, 1, true)).0);
        assert_eq!(OFFERED.get(), 1);
        // A screen that uses Tab itself keeps it.
        keys.log.takes_keys.set(true);
        assert!(keys.send(down(TAB), "", reply(false, 1, true)).0);
        assert_eq!(OFFERED.get(), 0);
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

#[test]
fn raw_keys_are_never_offered_to_the_input_method() {
    with_keys(|keys| {
        (keys.raw)(true);
        for (flags, kept) in [(0, true), (CONTROL, true), (COMMAND, false)] {
            let stroke = Stroke { flags, ..down(C) };
            let (consumed, events) = keys.send(stroke, "", reply(true, 1, true));
            assert_eq!(events, [key(stroke)], "{flags}");
            assert_eq!(consumed, kept, "{flags}");
            assert_eq!(OFFERED.get(), 0);
        }
        let up = Stroke {
            kind: 11,
            ..down(C)
        };
        assert_eq!(keys.send(up, "", reply(true, 1, true)).1, [key(up)]);
    });
}

#[test]
fn starting_raw_keys_drops_the_composition_and_stopping_restores_it() {
    with_keys(|keys| {
        mark("하", NSRange::new(0, 0));
        (keys.raw)(true);
        keys.log.events.borrow_mut().clear();
        OFFERED.set(0);
        STROKE.set(down(ENTER));
        assert!(unsafe { input(keys.window, keys.event) });
        assert_eq!(
            keys.log.events.take(),
            [WindowEvent::ImePreedit(String::new()), key(down(ENTER))]
        );
        assert_eq!(OFFERED.get(), 0);
        assert_eq!(CONTEXT_CALLS.take(), ["discard", "deactivate", "activate"]);
        // Whatever the input method still sends is dropped.
        unsafe {
            let client = CLIENT.get();
            let range = NSRange::new(isize::MAX as usize, 0);
            let value = ns("한");
            let _: () = msg_send![client, insertText: &*value, replacementRange: range];
            let _: () = msg_send![client, setMarkedText: &*value, selectedRange: NSRange::new(0, 0), replacementRange: range];
        }
        assert_eq!(keys.log.events.take(), []);
        (keys.raw)(false);
        // As the callback of the render does.
        sync_raw_keyboard();
        let (consumed, events) = keys.send(down(ENTER), "하", reply(true, 1, true));
        assert_eq!(events, committed_then(down(ENTER)));
        assert!(consumed);
        assert_eq!(OFFERED.get(), 1);
    });
}

#[test]
fn window_focus_after_a_choice_commits_marked_text_and_restores_typing() {
    with_keys(|keys| unsafe {
        keys.log.picker_open.set(Some(true));
        mark("온", NSRange::new(1, 0));
        keys.log.events.borrow_mut().clear();
        let window = HOST.with(|slot| {
            let mut slot = slot.borrow_mut();
            let host = slot.as_mut().unwrap();
            host.render();
            host.dispatch_action(&Action::none().id("period:pick:w"));
            let trigger = host.ui.choice_focus("period:toggle").unwrap();
            let first: Id = msg_send![host.window, firstResponder];
            assert_eq!(first, host.views[trigger]);
            host.window
        });

        // Run the queued request after the menu has restored its trigger.
        focus::apply();
        let first: Id = msg_send![window, firstResponder];
        assert!(first.is_null());
        assert_eq!(
            keys.log.events.take(),
            [
                WindowEvent::ImePreedit(String::new()),
                WindowEvent::ImeCommit("온".into())
            ]
        );
        STROKE.set(down(C));
        REPLY.set(reply(true, 0, true));
        assert!(input(window, keys.event));
        assert_eq!(
            keys.log.events.take(),
            [key(down(C)), WindowEvent::ImeCommit("한".into())]
        );
    });
}

#[test]
fn a_field_editor_keeps_its_keys_beside_raw_keys() {
    with_keys(|keys| unsafe {
        (keys.raw)(true);
        let editor: Retained<Obj> = msg_send![classes()[3], new];
        EDITOR.set(Retained::as_ptr(&editor).cast_mut());
        let (consumed, events) = keys.send(down(C), "", reply(false, 0, true));
        assert!(!consumed, "the field gets the key, and its input method");
        assert_eq!(events, []);
        assert_eq!(OFFERED.get(), 0);
        EDITOR.set(null_mut());
        assert_eq!(
            keys.send(down(C), "", reply(false, 0, true)).1,
            [key(down(C))]
        );
    });
}

#[test]
fn appkit_magnification_offers_the_point_and_delta_without_synthesizing_keys() {
    with_keys(|keys| {
        let pinch = |change| {
            STROKE.set(Stroke {
                kind: 30,
                code: 0,
                flags: 0,
            });
            PINCH.set(change);
            unsafe { input(keys.window, keys.event) }
        };
        assert!(!pinch(0.125));
        keys.log.takes_pinch.set(true);
        assert!(pinch(-0.25));
        for delta in [0., f64::NAN, f64::INFINITY] {
            assert!(!pinch(delta));
        }
        assert_eq!(
            keys.log.pinches.take(),
            [[95., 180., 0.125], [95., 180., -0.25]]
        );
        assert!(keys.log.events.borrow().is_empty());
    });
}

#[test]
fn window_press_stays_with_the_appkit_window_until_the_left_release() {
    with_keys(|_| {
        assert!(!window_press(1, false));
        assert!(!window_press(6, true));
        assert!(window_press(1, true));
        assert!(!window_press(10, false)); // keyboard
        assert!(!window_press(3, false)); // right button
        assert!(window_press(6, false));
        assert!(window_press(2, false));
        assert!(!window_press(6, false));
        assert!(!window_press(2, true));
    });
}

#[test]
fn text_committed_by_a_focus_request_leaves_the_input_method_on() {
    with_keys(|keys| {
        mark("하", NSRange::new(0, 0));
        keys.log.events.borrow_mut().clear();
        unsafe { commit_marked() };
        assert_eq!(
            keys.log.events.take(),
            [
                WindowEvent::ImePreedit(String::new()),
                WindowEvent::ImeCommit("하".into()),
            ]
        );
        assert_eq!(CONTEXT_CALLS.take(), ["discard", "deactivate", "activate"]);
        // A second request has no marked text to commit.
        unsafe { commit_marked() };
        assert!(CONTEXT_CALLS.take().is_empty());
        assert!(keys.log.events.take().is_empty());
    });
}
