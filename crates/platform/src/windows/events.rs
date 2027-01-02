use super::*;
use crate::content::{self, Area, report_area};
use crate::wake::{WakeQueue, deliver_redraw};
use windows_sys::Win32::UI::{
    HiDpi::GetDpiForWindow,
    Input::{
        Ime::{GCS_COMPATTR, GCS_CURSORPOS, GCS_RESULTSTR, IME_COMPOSITION_STRING},
        KeyboardAndMouse::{
            ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_APPS,
            VK_CONTROL, VK_F10, VK_LWIN, VK_MENU, VK_PACKET, VK_PROCESSKEY, VK_RWIN,
        },
    },
};

#[cfg(test)]
mod control_button_tests;
mod late_keys;
#[cfg(test)]
mod menu_key_tests;
mod text_input;
mod typed_text;
pub(super) use typed_text::types_into_window;

mod raw;
pub(super) use raw::{associate_controls, schedule as schedule_raw_keyboard};

/// Report a moved caret after work that ran outside this module.
pub(super) fn sync_text_input(hwnd: HWND) {
    unsafe { text_input::sync(hwnd) };
}

const REDRAW: u32 = WM_APP + 32;
const REDRAW_RETRY: usize = 0x4e42;
const INPUT: Field<RefCell<Option<Input>>> = Field::new(|state| &state.input);
const WAKE: Field<WakeQueue> = Field::new(|state| &state.wake);

pub(super) struct Input {
    buttons: u8,
    window_press: crate::window_press::Capture,
    tracking: bool,
    high_surrogate: Option<u16>,
    last_size: (i32, i32, u32),
    text: text_input::State,
    /// The control under a held primary button, and where it was pressed.
    pressed: Option<(HWND, POINT)>,
}

pub(super) fn start(hwnd: HWND, model: &mut dyn Application) {
    unsafe { super::frames::watch() };
    let id = WINDOWS.with(Windows::current).0;
    let wake = WAKE.with(Clone::clone);
    let window = hwnd as usize;
    content::start(
        model,
        wake.handle(move |_| unsafe { PostMessageW(window as HWND, REDRAW, id, 0) != 0 }),
    );
    if !model.observes_window_events() {
        return;
    }
    INPUT.with(|slot| {
        *slot.borrow_mut() = Some(Input {
            buttons: 0,
            window_press: Default::default(),
            tracking: false,
            high_surrogate: None,
            last_size: (0, 0, 0),
            text: Default::default(),
            pressed: None,
        })
    });
}

unsafe fn redraw(hwnd: HWND, id: Option<usize>) {
    if id.is_some_and(|id| WINDOWS.with(Windows::current).0 != id) {
        return;
    }
    let wake = WAKE.with(Clone::clone);
    let requests = HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            // System menus and dialogs can pump messages during an action.
            if SetTimer(hwnd, REDRAW_RETRY, 16, None) == 0 {
                wake.take();
            }
            return None;
        };
        let host = slot.as_mut()?;
        if !wake.deliver(&mut **host.app.get_mut()) {
            super::frames::sync(host, hwnd);
            return None;
        }
        let requests = deliver_redraw(&mut **host.app.get_mut());
        if !requests.close {
            host.render(hwnd);
        }
        Some(requests)
    });
    text_input::sync(hwnd);
    if let Some(requests) = requests {
        if requests.close {
            DestroyWindow(hwnd);
            return;
        }
        if requests.visible == Some(false) {
            ShowWindow(hwnd, SW_HIDE);
        }
        if !fullscreen::active() {
            if requests.maximized == Some(false)
                && IsZoomed(hwnd) != 0
                && requests.visible != Some(false)
            {
                ShowWindow(hwnd, SW_RESTORE);
            }
            if let Some(bounds) = requests.bounds {
                place(hwnd, bounds);
            }
        }
        if requests.visible == Some(true) && !requests.activate {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        if requests.maximized == Some(true)
            && requests.visible != Some(false)
            && !fullscreen::active()
        {
            ShowWindow(hwnd, SW_MAXIMIZE);
        }
        if let Some(mode) = requests.mode {
            fullscreen::request(hwnd, mode);
        }
        if requests.activate {
            activate_window(hwnd);
        }
        if requests.minimize {
            screen_gaps::minimize(hwnd);
        }
        if WINDOWS.with(|windows| windows.id_for_native(hwnd as usize) == Some(windows.current())) {
            for model in requests.new_windows {
                open_window(model, false);
            }
        }
    }
}

