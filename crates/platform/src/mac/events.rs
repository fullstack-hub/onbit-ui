use super::*;
use crate::content::{self, Area, report_area};
use crate::wake::{WakeQueue, deliver_redraw};
use objc2::runtime::{AnyProtocol, Bool};
use objc2_foundation::NSRange;
use std::{cell::BorrowMutError, collections::HashSet, ffi::c_void, sync::OnceLock};

#[cfg(test)]
mod composition_tests;
mod late_keys;
mod menu_keys;
mod text_input;

pub(super) use menu_keys::{before_menus, first_offer};

/// Report a moved caret after work that ran outside this module.
pub(super) fn sync_text_input() {
    text_input::sync();
}

const INPUT: Field<RefCell<Option<Input>>> = Field::new(|state| &state.input);
const WAKE: Field<WakeQueue> = Field::new(|state| &state.wake);

pub(super) struct Input {
    context: Retained<Obj>,
    _client: Retained<Obj>,
    marked_length: usize,
    marked: String,
    size: Option<(i32, i32, f64)>,
    held_modifiers: HashSet<u16>,
    window_press: crate::window_press::Capture,
    command_key: Option<CommandKey>,
    menu_keys: menu_keys::State,
    text: text_input::State,
}

/// A key the input method has during a composition.
enum CommandKey {
    Waiting(Typed),
    /// Sent on a command, and whether the application took it.
    Sent(bool),
}

/// A key and the layout text that the application hears of just before it.
struct Typed {
    event: WindowEvent,
    value: Option<String>,
}

impl Typed {
    fn send(self) -> bool {
        detail(|app| app.key_value(self.value.as_deref()));
        emit(self.event, false)
    }
}

thread_local! {
    static OPEN_URLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(
        queue: *mut c_void,
        data: *mut c_void,
        callback: extern "C" fn(*mut c_void),
    );
    fn dispatch_time(when: u64, delta: i64) -> u64;
    fn dispatch_after_f(
        when: u64,
        queue: *mut c_void,
        data: *mut c_void,
        callback: extern "C" fn(*mut c_void),
    );
}

pub(super) fn schedule(data: *mut c_void, callback: extern "C" fn(*mut c_void), retry: bool) {
    let queue = std::ptr::addr_of!(_dispatch_main_q).cast_mut();
    unsafe {
        if retry {
            dispatch_after_f(dispatch_time(0, 16_000_000), queue, data, callback);
        } else {
            dispatch_async_f(queue, data, callback);
        }
    }
}

extern "C" fn redraw(data: *mut c_void) {
    in_window(WindowId(data as usize), || {
        if autoreleasepool(|_| update(|host| WAKE.with(|wake| wake.deliver(&mut *host.app))))
            .is_err()
        {
            schedule(data, redraw, true);
        }
        text_input::sync();
    });
}

pub(super) unsafe fn queue_urls(urls: &Obj) {
    let count: usize = msg_send![urls, count];
    let schedule_delivery = OPEN_URLS.with(|pending| {
        let mut pending = pending.borrow_mut();
        let was_empty = pending.is_empty();
        for index in 0..count {
            let url: Id = msg_send![urls,objectAtIndex:index];
            let string: *const NSString = msg_send![url, absoluteString];
            if let Some(string) = string.as_ref() {
                pending.push(string.to_string());
            }
        }
        was_empty && !pending.is_empty()
    });
    if schedule_delivery {
        schedule(
            WINDOWS.with(Windows::current).0 as *mut c_void,
            open_urls,
            false,
        );
    }
}

extern "C" fn open_urls(data: *mut c_void) {
    in_window(WindowId(data as usize), || {
        if autoreleasepool(|_| {
            update(|host| {
                let urls = OPEN_URLS.with(|pending| std::mem::take(&mut *pending.borrow_mut()));
                for url in &urls {
                    host.app.open_url(url);
                }
                !urls.is_empty()
            })
        })
        .is_err()
        {
            schedule(data, open_urls, true);
        }
    });
}

