//! A popup follows the scale of the display that shows it. It is owned by a
//! window of another DPI awareness in applications whose root window does not
//! observe events, and it cannot rely on WM_DPICHANGED there. Display and
//! setting changes reach every top level window, so they are checked as well.
use super::*;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_PER_MONITOR_AWARE, GetAwarenessFromDpiAwarenessContext, GetDpiForMonitor,
    GetThreadDpiAwarenessContext, GetWindowDpiAwarenessContext, MDT_EFFECTIVE_DPI,
};

/// Posted so that the other handlers of the change run first.
const SYNC: u32 = WM_APP + 37;

/// Whether coordinates on this thread are physical pixels of each display.
pub(super) unsafe fn per_monitor() -> bool {
    GetAwarenessFromDpiAwarenessContext(GetThreadDpiAwarenessContext())
        == DPI_AWARENESS_PER_MONITOR_AWARE
}

/// The DPI of the display that shows most of a window. A window that is not
/// per monitor aware is stretched to it, whatever DPI the window reports.
pub(super) unsafe fn display_dpi(hwnd: HWND) -> Option<u32> {
    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let (mut x, mut y) = (0, 0);
    (GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) >= 0 && x != 0).then_some(x)
}

/// The DPI to lay out the current window with, if it is a per monitor popup.
pub(super) unsafe fn dpi(hwnd: HWND) -> Option<u32> {
    let aware = GetAwarenessFromDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd));
    if crate::frame::popup().is_none() || aware != DPI_AWARENESS_PER_MONITOR_AWARE {
        return None;
    }
    display_dpi(hwnd)
}

unsafe fn move_to(hwnd: HWND, [x, y, w, h]: [i32; 4]) {
    SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
}

/// Lay out the current popup again if its display now has another scale.
unsafe fn sync(hwnd: HWND) {
    let (Some(popup), Some(dpi)) = (crate::frame::popup(), dpi(hwnd)) else {
        return;
    };
    let scale = f64::from(dpi) / 96.;
    let mut now = RECT::default();
    GetWindowRect(hwnd, &mut now);
    let changed = HOST.with(|slot| {
        let mut slot = slot.try_borrow_mut().ok()?;
        let host = slot.as_mut()?;
        let old = std::mem::replace(&mut host.scale, scale);
        let size = [now.right - now.left, now.bottom - now.top]
            .map(|v| (f64::from(v) / old).round() as i32);
        let fixed = host.app.get_mut().initial_window_bounds().is_some();
        (old != scale).then_some((size, fixed))
    });
    let Some(([w, h], fixed)) = changed else {
        return;
    };
    // Bounds chosen by the application keep their corner. Otherwise the popup
    // goes back to its anchor, or the center, of the window that opened it.
    let rect = if fixed {
        let [w, h] = [w, h].map(|v| (f64::from(v) * scale).round() as i32);
        [now.left, now.top, w, h]
    } else {
        let owner = WINDOWS.with(|windows| {
            let parent = windows.parent(windows.current())?;
            windows.native(parent)
        });
        chrome::placement(popup, owner.map(|hwnd| hwnd as HWND), (w, h)).0
    };
    move_to(hwnd, rect);
    HOST.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && let Some(host) = slot.as_mut()
        {
            host.render(hwnd);
        }
    });
}

pub(super) unsafe fn message(hwnd: HWND, msg: u32, lp: LPARAM) -> Option<LRESULT> {
    if msg == SYNC {
        sync(hwnd);
        return Some(0);
    }
    if !matches!(msg, WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED) {
        return None;
    }
    crate::frame::popup()?;
    // Window events move and resize observing windows on WM_DPICHANGED.
    if msg == WM_DPICHANGED && lp != 0 && !observes() {
        let r = &*(lp as *const RECT);
        move_to(hwnd, [r.left, r.top, r.right - r.left, r.bottom - r.top]);
    }
    PostMessageW(hwnd, SYNC, 0, 0);
    None
}

