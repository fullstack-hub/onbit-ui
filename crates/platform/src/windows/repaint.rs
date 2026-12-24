//! A paint that arrives while the host is changing cannot be drawn. The default
//! procedure then marks the area as painted, so it is asked for once more when
//! the host is free. A timer does that: leaving the area invalid would bring
//! `WM_PAINT` back without end while the host stays busy.

use super::*;
use std::collections::HashMap;

const RETRY: usize = 0x4f4e_0001;

thread_local! {
    static MISSED: RefCell<HashMap<usize, RECT>> = RefCell::default();
}

unsafe fn busy(hwnd: HWND) -> Option<bool> {
    in_window(GetAncestor(hwnd, GA_ROOT), || {
        HOST.with(|slot| slot.try_borrow().is_err())
    })
}

/// Call before the default procedure takes a paint of `hwnd`. Returns whether
/// the host is busy, and the paint is asked for again.
pub(super) unsafe fn missed(hwnd: HWND) -> bool {
    if busy(hwnd) != Some(true) {
        return false;
    }
    let mut area = RECT::default();
    // A button that asks to be drawn has no update region left.
    if GetUpdateRect(hwnd, &mut area, 0) == 0 {
        GetClientRect(hwnd, &mut area);
    }
    MISSED.with_borrow_mut(|missed| {
        let held = missed.entry(hwnd as usize).or_insert(area);
        held.left = held.left.min(area.left);
        held.top = held.top.min(area.top);
        held.right = held.right.max(area.right);
        held.bottom = held.bottom.max(area.bottom);
    });
    SetTimer(hwnd, RETRY, 16, Some(retry));
    true
}

unsafe extern "system" fn retry(hwnd: HWND, _: u32, id: usize, _: u32) {
    if busy(hwnd) == Some(true) {
        return;
    }
    KillTimer(hwnd, id);
    if let Some(area) = MISSED.with_borrow_mut(|missed| missed.remove(&(hwnd as usize))) {
        InvalidateRect(hwnd, &area, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        rc::Rc,
        time::{Duration, Instant},
    };

    const OLD: u32 = 0xff0000;
    const NEW: u32 = 0x0000ff;
    const MARK: u32 = 0x00ff00;

    struct Model(Rc<Cell<u32>>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Repaint"
        }
        fn size(&self) -> (i32, i32) {
            (300, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let fill = Fill::Rgb(self.0.get());
            let mut ui = Ui::default();
            ui.panel([0, 0, 300, 200], fill, 0);
            ui.button(
                [10, 10, 80, 30],
                "",
                Action::none().id("button"),
                Button::Plain,
            );
            ui.check([10, 60, 100, 30], "", Action::none().id("check"), false);
            ui.scroll_area(
                [150, 0, 150, 200],
                "area",
                ScrollAxes::Vertical,
                [150, 200],
                |ui, _| ui.panel([150, 0, 150, 200], fill, 0),
            );
            ui
        }
    }

    unsafe fn pixel(hwnd: HWND, [x, y]: [i32; 2]) -> u32 {
        let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE | DCX_CLIPCHILDREN);
        let found = rgb(GetPixel(dc, x, y));
        ReleaseDC(hwnd, dc);
        found
    }

    // How many paints and timers arrive in this long.
    unsafe fn pump(time: Duration) -> (usize, usize) {
        let until = Instant::now() + time;
        let (mut paints, mut timers) = (0, 0);
        let mut msg = MSG::default();
        while Instant::now() < until {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                paints += usize::from(msg.message == WM_PAINT);
                timers += usize::from(msg.message == WM_TIMER && msg.wParam == RETRY);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        (paints, timers)
    }

    #[test]
    fn a_paint_that_finds_the_host_busy_is_drawn_later() {
        let color = Rc::new(Cell::new(OLD));
        super::super::with_window(Model(color.clone()), false, |hwnd| unsafe {
            // USER keeps update regions only for shown windows. A fully
            // transparent one does not appear on the screen.
            let extra = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
            pump(Duration::from_millis(100));
            let (area, button, check) = HOST.with(|slot| {
                let slot = slot.borrow();
                let host = slot.as_ref().unwrap();
                let child = |action: &str| {
                    let named = |c: &&Child| host.ui.items[c.index].action == action;
                    host.children.iter().find(named).unwrap().hwnd
                };
                (host.areas[0].hwnd, child("button"), child("check"))
            });
            // The window, its scroll area, an owner-drawn button and a check box.
            let spots = [
                (hwnd, [2, 2]),
                (area, [2, 2]),
                (button, [2, 2]),
                (check, [1, 1]),
            ];
            let seen = || spots.map(|(window, at)| pixel(window, at));
            assert_eq!(seen(), [OLD; 4]);
            color.set(NEW);
            HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            let (paints, timers) = HOST.with(|slot| {
                let _held = slot.borrow_mut();
                for (window, _) in spots {
                    InvalidateRect(window, null(), 0);
                    SendMessageW(window, WM_PAINT, 0, 0);
                }
                pump(Duration::from_millis(200))
            });
            pump(Duration::from_millis(200));
            assert_eq!(seen(), [NEW; 4]);
            // While busy no paint came back, only a slow retry.
            assert_eq!(paints, 0);
            assert!((1..=4 * 20).contains(&timers), "{timers}");
            // Nothing is left to run: a mark on the window stays.
            let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE | DCX_CLIPCHILDREN);
            SetPixel(dc, 2, 2, 0x0000_ff00);
            ReleaseDC(hwnd, dc);
            assert_eq!(pump(Duration::from_millis(200)), (0, 0));
            assert_eq!(pixel(hwnd, [2, 2]), MARK);
        });
    }
}