pub(super) fn update(prepare: impl FnOnce(&mut Host) -> bool) -> Result<(), BorrowMutError> {
    let work = HOST.with(|slot| {
        let mut slot = slot.try_borrow_mut()?;
        let Some(host) = slot.as_mut() else {
            return Ok(None);
        };
        if !prepare(host) {
            unsafe { super::frames::sync(host) };
            return Ok(None);
        }
        let requests = deliver_redraw(&mut *host.app);
        if !requests.close {
            unsafe { host.render() };
        }
        Ok(Some((host.window, requests)))
    })?;
    if let Some((window, requests)) = work {
        if requests.close {
            unsafe {
                let _: () = msg_send![window, close];
            }
            return Ok(());
        }
        unsafe {
            let sender = null_mut::<Obj>();
            if requests.visible == Some(false) {
                let _: () = msg_send![window,orderOut:sender];
            }
            if !fullscreen::busy() {
                let zoomed: bool = msg_send![window, isZoomed];
                if zoomed && requests.maximized == Some(false) {
                    let _: () = msg_send![window,zoom:sender];
                }
                if let Some(bounds) = requests.bounds {
                    place(window, bounds);
                }
                if requests.maximized == Some(true)
                    && !{
                        let value: bool = msg_send![window, isZoomed];
                        value
                    }
                {
                    let _: () = msg_send![window,zoom:sender];
                }
            }
            if requests.visible == Some(true) && !requests.activate {
                if let Some(popup) = crate::frame::popup() {
                    chrome::show(window, popup);
                } else {
                    let _: () = msg_send![window,orderFront:sender];
                }
                fullscreen::schedule_pending();
            }
            if requests.visible.is_some() {
                area(window);
            }
        }
        if let Some(mode) = requests.mode {
            fullscreen::request(mode);
        }
        if requests.activate {
            unsafe { activate_window(window) };
        }
        if requests.minimize {
            unsafe { screen_gaps::minimize(window) };
        }
        if WINDOWS.with(|windows| windows.id_for_native(window as usize) == Some(windows.current()))
        {
            for model in requests.new_windows {
                open_child(model);
            }
        }
    }
    Ok(())
}

pub(super) unsafe fn activate_window(window: Id) {
    // AppKit can call the focus and geometry delegates synchronously here.
    let sender = null_mut::<Obj>();
    if let Some(popup) = crate::frame::popup() {
        chrome::show(window, popup);
        area(window);
        return;
    }
    if msg_send![window, isMiniaturized] {
        let _: () = msg_send![window,deminiaturize:sender];
    }
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    let _: () = msg_send![app,activateIgnoringOtherApps:true];
    let _: () = msg_send![window,makeKeyAndOrderFront:sender];
    area(window);
    fullscreen::schedule_pending();
}

pub(super) fn queue_tray_command(command: String) {
    let work = (WINDOWS.with(Windows::current), command);
    schedule(Box::into_raw(Box::new(work)).cast(), tray_command, false);
}

extern "C" fn tray_command(data: *mut c_void) {
    let work = unsafe { Box::from_raw(data.cast::<(WindowId, String)>()) };
    let retry = in_window(work.0, || {
        autoreleasepool(|_| {
            update(|host| {
                unsafe { host.commit_fields() };
                host.app.tray_command(&work.1);
                true
            })
        })
        .is_err()
    });
    if retry == Some(true) {
        schedule(Box::into_raw(work).cast(), tray_command, true);
    }
}

pub(super) unsafe fn start(model: &mut dyn Application) {
    super::frames::watch();
    let id = WINDOWS.with(Windows::current);
    let handle = WAKE.with(|wake| {
        wake.handle(move |_| {
            schedule(id.0 as *mut c_void, redraw, false);
            true
        })
    });
    content::start(model, handle);
    if !model.observes_window_events() {
        return;
    }
    let class = ime_client_class();
    let client: Retained<Obj> = msg_send![class, new];
    let ivar = class
        .instance_variable(IME_WINDOW)
        .expect("IME window ivar");
    *ivar.load_ptr::<usize>(&client) = id.0;
    let alloc: Id = msg_send![class!(NSTextInputContext), alloc];
    let context = Retained::from_raw(msg_send![alloc,initWithClient:&*client]).unwrap();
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
}

pub(super) fn stop() {
    if WINDOWS.with(|windows| windows.root() == Some(windows.current())) {
        OPEN_URLS.with(|pending| pending.borrow_mut().clear());
    }
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            panels::close();
            unsafe { super::cursor::release(host.window) };
            surface::close(&mut *host.app);
        }
    });
    HOST.with(|slot| {
        super::frames::close(slot.try_borrow_mut().ok().as_mut().and_then(|s| s.as_mut()));
    });
    WAKE.with(WakeQueue::close);
    content::stop();
    if INPUT.with(|input| input.borrow_mut().take()).is_some() {
        emit(WindowEvent::Closed, false);
    }
}