pub(super) unsafe fn activate_window(hwnd: HWND) {
    // Showing and focusing the window can dispatch more window messages.
    if IsWindow(hwnd) != 0 {
        if crate::frame::popup().is_some_and(|popup| !popup.focusable) {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            return;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else if IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
        fullscreen::apply_pending(hwnd);
    }
}

fn emit(hwnd: HWND, event: WindowEvent, render: bool) -> bool {
    let handled = HOST.with(|slot| {
        let Ok(mut holder) = slot.try_borrow_mut() else {
            return false;
        };
        let Some(host) = holder.as_mut() else {
            return false;
        };
        let result = host.app.get_mut().window_event(event);
        unsafe {
            if render {
                host.render(hwnd);
            } else {
                super::frames::sync(host, hwnd);
            }
        }
        result
    });
    unsafe { text_input::sync(hwnd) };
    handled
}

/// Details of the event that `emit` delivers next.
fn detail(tell: impl FnOnce(&mut dyn Application)) {
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            tell(&mut **host.app.get_mut());
        }
    });
}

pub(super) unsafe fn mode_changed(hwnd: HWND, mode: WindowMode) {
    if INPUT.with(|slot| slot.borrow().is_some()) {
        geometry(hwnd);
        emit(hwnd, WindowEvent::ModeChanged(mode), true);
    }
}

unsafe fn window_dpi(hwnd: HWND) -> u32 {
    if let Some(dpi) = popup_scale::dpi(hwnd) {
        return dpi;
    }
    match GetDpiForWindow(hwnd) {
        0 => 96,
        dpi => dpi,
    }
}

pub(super) unsafe fn geometry(hwnd: HWND) {
    if fullscreen::changing() || INPUT.with(|s| s.borrow().is_none()) {
        return;
    }
    if IsIconic(hwnd) != 0 {
        report_area(Area::new(false, None));
        return;
    }
    if !fullscreen::active() {
        content::maximized(IsZoomed(hwnd) != 0);
    }
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            chrome::sync_title(host, hwnd);
        }
    });
    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect) == 0 {
        return;
    }
    let visible = IsWindowVisible(hwnd) != 0;
    let mut origin = POINT::default();
    let bounds = (visible && ClientToScreen(hwnd, &mut origin) != 0).then_some([
        origin.x,
        origin.y,
        rect.right,
        rect.bottom,
    ]);
    report_area(Area::new(visible, bounds));
    let dpi = window_dpi(hwnd);
    let size = (rect.right, rect.bottom, dpi);
    if INPUT.with(|s| std::mem::replace(&mut s.borrow_mut().as_mut().unwrap().last_size, size))
        == size
    {
        return;
    }
    let scale = f64::from(dpi) / 96.0;
    HOST.with(|s| {
        if let Ok(mut holder) = s.try_borrow_mut()
            && let Some(host) = holder.as_mut()
        {
            host.scale = scale;
        }
    });
    emit(
        hwnd,
        WindowEvent::Resized {
            width: (f64::from(size.0) / scale).round() as i32,
            height: (f64::from(size.1) / scale).round() as i32,
            scale,
        },
        true,
    );
}

unsafe fn refresh_surfaces(hwnd: HWND) {
    if surface::empty() {
        return;
    }
    let delivered = HOST.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return false;
        };
        if let Some(host) = slot.as_mut() {
            let (shown, scale) = (window_shown(hwnd), host.scale);
            surface::refresh(&mut **host.app.get_mut(), shown, scale);
        }
        true
    });
    if !delivered {
        content::request_redraw();
    }
}

