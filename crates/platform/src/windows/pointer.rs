use super::*;
use crate::pointer::{Event, Pointer};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT,
    TrackMouseEvent, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

// The first down was consumed by the popup, not the underlying HWND.
const DISMISSED_ON: Field<std::cell::Cell<HWND>> = Field::new(|state| &state.dismissed_on);
const POINTER: Field<RefCell<Pointer>> = Field::new(|state| &state.pointer);

pub(super) unsafe fn holds_reorder(hwnd: HWND) -> bool {
    GetCapture() == hwnd && POINTER.with_borrow(Pointer::reordering)
}

pub(super) fn cancel() {
    DISMISSED_ON.with(|cell| cell.set(null_mut()));
    POINTER.with(|p| *p.borrow_mut() = Pointer::default());
}

pub(super) unsafe fn message(hwnd: HWND, msg: &MSG) -> bool {
    if msg.message == WM_LBUTTONDOWN && bars::is_thumb(msg.hwnd) {
        return false;
    }
    let event = match msg.message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => Event::Down,
        WM_LBUTTONUP => Event::Up,
        WM_MOUSEMOVE | WM_MOUSELEAVE => Event::Move,
        WM_MOUSEWHEEL => Event::Wheel(-f64::from((msg.wParam >> 16) as i16) / 120.),
        _ => return false,
    };
    let mut point = msg.pt;
    if msg.message == WM_MOUSELEAVE {
        GetCursorPos(&mut point);
    }
    ScreenToClient(hwnd, &mut point);
    // Another window can cover the place where the pointer left this one.
    let left = msg.message == WM_MOUSELEAVE && looks::pointer_in(hwnd).is_none();
    let update = HOST.with(|host| {
        let Ok(mut borrow) = host.try_borrow_mut() else {
            return None;
        };
        let host = borrow.as_mut()?;
        let x = (f64::from(point.x) / host.scale).floor() as i32;
        let y = (f64::from(point.y) / host.scale).floor() as i32;
        let (w, h) = host.app.get_mut().size();
        let inside = x >= 0 && x < w && y >= 0 && y < h;
        let event = if !inside {
            match event {
                Event::Down | Event::Wheel(_) => return None,
                Event::Move => Event::Leave,
                other => other,
            }
        } else {
            event
        };
        if matches!(event, Event::Move | Event::Leave) {
            host.hover((inside && !left).then_some((x, y)));
        }
        let update = POINTER.with(|p| {
            let mut pointer = p.borrow_mut();
            if matches!(event, Event::Down) {
                let down = |key: u16| GetKeyState(i32::from(key)) < 0;
                let modifiers = onbit_core::Modifiers {
                    shift: down(VK_SHIFT),
                    control: down(VK_CONTROL),
                    alt: down(VK_MENU),
                    meta: down(VK_LWIN) || down(VK_RWIN),
                };
                let double = msg.message == WM_LBUTTONDBLCLK;
                pointer.pressing(modifiers, if double { 2 } else { 1 });
            }
            pointer.update(&host.ui, event, x, y)
        });
        Some(update)
    });
    if let Some(action) = update.as_ref().and_then(|u| u.action.as_ref()) {
        dispatch_event(hwnd, action);
    }
    if msg.message == WM_MOUSEMOVE {
        let mut leave = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: msg.hwnd,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut leave);
    }
    let handled = update.as_ref().is_some_and(|u| u.consume);
    if matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
        let previous = DISMISSED_ON.with(|cell| cell.replace(null_mut()));
        if handled && !POINTER.with_borrow(Pointer::tracking) {
            DISMISSED_ON.with(|cell| cell.set(msg.hwnd));
        } else if !handled
            && msg.message == WM_LBUTTONDBLCLK
            && ((previous == msg.hwnd && !previous.is_null()) || drawn_button(msg.hwnd))
        {
            // An owner-drawn button reports the second of two quick clicks as a
            // double click only. Give it a down, so that it is a click as well.
            SendMessageW(msg.hwnd, WM_LBUTTONDOWN, msg.wParam, msg.lParam);
            return true;
        }
    }
    // An outside click closes a picker on mouse-down. It has no tracked
    // press, so its mouse-up will not be consumed by the drag handler.
    if handled
        && matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)
        && POINTER.with_borrow(Pointer::tracking)
    {
        // A scroll area itself does not take the focus.
        let blur = update.as_ref().is_some_and(|u| u.blur);
        SetFocus(if blur || scroll::is_area(msg.hwnd) {
            hwnd
        } else {
            msg.hwnd
        });
        SetCapture(hwnd);
    }
    if handled && msg.message == WM_LBUTTONUP && GetCapture() == hwnd {
        ReleaseCapture();
    }
    handled
}

unsafe fn drawn_button(hwnd: HWND) -> bool {
    owner_drawn(hwnd)
        && HOST.with(|slot| {
            slot.try_borrow().is_ok_and(|slot| {
                slot.as_ref()
                    .is_some_and(|host| focus::is_button(host, hwnd))
            })
        })
}