pub(super) fn emit(event: WindowEvent, render: bool) -> bool {
    deliver_input(render, |app| app.window_event(event))
}

fn deliver_input(render: bool, offer: impl FnOnce(&mut dyn Application) -> bool) -> bool {
    let handled = HOST.with(|slot| {
        let Ok(mut host) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = host.as_mut() else {
            return false;
        };
        if !host.app.observes_window_events() {
            return false;
        }
        let handled = offer(&mut *host.app);
        unsafe {
            if render {
                host.render();
            } else {
                super::frames::sync(host);
            }
        }
        handled
    });
    text_input::sync();
    handled
}

/// Details of the event that `emit` delivers next.
fn detail(tell: impl FnOnce(&mut dyn Application)) {
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
            && host.app.observes_window_events()
        {
            tell(&mut *host.app);
        }
    });
}

// AppKit can deliver a key while a native button is first responder.
// Leave its own activation keys to it if the application requests that.
unsafe fn native_key(focus: Id, code: &'static str) -> bool {
    if focus.is_null() {
        return false;
    }
    if msg_send![focus, isKindOfClass:class!(NSTextView)] {
        return true;
    }
    let mut native = false;
    if msg_send![focus, isKindOfClass:class!(NSButton)] {
        detail(|app| native = app.keeps_button_key_native(code));
    }
    native
}

pub(super) unsafe fn visibility() {
    let window = HOST.with(|slot| slot.try_borrow().ok()?.as_ref().map(|h| h.window));
    if let Some(window) = window {
        area(window);
    }
}

pub(super) unsafe fn shown(window: Id) -> bool {
    let app: Id = msg_send![class!(NSApplication), sharedApplication];
    let shown: bool = msg_send![window, isVisible];
    let minimized: bool = msg_send![window, isMiniaturized];
    let hidden: bool = msg_send![app, isHidden];
    shown && !minimized && !hidden
}

unsafe fn refresh_surfaces(window: Id) {
    if surface::empty() {
        return;
    }
    let delivered = HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return false;
        };
        if let Some(host) = slot.as_mut() {
            let (shown, scale) = surface_state(window, host.scale);
            surface::refresh(&mut *host.app, shown, scale);
        }
        true
    });
    if !delivered {
        content::request_redraw();
    }
}

pub(super) unsafe fn area(window: Id) {
    super::frames::visibility();
    refresh_surfaces(window);
    if INPUT.with(|s| s.borrow().is_none()) {
        return;
    }
    let visible = shown(window);
    let view: Id = msg_send![window, contentView];
    let screens: Id = msg_send![class!(NSScreen), screens];
    let primary: Id = msg_send![screens, firstObject];
    let rect = (visible && !view.is_null() && !primary.is_null()).then(|| content_rect(window));
    report_area(Area::new(visible, rect));
}

/// The content view on screen, in top left screen coordinates.
pub(super) unsafe fn content_rect(window: Id) -> [i32; 4] {
    let view: Id = msg_send![window, contentView];
    let screens: Id = msg_send![class!(NSScreen), screens];
    let primary: Id = msg_send![screens, firstObject];
    let local: NSRect = msg_send![view, bounds];
    let base: NSRect = msg_send![view, convertRect:local, toView:null_mut::<Obj>()];
    let screen: NSRect = msg_send![window, convertRectToScreen:base];
    let main: NSRect = msg_send![primary, frame];
    Area::appkit(
        main.origin.y + main.size.height,
        [
            screen.origin.x,
            screen.origin.y,
            screen.size.width,
            screen.size.height,
        ],
    )
}