pub(super) unsafe fn window_message(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    if let Some(result) = fullscreen::message(hwnd, message) {
        return Some(result);
    }
    match message {
        WM_CLOSE => match content::close_requested() {
            content::Close::Defer => return Some(0),
            content::Close::Hide => {
                ShowWindow(hwnd, SW_HIDE);
                geometry(hwnd);
                chrome::close_owned();
                return Some(0);
            }
            content::Close::Default => {}
        },
        REDRAW => {
            redraw(hwnd, Some(wparam));
            return Some(0);
        }
        WM_TIMER if wparam == REDRAW_RETRY => {
            KillTimer(hwnd, REDRAW_RETRY);
            redraw(hwnd, None);
            return Some(0);
        }
        WM_SIZE | WM_WINDOWPOSCHANGED => refresh_surfaces(hwnd),
        WM_DESTROY => {
            KillTimer(hwnd, REDRAW_RETRY);
            // Child windows are destroyed after this message.
            HOST.with(|slot| {
                if let Ok(mut slot) = slot.try_borrow_mut()
                    && let Some(host) = slot.as_mut()
                {
                    surface::close(&mut **host.app.get_mut());
                }
            });
            WAKE.with(WakeQueue::close);
            content::stop();
            if INPUT.with(|s| s.borrow_mut().take()).is_some() {
                emit(hwnd, WindowEvent::Closed, false);
            }
        }
        // Also for a window that started to observe events after it opened.
        raw::APPLY => {
            raw::sync(hwnd);
            return Some(0);
        }
        _ => {}
    }
    if INPUT.with(|s| s.borrow().is_none()) {
        return None;
    }
    // Nothing is composed or typed while the keys are raw.
    if crate::raw_keyboard::applied()
        && matches!(
            message,
            WM_IME_STARTCOMPOSITION
                | WM_IME_ENDCOMPOSITION
                | WM_IME_COMPOSITION
                | WM_CHAR
                | WM_IME_CHAR
        )
    {
        return Some(0);
    }
    text_input::message(hwnd, message);
    match message {
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => content::monitors(monitors()),
        WM_SIZE | WM_MOVE | WM_WINDOWPOSCHANGED => geometry(hwnd),
        WM_DPICHANGED => {
            if lparam != 0 {
                let r = &*(lparam as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            geometry(hwnd);
            return Some(0);
        }
        WM_ACTIVATE => {
            let focused = wparam & 0xffff != 0;
            if !focused {
                INPUT.with(|s| s.borrow_mut().as_mut().unwrap().high_surrogate.take());
            }
            emit(hwnd, WindowEvent::Focused(focused), false);
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            let held = INPUT.with_borrow_mut(|s| {
                let input = s.as_mut().unwrap();
                input.window_press.cancel();
                std::mem::take(&mut input.buttons)
            });
            if held != 0 || message == WM_CANCELMODE {
                emit(hwnd, WindowEvent::CancelInput, false);
            }
        }
        WM_IME_STARTCOMPOSITION => {
            emit(hwnd, WindowEvent::ImePreedit(String::new()), false);
        }
        WM_IME_ENDCOMPOSITION => {
            emit(hwnd, WindowEvent::ImePreedit(String::new()), false);
        }
        WM_IME_COMPOSITION => {
            let flags = lparam as u32;
            if flags & GCS_RESULTSTR != 0
                && let Some(result) = composition(hwnd, GCS_RESULTSTR)
            {
                emit(hwnd, WindowEvent::ImeCommit(result), false);
            }
            let composed = flags & GCS_COMPSTR != 0;
            // Moving the caret or clause can leave the text unchanged.
            let moved = flags & GCS_RESULTSTR == 0 && flags & (GCS_CURSORPOS | GCS_COMPATTR) != 0;
            if (composed || moved)
                && let Some(preedit) = composition(hwnd, GCS_COMPSTR)
                && (composed || !preedit.is_empty())
            {
                if !preedit.is_empty() {
                    let range = text_input::selection(hwnd, &preedit);
                    detail(|app| app.ime_selection(range));
                }
                emit(hwnd, WindowEvent::ImePreedit(preedit), false);
            }
            return Some(0);
        }
        WM_CHAR | WM_IME_CHAR => {
            let unit = wparam as u16;
            let text = INPUT.with(|s| {
                let mut borrow = s.borrow_mut();
                let pending = &mut borrow.as_mut().unwrap().high_surrogate;
                if (0xd800..=0xdbff).contains(&unit) {
                    *pending = Some(unit);
                    return None;
                }
                let high = pending.take();
                if (0xdc00..=0xdfff).contains(&unit) {
                    return high.map(|high| String::from_utf16_lossy(&[high, unit]));
                }
                char::from_u32(u32::from(unit))
                    .filter(|c| !c.is_control())
                    .map(|c| c.to_string())
            });
            if let Some(text) = text {
                emit(hwnd, WindowEvent::ImeCommit(text), false);
            }
            return Some(0);
        }
        _ => {}
    }
    None
}

unsafe fn composition(hwnd: HWND, kind: IME_COMPOSITION_STRING) -> Option<String> {
    let handle = ImmGetContext(hwnd);
    if handle.is_null() {
        return None;
    }
    let count = ImmGetCompositionStringW(handle, kind, null_mut(), 0);
    let value = if count >= 0 && count % 2 == 0 {
        let mut units = vec![0u16; count as usize / 2];
        let size = ImmGetCompositionStringW(handle, kind, units.as_mut_ptr().cast(), count as u32);
        (size == count).then(|| String::from_utf16_lossy(&units))
    } else {
        None
    };
    ImmReleaseContext(hwnd, handle);
    value
}

unsafe fn focused_button_key(hwnd: HWND, msg: &MSG, code: &'static str) -> bool {
    let child = msg.hwnd;
    if child.is_null()
        || child != GetFocus()
        || !scroll::owns(hwnd, child)
        || GetForegroundWindow() != hwnd
        || matches!(msg.wParam as u16, VK_PACKET | VK_PROCESSKEY)
    {
        return false;
    }
    let observes = HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return false;
        };
        let Some(host) = slot.as_ref() else {
            return false;
        };
        let Some(control) = host.children.iter().find(|control| control.hwnd == child) else {
            return false;
        };
        host.app.try_borrow().is_ok_and(|app| {
            crate::physical_key::observes_focused_button(
                &**app,
                &host.ui.items[control.index].kind,
                code,
            )
        })
    });
    observes && !has_composition(child)
}