fn observes() -> bool {
    HOST.with(|slot| {
        slot.try_borrow().is_ok_and(|host| {
            host.as_ref().is_some_and(|host| {
                host.app
                    .try_borrow()
                    .is_ok_and(|app| app.observes_window_events())
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::Popup;
    use windows_sys::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_UNAWARE, SetThreadDpiAwarenessContext,
    };

    struct Model {
        popup: bool,
        observes: bool,
    }
    impl Application for Model {
        fn popup(&self) -> Option<Popup> {
            self.popup.then(|| Popup::new().anchor(40, 30))
        }
        fn observes_window_events(&self) -> bool {
            self.observes
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Popup scale"
        }
        fn size(&self) -> (i32, i32) {
            (320, 180)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.button(
                [20, 20, 96, 32],
                "Close",
                Action::none().id("close"),
                Button::Normal,
            );
            ui
        }
    }

    unsafe fn rect_of(hwnd: HWND) -> [i32; 4] {
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r);
        [r.left, r.top, r.right - r.left, r.bottom - r.top]
    }

    unsafe fn scoped<T>(hwnd: HWND, f: impl FnOnce() -> T) -> T {
        in_window(hwnd, f).expect("window")
    }

    unsafe fn pump(hwnd: HWND) {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, hwnd, SYNC, SYNC, PM_REMOVE) != 0 {
            process_message(&msg);
        }
    }

    /// The window and control rectangles and the font height, in pixels.
    unsafe fn layout(hwnd: HWND) -> ([i32; 4], [i32; 4], i32, f64) {
        scoped(hwnd, || {
            HOST.with(|slot| {
                let slot = slot.borrow();
                let host = slot.as_ref().unwrap();
                let child = host.children[0].hwnd;
                let mut font = LOGFONTW::default();
                GetObjectW(
                    SendMessageW(child, WM_GETFONT, 0, 0) as HFONT,
                    std::mem::size_of::<LOGFONTW>() as i32,
                    (&raw mut font).cast(),
                );
                (rect_of(hwnd), rect_of(child), font.lfHeight, host.scale)
            })
        })
    }

    #[test]
    fn an_open_popup_follows_a_display_change_without_a_dpi_message() {
        for observes in [true, false] {
            let root = Model {
                popup: false,
                observes: true,
            };
            with_window(root, false, |root| unsafe {
                let popup = open_window(
                    Box::new(Model {
                        popup: true,
                        observes,
                    }),
                    false,
                )
                .expect("popup");
                let opened = layout(popup);
                // As opened while the display had twice the scale. Changed inside
                // the borrow, so that window events do not correct it at once.
                scoped(popup, || {
                    HOST.with(|slot| {
                        let mut slot = slot.borrow_mut();
                        let host = slot.as_mut().unwrap();
                        host.scale *= 2.;
                        let [x, y, w, h] = opened.0;
                        move_to(popup, [x + 70, y + 50, w * 2, h * 2]);
                    });
                    HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(popup));
                });
                SendMessageW(popup, WM_SETTINGCHANGE, 0, 0);
                pump(popup);
                assert_eq!(layout(popup), opened, "observes {observes}");
                assert_eq!(IsWindowVisible(popup), 0);
                assert!(IsWindow(root) != 0);
            });
        }
    }

    #[test]
    fn a_popup_anchor_uses_the_scale_on_screen_of_its_parent() {
        unsafe {
            let create = || {
                CreateWindowExW(
                    0,
                    w!("STATIC"),
                    null(),
                    WS_POPUP,
                    100,
                    80,
                    400,
                    300,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                )
            };
            let outer = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            // Stretched by the system, as a system aware window is after the
            // scale changes: it reports another DPI than the display has.
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
            let parent = create();
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let mut origin = POINT::default();
            ClientToScreen(parent, &mut origin);
            let shown = f64::from(display_dpi(parent).unwrap()) / 96.;
            let popup = Popup::new().anchor(40, 30);
            let ([x, y, ..], _) = chrome::placement(popup, Some(parent), (20, 10));
            DestroyWindow(parent);
            SetThreadDpiAwarenessContext(outer);
            let expected = [(origin.x, 40.), (origin.y, 30.)]
                .map(|(from, by): (i32, f64)| from + (by * shown).round() as i32);
            assert_eq!([x, y], expected, "display scale {shown}");
        }
    }
}
