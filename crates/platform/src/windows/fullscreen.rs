use super::*;

const APPLY_PENDING: u32 = WM_APP + 33;
const FRAME_STYLES: u32 = WS_OVERLAPPEDWINDOW;

#[derive(Clone, Copy)]
struct Restore {
    style: u32,
    placement: WINDOWPLACEMENT,
}

#[derive(Default)]
pub(super) struct State {
    restore: Option<Restore>,
    pending: Option<WindowMode>,
    changing: bool,
}

const STATE: Field<RefCell<State>> = Field::new(|window| &window.fullscreen);

pub(super) fn active() -> bool {
    STATE.with(|state| state.borrow().restore.is_some())
}

pub(super) fn changing() -> bool {
    STATE.with(|state| state.borrow().changing)
}

pub(super) unsafe fn start(hwnd: HWND) {
    change(hwnd, WindowMode::Fullscreen, true);
}

pub(super) unsafe fn request(hwnd: HWND, mode: WindowMode) {
    STATE.with(|state| state.borrow_mut().pending = Some(mode));
    apply_pending(hwnd);
}

pub(super) unsafe fn apply_pending(hwnd: HWND) {
    // Preserve a tray-hidden or minimized window until it is shown again.
    if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 && !changing() {
        let mode = STATE.with(|state| state.borrow_mut().pending.take());
        if let Some(mode) = mode {
            change(hwnd, mode, false);
        }
    }
}

unsafe fn change(hwnd: HWND, mode: WindowMode, primary: bool) {
    let restore = STATE.with(|state| state.borrow().restore);
    if restore.is_some() == (mode == WindowMode::Fullscreen) {
        return;
    }
    STATE.with(|state| state.borrow_mut().changing = true);
    let applied = match restore {
        Some(saved) => leave(hwnd, &saved).then_some(None),
        None => {
            menu::show(hwnd, false);
            enter(hwnd, primary).map(Some)
        }
    };
    // Back in a window, or the change to fullscreen failed.
    if mode == WindowMode::Windowed || applied.is_none() {
        menu::show(hwnd, true);
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.changing = false;
        if let Some(restore) = applied {
            state.restore = restore;
        }
    });
    if applied.is_some() {
        events::mode_changed(hwnd, mode);
    } else {
        events::geometry(hwnd);
    }
}

unsafe fn enter(hwnd: HWND, primary: bool) -> Option<Restore> {
    let bounds = display_bounds(hwnd, primary)?;
    let mut placement = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    if GetWindowPlacement(hwnd, &mut placement) == 0 {
        return None;
    }
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32 & FRAME_STYLES;
    let restore = Restore { style, placement };
    if IsZoomed(hwnd) != 0 {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    if change_style(hwnd, 0) && position(hwnd, bounds, SWP_FRAMECHANGED) {
        return Some(restore);
    }
    // Roll back changes made before a failed native call.
    restore.apply(hwnd);
    None
}

unsafe fn leave(hwnd: HWND, restore: &Restore) -> bool {
    if restore.apply(hwnd) {
        return true;
    }
    change_style(hwnd, 0);
    if let Some(bounds) = display_bounds(hwnd, false) {
        position(hwnd, bounds, SWP_FRAMECHANGED);
    }
    false
}

impl Restore {
    unsafe fn apply(&self, hwnd: HWND) -> bool {
        let mut placement = self.placement;
        if IsWindowVisible(hwnd) == 0 {
            placement.showCmd = SW_HIDE as u32;
        } else if placement.showCmd == SW_SHOWNORMAL as u32 {
            placement.showCmd = SW_SHOWNOACTIVATE as u32;
        }
        change_style(hwnd, self.style)
            && SetWindowPlacement(hwnd, &placement) != 0
            && SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
            ) != 0
    }
}

unsafe fn change_style(hwnd: HWND, frame: u32) -> bool {
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    SetLastError(0);
    SetWindowLongW(hwnd, GWL_STYLE, ((style & !FRAME_STYLES) | frame) as i32) != 0
        || GetLastError() == 0
}

unsafe fn display_bounds(hwnd: HWND, primary: bool) -> Option<RECT> {
    let monitor = if primary {
        MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
    } else {
        MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
    };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    (GetMonitorInfoW(monitor, &mut info) != 0).then_some(info.rcMonitor)
}

unsafe fn position(hwnd: HWND, rect: RECT, flags: u32) -> bool {
    SetWindowPos(
        hwnd,
        null_mut(),
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
        flags | SWP_NOACTIVATE | SWP_NOZORDER,
    ) != 0
}

pub(super) unsafe fn message(hwnd: HWND, message: u32) -> Option<LRESULT> {
    match message {
        APPLY_PENDING => {
            apply_pending(hwnd);
            Some(0)
        }
        WM_SHOWWINDOW | WM_SIZE => {
            if STATE.with(|state| state.borrow().pending.is_some()) {
                PostMessageW(hwnd, APPLY_PENDING, 0, 0);
            }
            None
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            if changing() {
                return Some(0);
            }
            if STATE.with(|state| state.borrow().restore.is_some()) && IsIconic(hwnd) == 0 {
                STATE.with(|state| state.borrow_mut().changing = true);
                if let Some(bounds) = display_bounds(hwnd, false) {
                    position(hwnd, bounds, 0);
                }
                STATE.with(|state| state.borrow_mut().changing = false);
                events::geometry(hwnd);
                return Some(0);
            }
            None
        }
        WM_DESTROY => {
            STATE.with(|state| *state.borrow_mut() = State::default());
            None
        }
        _ => None,
    }
}