/// The menu key and Shift+F10 on a focused control. See [`crate::menu_key`].
unsafe fn menu_key(hwnd: HWND, msg: &MSG, modifiers: Modifiers) -> bool {
    let virtual_key = msg.wParam as u16;
    let pressed = matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN);
    crate::menu_key::key(
        u32::from(virtual_key),
        pressed,
        pressed && msg.lParam & (1 << 30) != 0,
        crate::menu_key::requests(virtual_key == VK_APPS, virtual_key == VK_F10, modifiers),
        || right_click_control(hwnd, msg.hwnd),
    )
}

/// A right click in the middle of the focused control, unless it is a text
/// editor, which has the system's menu, or the keys are raw.
unsafe fn right_click_control(hwnd: HWND, child: HWND) -> bool {
    if INPUT.with(|s| s.borrow().is_none())
        || crate::raw_keyboard::applied()
        || child.is_null()
        || child == hwnd
        || child != GetFocus()
        || !scroll::owns(hwnd, child)
        || menu::editor(child).is_some()
        || !HOST.with(|slot| {
            slot.try_borrow()
                .is_ok_and(|slot| slot.as_ref().is_some_and(|host| !host.ui.raw_keyboard))
        })
    {
        return false;
    }
    let mut rect = RECT::default();
    if GetClientRect(child, &mut rect) == 0 {
        return false;
    }
    let mut at = POINT {
        x: rect.right / 2,
        y: rect.bottom / 2,
    };
    MapWindowPoints(child, hwnd, &mut at, 1);
    let scale = f64::from(window_dpi(hwnd)) / 96.;
    let (x, y) = (f64::from(at.x) / scale, f64::from(at.y) / scale);
    crate::menu_key::right_click([x.round() as i32, y.round() as i32], |kind| {
        if let PointerKind::Down(_) = kind {
            detail(|app| app.click_count(1));
        }
        emit(
            hwnd,
            WindowEvent::Pointer {
                x,
                y,
                kind,
                modifiers: Modifiers::default(),
            },
            false,
        )
    })
}

/// The secondary or middle button on a native button or choice of the window.
/// Such a control is a child window, which would keep it. The application hears
/// it, as on the other systems. A text editor keeps it for the system's menu
/// and paste.
unsafe fn button_on_control(hwnd: HWND, msg: &MSG) -> bool {
    matches!(
        msg.message,
        WM_RBUTTONDOWN
            | WM_RBUTTONDBLCLK
            | WM_RBUTTONUP
            | WM_MBUTTONDOWN
            | WM_MBUTTONDBLCLK
            | WM_MBUTTONUP
    ) && msg.hwnd != hwnd
        && scroll::owns(hwnd, msg.hwnd)
        && menu::editor(msg.hwnd).is_none()
}