pub(super) unsafe fn geometry(window: Id) {
    if !fullscreen::busy() {
        content::maximized(msg_send![window, isZoomed]);
    }
    area(window);
    chrome::refresh_title();
    let view: Id = msg_send![window, contentView];
    let bounds: NSRect = if view.is_null() {
        let window_frame: NSRect = msg_send![window, frame];
        msg_send![window,contentRectForFrameRect:window_frame]
    } else {
        msg_send![view, frame]
    };
    let scale: f64 = msg_send![window, backingScaleFactor];
    let size = (
        bounds.size.width.round() as i32,
        bounds.size.height.round() as i32,
        scale,
    );
    let changed = INPUT.with(|slot| {
        slot.borrow_mut()
            .as_mut()
            .is_some_and(|i| i.size.replace(size) != Some(size))
    });
    if changed {
        emit(
            WindowEvent::Resized {
                width: size.0,
                height: size.1,
                scale,
            },
            true,
        );
    }
}

pub(super) unsafe fn focus(focused: bool) {
    let context = INPUT.with(|slot| {
        let mut input = slot.borrow_mut();
        let input = input.as_mut()?;
        if !focused {
            input.window_press.cancel();
            input.held_modifiers.clear();
            input.menu_keys.held.clear();
        }
        Some(input.context.clone())
    });
    if let Some(context) = context {
        if focused {
            let _: () = msg_send![&*context, activate];
        } else {
            let _: () = msg_send![&*context, discardMarkedText];
            let _: () = msg_send![&*context, deactivate];
            mark("", NSRange::new(0, 0));
        }
        emit(WindowEvent::Focused(focused), false);
    }
}

fn mouse_button(kind: usize, number: isize) -> Option<PointerKind> {
    // AppKit numbers right before middle. PointerKind follows MouseEvent.button.
    let button = match u8::try_from(number).ok()? {
        1 => 2,
        2 => 1,
        other => other,
    };
    match kind {
        1 | 3 | 25 => Some(PointerKind::Down(button)),
        2 | 4 | 26 => Some(PointerKind::Up(button)),
        _ => None,
    }
}

#[test]
fn appkit_mouse_buttons_match_the_window_contract_on_press_and_release() {
    // NSEvent types for left, right, and other mouse down/up.
    for (press, release, number, expected) in [
        (1, 2, 0, 0),
        (3, 4, 1, 2),
        (25, 26, 2, 1),
        (25, 26, 3, 3),
        (25, 26, 4, 4),
        (25, 26, 5, 5),
    ] {
        assert_eq!(
            mouse_button(press, number),
            Some(PointerKind::Down(expected))
        );
        assert_eq!(
            mouse_button(release, number),
            Some(PointerKind::Up(expected))
        );
    }
    assert_eq!(mouse_button(5, 0), None);
    assert_eq!(mouse_button(25, -1), None);
    assert_eq!(mouse_button(26, 256), None);
}

/// Run [`sync_raw_keyboard`] after the render that changed the view.
pub(super) fn schedule_raw_keyboard() {
    let id = WINDOWS.with(Windows::current).0 as *mut c_void;
    schedule(id, apply_raw_keyboard, false);
}

extern "C" fn apply_raw_keyboard(data: *mut c_void) {
    in_window(WindowId(data as usize), || {
        autoreleasepool(|_| sync_raw_keyboard());
    });
}

/// Stop offering keys to the input method, or start again, as the view asks.
/// Native editors have their own and keep it.
fn sync_raw_keyboard() {
    if INPUT.with(|s| s.borrow().is_none()) {
        return;
    }
    let Some(wanted) = HOST.with(|slot| Some(slot.try_borrow().ok()?.as_ref()?.ui.raw_keyboard))
    else {
        return;
    };
    // Recorded first, so what the input method sends below is dropped.
    if crate::raw_keyboard::change(wanted) != Some(true) {
        return;
    }
    let composing = INPUT.with(|s| {
        let mut state = s.borrow_mut();
        let input = state.as_mut().filter(|input| input.marked_length != 0)?;
        input.marked_length = 0;
        input.marked.clear();
        Some(input.context.clone())
    });
    if let Some(context) = composing {
        unsafe { discard_and_reactivate(&context) };
        emit(WindowEvent::ImePreedit(String::new()), false);
    }
}

/// Whether a mouse-exited event is for the window itself. AppKit sends the same
/// event through the window for the areas of its buttons, tooltips and scroll
/// bars, also when one of them goes away under a pointer that stays.
unsafe fn left_window(window: Id, view: Id, event: Id) -> bool {
    let area: Id = msg_send![event, trackingArea];
    if !area.is_null() {
        let owner: Id = msg_send![area, owner];
        return owner == window;
    }
    let location: NSPoint = msg_send![event, locationInWindow];
    let point: NSPoint = msg_send![view, convertPoint: location, fromView: null_mut::<Obj>()];
    let bounds: NSRect = msg_send![view, bounds];
    let inside: bool = msg_send![view, mouse: point, inRect: bounds];
    !inside
}

