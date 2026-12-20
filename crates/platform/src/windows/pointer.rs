use super::*;
use crate::pointer::{Event, Pointer};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};

thread_local! {
    static POINTER: RefCell<Pointer> = RefCell::new(Pointer::default());
}

pub(super) fn cancel() {
    POINTER.with(|p| *p.borrow_mut() = Pointer::default());
}

pub(super) unsafe fn message(hwnd: HWND, msg: &MSG) -> bool {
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
    let update = HOST.with(|host| {
        let Ok(mut borrow) = host.try_borrow_mut() else {
            return None;
        };
        let host = borrow.as_mut()?;
        let x = (f64::from(point.x) / host.scale).floor() as i32;
        let y = (f64::from(point.y) / host.scale).floor() as i32;
        let (w, h) = host.app.size();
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
        let update = POINTER.with(|p| p.borrow_mut().update(&host.ui, event, x, y));
        if let Some(action) = update.action.as_deref() {
            host.dispatch_event(hwnd, action);
        }
        Some(update)
    });
    if msg.message == WM_MOUSEMOVE {
        let mut leave = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: msg.hwnd,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut leave);
    }
    let handled = update.is_some_and(|u| u.consume);
    // An outside click closes a picker on mouse-down. It has no tracked
    // press, so its mouse-up will not be consumed by the drag handler.
    if handled
        && matches!(msg.message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK)
        && POINTER.with_borrow(Pointer::tracking)
    {
        SetFocus(msg.hwnd);
        SetCapture(hwnd);
    }
    if handled && msg.message == WM_LBUTTONUP && GetCapture() == hwnd {
        ReleaseCapture();
    }
    handled
}