/// The wheel over a button or choice, which does not use it. Windows sends it
/// to the control under the pointer. Editors, trees and lists keep it.
unsafe fn wheel_on_control(hwnd: HWND, msg: &MSG) -> bool {
    matches!(msg.message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL)
        && msg.hwnd != hwnd
        && scroll::owns(hwnd, msg.hwnd)
        && HOST.with(|slot| {
            let Ok(slot) = slot.try_borrow() else {
                return false;
            };
            let Some(host) = slot.as_ref() else {
                return false;
            };
            let child = host.children.iter().find(|child| child.hwnd == msg.hwnd);
            child.is_some_and(|child| {
                matches!(
                    host.ui.items[child.index].kind,
                    Kind::Btn(_) | Kind::Check(_) | Kind::Switch(_) | Kind::Radio { .. }
                )
            })
        })
}

#[derive(PartialEq)]
enum ButtonPress {
    Native,
    Window,
    Reorder,
}

unsafe fn button_press(hwnd: HWND, msg: &MSG) -> Option<ButtonPress> {
    if !matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)
        || msg.hwnd == hwnd
        || !scroll::owns(hwnd, msg.hwnd)
    {
        return None;
    }
    HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let i = host.children.iter().find(|c| c.hwnd == msg.hwnd)?.index;
        let item = &host.ui.items[i];
        if !matches!(item.kind, Kind::Btn(_)) {
            return None;
        }
        if host.ui.uses_window_press(i) {
            return Some(ButtonPress::Window);
        }
        // Reorder takes capture at the root immediately. There will be no
        // move on the button itself to start the usual drag-from-button path.
        if host.ui.is_enabled(i)
            && host.ui.gestures.iter().any(
                |g| matches!(g, Gesture::Reorder { targets, .. } if targets.contains(&item.action)),
            )
        {
            return Some(ButtonPress::Reorder);
        }
        Some(ButtonPress::Native)
    })
}

/// Capture at the root HWND, since rendering during a press can destroy
/// both the button and its scroll area.
fn window_press(msg: &MSG, starts: bool) -> bool {
    let kind = match msg.message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => PointerKind::Down(0),
        WM_MOUSEMOVE => PointerKind::Move,
        WM_LBUTTONUP => PointerKind::Up(0),
        _ => return false,
    };
    INPUT.with_borrow_mut(|slot| {
        slot.as_mut().is_some_and(|input| {
            if starts {
                input.pressed = None;
            }
            input.window_press.route(kind, starts)
        })
    })
}

/// A press that leaves its button is a drag of the application, as over the
/// rest of the window. The button keeps a press that stays on it and is not
/// clicked by one that left. Returns where the drag began.
unsafe fn drag_from_button(hwnd: HWND, msg: &MSG, button: bool) -> Option<POINT> {
    let at = POINT {
        x: msg.lParam as i16 as i32,
        y: (msg.lParam >> 16) as i16 as i32,
    };
    match msg.message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            INPUT.with(|s| {
                if let Some(input) = s.borrow_mut().as_mut() {
                    input.pressed = button.then_some((msg.hwnd, at));
                }
            });
            None
        }
        WM_MOUSEMOVE => {
            let (control, from) = INPUT.with(|s| s.borrow().as_ref()?.pressed)?;
            if control != msg.hwnd || msg.wParam & 0x1 == 0 {
                INPUT.with(|s| s.borrow_mut().as_mut().unwrap().pressed = None);
                return None;
            }
            let mut client = RECT::default();
            GetClientRect(control, &mut client);
            if (0..client.right).contains(&at.x) && (0..client.bottom).contains(&at.y) {
                return None;
            }
            // Taking the capture lets go of the button without a click.
            SetCapture(hwnd);
            INPUT.with(|s| {
                let mut slot = s.borrow_mut();
                let input = slot.as_mut().unwrap();
                input.pressed = None;
                input.buttons |= 1;
            });
            let mut from = from;
            MapWindowPoints(control, hwnd, &mut from, 1);
            Some(from)
        }
        WM_LBUTTONUP => {
            INPUT.with(|s| {
                if let Some(input) = s.borrow_mut().as_mut() {
                    input.pressed = None;
                }
            });
            None
        }
        _ => None,
    }
}