#[test]
fn only_the_area_of_the_window_reports_a_leave() {
    autoreleasepool(|_| unsafe {
        // A window needs the main thread, and only its identity matters here.
        let window: Id = msg_send![class!(NSObject), new];
        let view: Id = msg_send![class!(NSView), alloc];
        let view: Id = msg_send![view, initWithFrame: frame(0., 0., 200., 100.)];
        let area = |owner: Id| -> Id {
            let area: Id = msg_send![class!(NSTrackingArea), alloc];
            let area: Id = msg_send![area, initWithRect: frame(0., 0., 50., 50.), options: 0x81_usize, owner: owner, userInfo: null_mut::<Obj>()];
            let _: () = msg_send![view, addTrackingArea: area];
            area
        };
        let leave = |area: Id, x: f64| {
            let event: Id = msg_send![class!(NSEvent), enterExitEventWithType: 9_usize, location: NSPoint::new(x, 10.), modifierFlags: 0_usize, timestamp: 0.0_f64, windowNumber: 0_isize, context: null_mut::<Obj>(), eventNumber: 0_isize, trackingNumber: area as isize, userData: null_mut::<c_void>()];
            left_window(window, view, event)
        };
        let (own, control) = (area(window), area(view));
        assert!(leave(own, 10.));
        assert!(!leave(control, 10.));
        // Without an area the place decides.
        assert!(!leave(null_mut(), 10.));
        assert!(leave(null_mut(), 300.));
        for area in [own, control] {
            let _: () = msg_send![view, removeTrackingArea: area];
            let _: () = msg_send![area, release];
        }
        let _: () = msg_send![view, release];
        let _: () = msg_send![window, release];
    });
}

/// AppKit keeps sending leftMouseDragged and leftMouseUp to the window
/// where the press began. Keep its owner on that window, never on a view.
pub(super) fn window_press(kind: usize, on_button: bool) -> bool {
    let pointer = match kind {
        1 => PointerKind::Down(0),
        6 => PointerKind::Move,
        2 => PointerKind::Up(0),
        _ => return false,
    };
    INPUT.with(|slot| {
        slot.borrow_mut()
            .as_mut()
            .is_some_and(|input| input.window_press.route(pointer, on_button))
    })
}

