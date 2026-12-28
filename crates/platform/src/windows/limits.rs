//! Size limits of the window. The system enforces the minimum while the user
//! drags a border. Styles and sizes change from the message loop.
use super::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;

const APPLY: u32 = WM_APP + 45;
/// What a resizable window has.
const RESIZE_STYLES: u32 = WS_THICKFRAME | WS_MAXIMIZEBOX;

pub(super) unsafe fn schedule(hwnd: HWND) {
    PostMessageW(hwnd, APPLY, 0, 0);
}

unsafe fn min_pixels(hwnd: HWND) -> Option<[i32; 2]> {
    let (w, h) = crate::limits::current()?.min_size?;
    let scale = f64::from(GetDpiForWindow(hwnd).max(96)) / 96.;
    Some([w, h].map(|v| (f64::from(v) * scale).round() as i32))
}

/// Size of the client area and of everything around it.
unsafe fn sizes(hwnd: HWND) -> ([i32; 2], [i32; 2]) {
    let (mut outer, mut client) = (RECT::default(), RECT::default());
    GetWindowRect(hwnd, &mut outer);
    GetClientRect(hwnd, &mut client);
    let size = [client.right, client.bottom];
    let around = [
        outer.right - outer.left - client.right,
        outer.bottom - outer.top - client.bottom,
    ];
    (size, around)
}

unsafe fn resize_client(hwnd: HWND, size: [i32; 2]) {
    let (current, around) = sizes(hwnd);
    if current != size {
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            size[0] + around[0],
            size[1] + around[1],
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

/// Minimized, maximized and fullscreen windows keep their frame.
unsafe fn normal(hwnd: HWND) -> bool {
    !fullscreen::active() && !fullscreen::changing() && IsIconic(hwnd) == 0 && IsZoomed(hwnd) == 0
}

/// Run while the host is free, so that the new size reaches the application.
pub(super) unsafe fn apply(hwnd: HWND) {
    let Some(limits) = crate::limits::current() else {
        return;
    };
    if !normal(hwnd) {
        return;
    }
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let wanted = if limits.resizable {
        style | RESIZE_STYLES
    } else {
        style & !RESIZE_STYLES
    };
    if wanted != style {
        let (client, _) = sizes(hwnd);
        SetWindowLongW(hwnd, GWL_STYLE, wanted as i32);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
        // The borders differ, the content does not.
        resize_client(hwnd, client);
        InvalidateRect(hwnd, null(), 0);
    }
    if let Some([w, h]) = min_pixels(hwnd) {
        let ([width, height], _) = sizes(hwnd);
        resize_client(hwnd, [width.max(w), height.max(h)]);
    }
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    match msg {
        APPLY => {
            apply(hwnd);
            Some(0)
        }
        WM_SIZING if normal(hwnd) && lp != 0 => {
            let aspect = crate::limits::aspect()?;
            let limits = crate::limits::current()?;
            let edge = wp as u32;
            let scale = f64::from(GetDpiForWindow(hwnd).max(96)) / 96.;
            // WM_SIZING supplies a writable outer rectangle in screen pixels.
            let rect = &mut *(lp as *mut RECT);
            let ([cw, ch], [x, y]) = sizes(hwnd);
            let w = rect.right - rect.left - x;
            let h = rect.bottom - rect.top - y;
            let from_width = match edge {
                WMSZ_LEFT | WMSZ_RIGHT => true,
                WMSZ_TOP | WMSZ_BOTTOM => false,
                WMSZ_TOPLEFT | WMSZ_TOPRIGHT | WMSZ_BOTTOMLEFT | WMSZ_BOTTOMRIGHT => {
                    w.abs_diff(cw) >= h.abs_diff(ch)
                }
                _ => return None,
            };
            let [w, h] = limits.constrain(aspect, [w, h], scale, from_width);
            let width = w.saturating_add(x);
            let height = h.saturating_add(y);
            // Keep the corner opposite the dragged one stationary.
            if matches!(edge, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT) {
                rect.left = rect.right.saturating_sub(width);
            } else {
                rect.right = rect.left.saturating_add(width);
            }
            if matches!(edge, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT) {
                rect.top = rect.bottom.saturating_sub(height);
            } else {
                rect.bottom = rect.top.saturating_add(height);
            }
            Some(1)
        }
        WM_GETMINMAXINFO if normal(hwnd) => {
            let [w, h] = min_pixels(hwnd)?;
            DefWindowProcW(hwnd, msg, wp, lp);
            let info = &mut *(lp as *mut MINMAXINFO);
            let (_, around) = sizes(hwnd);
            info.ptMinTrackSize.x = info.ptMinTrackSize.x.max(w + around[0]);
            info.ptMinTrackSize.y = info.ptMinTrackSize.y.max(h + around[1]);
            Some(0)
        }
        // Back from maximized or fullscreen with limits that changed meanwhile.
        WM_SIZE if wp == SIZE_RESTORED as usize && crate::limits::current().is_some() => {
            schedule(hwnd);
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    struct Model(Rc<Cell<WindowLimits>>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn window_limits(&self) -> WindowLimits {
            self.0.get()
        }
        fn title(&self) -> &str {
            "Limits"
        }
        fn size(&self) -> (i32, i32) {
            (320, 240)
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

    #[test]
    fn a_window_grows_to_its_minimum_and_loses_its_resize_frame() {
        let limits = Rc::new(Cell::new(WindowLimits::new().min_size(400, 300)));
        with_window(Model(limits.clone()), false, |hwnd| unsafe {
            let at_least = |w: i32, h: i32| {
                let scale = f64::from(GetDpiForWindow(hwnd)) / 96.;
                let ([width, height], _) = sizes(hwnd);
                width >= (f64::from(w) * scale).round() as i32
                    && height >= (f64::from(h) * scale).round() as i32
            };
            let style = || GetWindowLongW(hwnd, GWL_STYLE) as u32 & RESIZE_STYLES;
            assert!(at_least(400, 300));
            assert_eq!(style(), RESIZE_STYLES);
            // A programmatic size cannot go below the minimum either.
            resize_client(hwnd, [100, 100]);
            assert!(at_least(400, 300));
            limits.set(WindowLimits::new().min_size(500, 360).resizable(false));
            assert!(crate::limits::read(&Model(limits.clone())));
            let ([width, _], _) = sizes(hwnd);
            apply(hwnd);
            assert_eq!(style(), 0);
            assert!(at_least(500, 360));
            assert!(sizes(hwnd).0[0] >= width);
            limits.set(WindowLimits::new());
            assert!(crate::limits::read(&Model(limits.clone())));
            let size = sizes(hwnd).0;
            apply(hwnd);
            assert_eq!(style(), RESIZE_STYLES);
            assert_eq!(sizes(hwnd).0, size);
        });
    }
}