/// The pointer over a control of the window, which also gets the message. A held
/// button belongs to the control.
unsafe fn pointer_on_control(hwnd: HWND, msg: &MSG) -> bool {
    const BUTTONS: usize = 0x1 | 0x2 | 0x10 | 0x20 | 0x40;
    (msg.message == WM_MOUSELEAVE || (msg.message == WM_MOUSEMOVE && msg.wParam & BUTTONS == 0))
        && msg.hwnd != hwnd
        && scroll::owns(hwnd, msg.hwnd)
}

/// Whether the pointer is still over the content of the window, also over one
/// of its controls.
unsafe fn over_content(hwnd: HWND) -> bool {
    let mut point = POINT::default();
    if GetCursorPos(&mut point) == 0 {
        return false;
    }
    let under = WindowFromPoint(point);
    if under.is_null() || GetAncestor(under, GA_ROOT) != hwnd {
        return false;
    }
    let at = ((point.y << 16) | (point.x & 0xffff)) as LPARAM;
    under != hwnd || SendMessageW(hwnd, WM_NCHITTEST, 0, at) == HTCLIENT as LRESULT
}

pub(super) unsafe fn input(hwnd: HWND, msg: &MSG) -> bool {
    let key = matches!(
        msg.message,
        WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP
    );
    let scan = ((msg.lParam >> 16) & 0x1ff) as u16;
    let code = key.then(|| crate::physical_key::windows(msg.wParam, scan));
    let modifiers = Modifiers {
        shift: GetKeyState(i32::from(VK_SHIFT)) < 0,
        control: GetKeyState(i32::from(VK_CONTROL)) < 0,
        alt: GetKeyState(i32::from(VK_MENU)) < 0,
        meta: GetKeyState(i32::from(VK_LWIN)) < 0 || GetKeyState(i32::from(VK_RWIN)) < 0,
    };
    if key && menu_key(hwnd, msg, modifiers) {
        return true;
    }
    // The background and labels of a scroll area are a part of the window.
    let area = !key && scroll::is_area(msg.hwnd);
    let wheel = matches!(msg.message, WM_MOUSEWHEEL | WM_MOUSEHWHEEL);
    let press = button_press(hwnd, msg);
    let routed = window_press(msg, press == Some(ButtonPress::Window));
    if !routed && let Some(from) = drag_from_button(hwnd, msg, press == Some(ButtonPress::Native)) {
        let scale = f64::from(window_dpi(hwnd)) / 96.;
        let mut to = POINT {
            x: msg.lParam as i16 as i32,
            y: (msg.lParam >> 16) as i16 as i32,
        };
        MapWindowPoints(msg.hwnd, hwnd, &mut to, 1);
        for (at, kind) in [(from, PointerKind::Down(0)), (to, PointerKind::Move)] {
            emit(
                hwnd,
                WindowEvent::Pointer {
                    x: f64::from(at.x) / scale,
                    y: f64::from(at.y) / scale,
                    kind,
                    modifiers,
                },
                false,
            );
        }
        return true;
    }
    let shared = !area && !routed && pointer_on_control(hwnd, msg);
    let passed = routed
        || press == Some(ButtonPress::Reorder)
        || shared
        || button_on_control(hwnd, msg)
        || wheel_on_control(hwnd, msg);
    if INPUT.with(|s| s.borrow().is_none()) && !(key && late_keys::observes())
        || (msg.hwnd != hwnd
            && !area
            && !passed
            && !code.is_some_and(|code| focused_button_key(hwnd, msg, code)))
    {
        return false;
    }
    if let Some(code) = code {
        let pressed = matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN);
        let value = text_input::key_value(msg.wParam as u16, scan);
        detail(|app| app.key_value(value.as_deref()));
        return emit(
            hwnd,
            WindowEvent::Key {
                code,
                pressed,
                repeat: pressed && msg.lParam & (1 << 30) != 0,
                modifiers,
            },
            false,
        );
    }

    let point = |bits: isize| POINT {
        x: bits as i16 as i32,
        y: (bits >> 16) as i16 as i32,
    };
    let mut pt = point(msg.lParam);
    // The wheel has a position on the screen.
    if (passed || area) && !wheel {
        MapWindowPoints(msg.hwnd, hwnd, &mut pt, 1);
    }
    let kind = match msg.message {
        WM_MOUSEMOVE => {
            INPUT.with(|s| {
                let mut borrow = s.borrow_mut();
                let input = borrow.as_mut().unwrap();
                // `pointer::message` tracks the controls.
                if !input.tracking && !shared {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: msg.hwnd,
                        dwHoverTime: 0,
                    };
                    input.tracking = TrackMouseEvent(&mut track) != 0;
                }
            });
            PointerKind::Move
        }
        WM_MOUSELEAVE => {
            if !shared {
                INPUT.with(|s| s.borrow_mut().as_mut().unwrap().tracking = false);
            }
            if over_content(hwnd) {
                return false;
            }
            pt = msg.pt;
            ScreenToClient(hwnd, &mut pt);
            PointerKind::Leave
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => PointerKind::Down(0),
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => PointerKind::Down(1),
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => PointerKind::Down(2),
        WM_XBUTTONDOWN | WM_XBUTTONDBLCLK => {
            PointerKind::Down(if msg.wParam >> 16 == 1 { 3 } else { 4 })
        }
        WM_LBUTTONUP => PointerKind::Up(0),
        WM_MBUTTONUP => PointerKind::Up(1),
        WM_RBUTTONUP => PointerKind::Up(2),
        WM_XBUTTONUP => PointerKind::Up(if msg.wParam >> 16 == 1 { 3 } else { 4 }),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            ScreenToClient(hwnd, &mut pt);
            let lines = f64::from((msg.wParam >> 16) as i16) / 120.;
            let (dx, dy) = if msg.message == WM_MOUSEWHEEL {
                (0., -lines)
            } else {
                (lines, 0.)
            };
            PointerKind::Scroll {
                dx,
                dy,
                lines: true,
            }
        }
        _ => return false,
    };
    let dpi = window_dpi(hwnd);
    if routed && kind == PointerKind::Down(0) {
        // Map the point first. A focus change may itself prompt a redraw.
        INPUT.with_borrow_mut(|slot| slot.as_mut().unwrap().buttons |= 1);
        SetCapture(hwnd);
        SetFocus(msg.hwnd);
    }
    if let PointerKind::Down(button) = kind
        && let Some(count) = INPUT.with(|s| {
            let mut input = s.borrow_mut();
            let state = &mut input.as_mut()?.text;
            Some(text_input::click_count(
                state, button, msg.time, msg.pt, dpi,
            ))
        })
    {
        detail(|app| app.click_count(count));
    }
    let scale = f64::from(dpi) / 96.;
    let menus = menu::opened();
    let handled = emit(
        hwnd,
        WindowEvent::Pointer {
            x: f64::from(pt.x) / scale,
            y: f64::from(pt.y) / scale,
            kind,
            modifiers,
        },
        false,
    );
    match kind {
        // A menu shown for this press has taken its release, so a capture
        // would swallow the next click.
        PointerKind::Down(button) if !routed && handled && menu::opened() == menus => {
            INPUT.with(|s| s.borrow_mut().as_mut().unwrap().buttons |= 1 << button);
            SetCapture(hwnd);
        }
        PointerKind::Up(button) => {
            let release = INPUT.with(|s| {
                let mut slot = s.borrow_mut();
                let buttons = &mut slot.as_mut().unwrap().buttons;
                let before = *buttons;
                *buttons &= !(1 << button);
                before != 0 && *buttons == 0
            });
            // A consumed up skips pointer::message. Releasing capture also
            // cancels the pending reorder through WM_CAPTURECHANGED.
            if release || (handled && button == 0 && pointer::holds_reorder(hwnd)) {
                ReleaseCapture();
            }
        }
        _ => {}
    }
    routed || (handled && !shared)
}