pub(super) unsafe fn input(window: Id, event: Id) -> bool {
    // A key may come before the callback of the render.
    if INPUT.with(|s| s.borrow().is_some()) {
        let kind: usize = msg_send![event, type];
        if matches!(kind, 10..=12) {
            sync_raw_keyboard();
        }
    }
    let Some(context) = INPUT.with(|s| s.borrow().as_ref().map(|i| i.context.clone())) else {
        return late_keys::input(window, event);
    };
    let kind: usize = msg_send![event, type];
    let flags: usize = msg_send![event, modifierFlags];
    let modifiers = Modifiers {
        shift: flags & (1 << 17) != 0,
        control: flags & (1 << 18) != 0,
        alt: flags & (1 << 19) != 0,
        meta: flags & (1 << 20) != 0,
    };
    if matches!(kind, 10..=12) {
        let focus: Id = msg_send![window, firstResponder];
        let code: u16 = msg_send![event, keyCode];
        // A flagsChanged notification can carry just the new flags, with a
        // zero key code. Only keyDown and keyUp can mean A in that case.
        // AppKit modifier positions run from right Command through Fn.
        if kind == 12 && !(0x36..=0x3f).contains(&code) {
            return false;
        }
        let name = crate::physical_key::appkit(code);
        if native_key(focus, name) {
            return false;
        }
        let pressed = if kind == 12 {
            INPUT.with(|s| {
                let mut slot = s.borrow_mut();
                let held = &mut slot.as_mut().unwrap().held_modifiers;
                if held.remove(&code) {
                    false
                } else {
                    held.insert(code);
                    true
                }
            })
        } else {
            kind == 10
        };
        menu_keys::track(code, kind, modifiers);
        let repeat = kind == 10 && msg_send![event, isARepeat];
        // Modifier changes (type 12) carry no characters.
        let value = (kind != 12)
            .then(|| text_input::key_value(event, flags))
            .flatten();
        let key = Typed {
            event: WindowEvent::Key {
                code: name,
                pressed,
                repeat,
                modifiers,
            },
            value,
        };
        let types = kind == 10 && (focus == window || focus.is_null());
        // A key that ends a composition belongs to the input method first.
        if types && INPUT.with(|s| s.borrow().as_ref().is_some_and(|i| i.marked_length != 0)) {
            return compose(&context, event, key, modifiers.meta);
        }
        if key.send() {
            return true;
        }
        if crate::raw_keyboard::applied() {
            // AppKit would beep for a key the window has no use for. Menus had
            // their shortcuts before the window got the event.
            return types && !modifiers.meta;
        }
        // The system handles command shortcuts and native controls. Tab stays
        // with the window: the input method would take it as `insertTab:`, and
        // the keyboard would not move.
        return types
            && !modifiers.meta
            && !tabbing::navigates(code, flags)
            && msg_send![&*context,handleEvent:event];
    }

    let pointer = match kind {
        1..=4 | 25 | 26 => {
            let number: isize = msg_send![event, buttonNumber];
            let Some(button) = mouse_button(kind, number) else {
                return false;
            };
            button
        }
        5..=8 | 27 => PointerKind::Move,
        9 if left_window(window, msg_send![window, contentView], event) => PointerKind::Leave,
        30 => {
            // NSEventTypeMagnify carries a relative change, not wheel pixels.
            let delta: f64 = msg_send![event, magnification];
            if delta == 0. || !delta.is_finite() {
                return false;
            }
            let [x, y] = pointer_position(window, event);
            return deliver_input(false, |app| app.magnify(x, y, delta));
        }
        22 => {
            let dx: f64 = msg_send![event, scrollingDeltaX];
            let dy: f64 = msg_send![event, scrollingDeltaY];
            let precise: bool = msg_send![event, hasPreciseScrollingDeltas];
            PointerKind::Scroll {
                dx: -dx,
                dy: -dy,
                lines: !precise,
            }
        }
        _ => return false,
    };
    let [x, y] = pointer_position(window, event);
    if matches!(pointer, PointerKind::Down(_)) {
        let count: isize = msg_send![event, clickCount];
        detail(|app| app.click_count(count.max(1) as u32));
    }
    emit(
        WindowEvent::Pointer {
            x,
            y,
            kind: pointer,
            modifiers,
        },
        false,
    )
}

unsafe fn pointer_position(window: Id, event: Id) -> [f64; 2] {
    let view: Id = msg_send![window, contentView];
    let bounds: NSRect = msg_send![view, bounds];
    let location: NSPoint = msg_send![event, locationInWindow];
    let zero: Id = null_mut();
    let point: NSPoint = msg_send![view,convertPoint:location,fromView:zero];
    [point.x, bounds.size.height - point.y]
}

/// Offer a key to the input method during a composition. The application gets
/// it after the composed text, when the input method hands it back as a command
/// or leaves it alone.
unsafe fn compose(context: &Obj, event: Id, key: Typed, meta: bool) -> bool {
    let store = |state| {
        INPUT.with(|s| {
            if let Some(input) = s.borrow_mut().as_mut() {
                input.command_key = state;
            }
        });
    };
    store(Some(CommandKey::Waiting(key)));
    let used: bool = msg_send![context, handleEvent:event];
    let state = INPUT.with(|s| s.borrow_mut().as_mut()?.command_key.take());
    match state {
        Some(CommandKey::Waiting(key)) => used || key.send(),
        // As without a composition, the system keeps a shortcut nobody took.
        Some(CommandKey::Sent(taken)) => taken || (used && !meta),
        // The window closed meanwhile.
        None => true,
    }
}

const IME_WINDOW: &std::ffi::CStr = c"onbitWindowId";

fn in_ime_window<T>(client: Id, f: impl FnOnce() -> T) -> Option<T> {
    let id = unsafe {
        let ivar = ime_client_class().instance_variable(IME_WINDOW)?;
        WindowId(*ivar.load::<usize>(&*client))
    };
    in_window(id, f)
}

fn ime_client_class() -> &'static AnyClass {
    static CLASS: OnceLock<&AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| unsafe {
        let mut class = ClassBuilder::new(c"OnbitTextInputClient", class!(NSObject)).unwrap();
        class.add_ivar::<usize>(IME_WINDOW);
        if let Some(protocol) = AnyProtocol::get(c"NSTextInputClient") {
            class.add_protocol(protocol);
        }
        class.add_method(
            sel!(insertText:replacementRange:),
            insert_text as extern "C" fn(Id, Sel, Id, NSRange),
        );
        class.add_method(
            sel!(setMarkedText:selectedRange:replacementRange:),
            set_marked as extern "C" fn(Id, Sel, Id, NSRange, NSRange),
        );
        class.add_method(sel!(unmarkText), unmark as extern "C" fn(Id, Sel));
        class.add_method(
            sel!(hasMarkedText),
            has_marked as extern "C" fn(Id, Sel) -> Bool,
        );
        class.add_method(
            sel!(markedRange),
            marked_range as extern "C" fn(Id, Sel) -> NSRange,
        );
        class.add_method(
            sel!(selectedRange),
            selected_range as extern "C" fn(Id, Sel) -> NSRange,
        );
        class.add_method(
            sel!(validAttributesForMarkedText),
            marked_attributes as extern "C" fn(Id, Sel) -> Id,
        );
        class.add_method(
            sel!(attributedSubstringForProposedRange:actualRange:),
            substring as extern "C" fn(Id, Sel, NSRange, *mut NSRange) -> Id,
        );
        class.add_method(
            sel!(firstRectForCharacterRange:actualRange:),
            candidate_rect as extern "C" fn(Id, Sel, NSRange, *mut NSRange) -> NSRect,
        );
        class.add_method(
            sel!(characterIndexForPoint:),
            character_at as extern "C" fn(Id, Sel, NSPoint) -> usize,
        );
        class.add_method(
            sel!(doCommandBySelector:),
            command as extern "C" fn(Id, Sel, Sel),
        );
        class.register()
    })
}

unsafe fn text(value: Id) -> String {
    let attributed: bool = msg_send![value,isKindOfClass:class!(NSAttributedString)];
    let string: *const NSString = if attributed {
        msg_send![value, string]
    } else {
        value.cast()
    };
    if string.is_null() {
        String::new()
    } else {
        (*string).to_string()
    }
}
fn mark(value: &str, selected: NSRange) {
    if crate::raw_keyboard::applied() {
        return;
    }
    let previous = INPUT.with(|s| {
        let mut state = s.borrow_mut();
        state.as_mut().map_or(0, |i| {
            value.clone_into(&mut i.marked);
            std::mem::replace(&mut i.marked_length, value.encode_utf16().count())
        })
    });
    if !value.is_empty() {
        let range = crate::text_input::utf16_range(value, selected.location, selected.length);
        detail(|app| app.ime_selection(range));
    }
    if previous != 0 || !value.is_empty() {
        emit(WindowEvent::ImePreedit(value.into()), false);
    }
}

/// Gureum consumes keys without producing text after a discard until the
/// context is reactivated. Only use this while the window keeps focus.
unsafe fn discard_and_reactivate(context: &Obj) {
    let _: () = msg_send![context, discardMarkedText];
    let _: () = msg_send![context, deactivate];
    let _: () = msg_send![context, activate];
}