pub(super) unsafe fn monitors() -> Vec<Monitor> {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe extern "system" fn collect(id: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        let list = &mut *(data as *mut Vec<Monitor>);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(id, &mut info) != 0 {
            let (mut dx, mut dy) = (96, 96);
            if GetDpiForMonitor(id, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) < 0 {
                dx = 96;
            }
            let rect = |r: RECT| [r.left, r.top, r.right - r.left, r.bottom - r.top];
            list.push(Monitor {
                id: id as i64,
                bounds: rect(info.rcMonitor),
                work_area: rect(info.rcWork),
                primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                scale: dx as f32 / 96.,
            });
        }
        1
    }
    let mut list: Vec<Monitor> = Vec::new();
    EnumDisplayMonitors(
        null_mut(),
        null(),
        Some(collect),
        (&mut list as *mut Vec<Monitor>) as LPARAM,
    );
    list
}
pub(super) unsafe fn place(hwnd: HWND, bounds: [i32; 4]) {
    // Physical pixels, as the bounds are.
    let scale = f64::from(window_dpi(hwnd)) / 96.;
    let [x, y, w, h] = crate::limits::raise(bounds, scale);
    use windows_sys::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let extended = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    let titled = chrome::extended(hwnd);
    // Recompute decoration thickness after crossing into a different DPI.
    let dpi = window_dpi(hwnd);
    for pass in 0..2 {
        let current = window_dpi(hwnd);
        if pass != 0 && current == dpi {
            break;
        }
        frame.left = 0;
        frame.top = 0;
        frame.right = w;
        frame.bottom = h;
        let menu = i32::from(!titled && !GetMenu(hwnd).is_null());
        if AdjustWindowRectExForDpi(&mut frame, style, menu, extended, current) == 0 {
            return;
        }
        if titled {
            frame.top = 0;
        }
        if SetWindowPos(
            hwnd,
            null_mut(),
            x.saturating_add(frame.left),
            y.saturating_add(frame.top),
            frame.right - frame.left,
            frame.bottom - frame.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) == 0
        {
            return;
        }
    }
    geometry(hwnd);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    struct Model(Rc<Cell<f64>>, Rc<Cell<usize>>);
    impl Application for Model {
        fn title(&self) -> &str {
            "Wheel"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn observes_window_events(&self) -> bool {
            true
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            if let WindowEvent::Pointer {
                kind: PointerKind::Scroll { dy, .. },
                x,
                y,
                ..
            } = event
            {
                assert!((x - 30.).abs() < 1. && (y - 30.).abs() < 1., "{x} {y}");
                self.0.set(self.0.get() + dy);
                return true;
            }
            if let WindowEvent::Pointer {
                kind: PointerKind::Move,
                x,
                y,
                ..
            } = event
            {
                assert!((x - 30.).abs() < 1. && (y - 30.).abs() < 1., "{x} {y}");
                self.1.set(self.1.get() + 1);
                return true;
            }
            false
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.button(
                [20, 20, 100, 40],
                "Tab",
                Action::none().id("tab"),
                Button::Plain,
            );
            ui.text_area([20, 80, 100, 60], "Notes", "notes");
            ui
        }
    }

    #[test]
    fn the_application_hears_the_wheel_over_a_button() {
        let turned = Rc::new(Cell::new(0.));
        super::super::with_window(Model(turned.clone(), Rc::default()), false, |hwnd| unsafe {
            let (scale, children) = HOST.with(|slot| {
                let slot = slot.borrow();
                let host = slot.as_ref().unwrap();
                let children: Vec<HWND> = host.children.iter().map(|child| child.hwnd).collect();
                (host.scale, children)
            });
            let px = |n: f64| (n * scale).round() as i32;
            let mut pt = POINT {
                x: px(30.),
                y: px(30.),
            };
            ClientToScreen(hwnd, &mut pt);
            let mut turn = MSG {
                hwnd: children[0],
                message: WM_MOUSEWHEEL,
                wParam: (-120_i32 as usize & 0xffff) << 16,
                lParam: ((pt.y << 16) | (pt.x & 0xffff)) as isize,
                pt,
                ..Default::default()
            };
            assert!(input(hwnd, &turn));
            assert_eq!(turned.get(), 1.);
            // An editor turns its own text.
            turn.hwnd = children[1];
            assert!(!input(hwnd, &turn));
            assert_eq!(turned.get(), 1.);
        });
    }

    #[test]
    fn the_application_and_a_button_both_hear_the_pointer_over_it() {
        let moved = Rc::new(Cell::new(0));
        super::super::with_window(Model(Rc::default(), moved.clone()), false, |hwnd| unsafe {
            let (scale, button) = HOST.with(|slot| {
                let slot = slot.borrow();
                let host = slot.as_ref().unwrap();
                (host.scale, host.children[0].hwnd)
            });
            let at = (10. * scale).round() as i32;
            let mut over = MSG {
                hwnd: button,
                message: WM_MOUSEMOVE,
                lParam: ((at << 16) | at) as isize,
                ..Default::default()
            };
            assert!(!input(hwnd, &over), "the button gets it too");
            assert_eq!(moved.get(), 1);
            // A press that began on the button stays with it.
            over.wParam = 1;
            assert!(!input(hwnd, &over));
            assert_eq!(moved.get(), 1);
        });
    }
}