/// Commit the text composed in an app-drawn input, before the focus leaves it.
pub(super) unsafe fn commit_marked() {
    let marked = INPUT.with(|slot| {
        let slot = slot.borrow();
        let input = slot.as_ref().filter(|input| input.marked_length != 0)?;
        Some((input.context.clone(), input.marked.clone()))
    });
    if let Some((context, text)) = marked {
        mark("", NSRange::new(0, 0));
        emit(WindowEvent::ImeCommit(text), false);
        discard_and_reactivate(&context);
    }
}
extern "C" fn insert_text(client: Id, _: Sel, value: Id, _: NSRange) {
    in_ime_window(client, || {
        if crate::raw_keyboard::applied() {
            return;
        }
        mark("", NSRange::new(0, 0));
        emit(WindowEvent::ImeCommit(unsafe { text(value) }), false);
    });
}
extern "C" fn set_marked(client: Id, _: Sel, value: Id, selected: NSRange, _: NSRange) {
    in_ime_window(client, || mark(&unsafe { text(value) }, selected));
}
extern "C" fn unmark(client: Id, _: Sel) {
    in_ime_window(client, || mark("", NSRange::new(0, 0)));
}
extern "C" fn has_marked(client: Id, _: Sel) -> Bool {
    Bool::new(marked_range(client, sel!(markedRange)).length != 0)
}
extern "C" fn marked_range(client: Id, _: Sel) -> NSRange {
    let len = in_ime_window(client, || {
        INPUT.with(|s| s.borrow().as_ref().map_or(0, |i| i.marked_length))
    })
    .unwrap_or(0);
    NSRange::new(if len == 0 { isize::MAX as usize } else { 0 }, len)
}
extern "C" fn selected_range(_: Id, _: Sel) -> NSRange {
    NSRange::new(0, 0)
}
extern "C" fn marked_attributes(_: Id, _: Sel) -> Id {
    unsafe { msg_send![class!(NSArray), array] }
}
extern "C" fn substring(_: Id, _: Sel, _: NSRange, _: *mut NSRange) -> Id {
    null_mut()
}
extern "C" fn candidate_rect(client: Id, _: Sel, range: NSRange, actual: *mut NSRange) -> NSRect {
    if !actual.is_null() {
        unsafe { *actual = range };
    }
    in_ime_window(client, || {
        HOST.with(|slot| {
            let borrow = slot.try_borrow().ok();
            let Some(host) = borrow.as_ref().and_then(|h| h.as_ref()) else {
                return frame(0., 0., 0., 0.);
            };
            unsafe { text_input::screen_rect(host.window, host.app.ime_cursor_area()) }
        })
    })
    .unwrap_or_else(|| frame(0., 0., 0., 0.))
}
extern "C" fn character_at(_: Id, _: Sel, _: NSPoint) -> usize {
    0
}
/// The input method hands a key back. Which command it names does not matter,
/// because the application reads the key itself. Outside a composition the
/// application already had the key.
extern "C" fn command(client: Id, _: Sel, _: Sel) {
    in_ime_window(client, || {
        let state = INPUT.with(|s| s.borrow_mut().as_mut()?.command_key.take());
        let state = match state {
            // No borrow is held while the application handles the key.
            Some(CommandKey::Waiting(key)) => Some(CommandKey::Sent(key.send())),
            state => state,
        };
        INPUT.with(|s| {
            if let Some(input) = s.borrow_mut().as_mut() {
                input.command_key = state;
            }
        });
    });
}

pub(super) unsafe fn monitors() -> Vec<Monitor> {
    let screens: Id = msg_send![class!(NSScreen), screens];
    let count: usize = msg_send![screens, count];
    if count == 0 {
        return Vec::new();
    }
    let primary: Id = msg_send![screens, firstObject];
    let main: NSRect = msg_send![primary, frame];
    let rect = |r: NSRect| {
        Area::appkit(
            main.origin.y + main.size.height,
            [r.origin.x, r.origin.y, r.size.width, r.size.height],
        )
    };
    (0..count)
        .map(|index| {
            let screen: Id = msg_send![screens,objectAtIndex:index];
            let description: Id = msg_send![screen, deviceDescription];
            let number: Id = msg_send![description,objectForKey:&*ns("NSScreenNumber")];
            let id: u32 = if number.is_null() {
                index as u32
            } else {
                msg_send![number, unsignedIntValue]
            };
            let scale: f64 = msg_send![screen, backingScaleFactor];
            Monitor {
                id: i64::from(id),
                primary: index == 0,
                bounds: rect(msg_send![screen, frame]),
                work_area: rect(msg_send![screen, visibleFrame]),
                scale: scale as f32,
            }
        })
        .collect()
}
pub(super) unsafe fn place(window: Id, bounds: [i32; 4]) {
    let [x, y, w, h] = crate::limits::raise(bounds, 1.);
    let screens: Id = msg_send![class!(NSScreen), screens];
    let primary: Id = msg_send![screens, firstObject];
    if primary.is_null() {
        return;
    }
    let main: NSRect = msg_send![primary, frame];
    let content = frame(
        x as f64,
        main.origin.y + main.size.height - f64::from(y) - f64::from(h),
        w as f64,
        h as f64,
    );
    let rect: NSRect = msg_send![window,frameRectForContentRect:content];
    let _: () = msg_send![window,setFrame:rect,display:true];
    geometry(window);
}
