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
        // The frame of a field shows the icon on its padding.
        RedrawWindow(hwnd, &area, null_mut(), RDW_FRAME | RDW_INVALIDATE);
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
        fn scene_key(&self) -> Option<&str> {
            (self.0.get() == MARK).then_some("cover")
        }
        fn render(&self) -> Ui {
            let fill = Fill::Rgb(self.0.get());
            let mut ui = Ui::default();
            ui.panel([0, 0, 300, 200], fill, 0);
            if self.scene_key().is_some() {
                return ui;
            }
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

    unsafe fn show_transparent(hwnd: HWND) {
        // USER keeps update regions only for shown windows. A fully
        // transparent one does not appear on the screen.
        let extra = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
        SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
        pump(Duration::from_millis(100));
    }

    #[test]
    fn first_paint_of_a_scene_covers_the_previous_scene_under_controls() {
        let color = Rc::new(Cell::new(MARK));
        super::super::with_window(Model(color.clone()), false, |hwnd| unsafe {
            show_transparent(hwnd);
            assert_eq!(pixel(hwnd, [2, 2]), MARK);
            color.set(NEW);
            HOST.with_borrow_mut(|host| host.as_mut().unwrap().render(hwnd));
            // Deliver only the parent's first paint. No later dispatch or timer
            // may be needed to cover the previous scene under a child.
            SendMessageW(hwnd, WM_PAINT, 0, 0);
            let seen = HOST.with_borrow(|host| {
                let host = host.as_ref().unwrap();
                [
                    pixel(hwnd, [2, 2]),
                    pixel(host.children[0].hwnd, [2, 2]),
                    pixel(host.children[1].hwnd, [1, 1]),
                    pixel(host.areas[0].hwnd, [2, 2]),
                ]
            });
            assert_eq!(seen, [NEW; 4]);
        });
    }

    #[test]
    fn button_caption_updates_need_no_retry_while_mounting() {
        super::super::with_window(Model(Rc::new(Cell::new(OLD))), false, |hwnd| unsafe {
            show_transparent(hwnd);
            let mount = |text: &str| {
                HOST.with(|slot| {
                    let mut held = slot.borrow_mut();
                    let host = held.as_mut().unwrap();
                    let mut next = Ui::default();
                    next.button(
                        [10, 10, 180, 36],
                        text,
                        Action::message(()).id("button"),
                        Button::Normal,
                    );
                    host.sync_controls(hwnd, next, false);
                    host.children[0].hwnd
                })
            };
            let button = mount("횟수 0");
            pump(Duration::from_millis(50));
            for text in ["횟수 1", "다음 42", "완료"] {
                assert_eq!(mount(text), button);
                let mut buf = [0u16; 32];
                let len = GetWindowTextW(button, buf.as_mut_ptr(), buf.len() as i32);
                assert_eq!(String::from_utf16_lossy(&buf[..len as usize]), text);
                assert_ne!(GetUpdateRect(button, null_mut(), 0), 0);
                assert!(!MISSED.with_borrow(|m| m.contains_key(&(button as usize))));
                UpdateWindow(button);
            }
        });
    }

    #[test]
    fn a_paint_that_finds_the_host_busy_is_drawn_later() {
        let color = Rc::new(Cell::new(OLD));
        super::super::with_window(Model(color.clone()), false, |hwnd| unsafe {
            show_transparent(hwnd);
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

    /// A card with a field stays at the right edge, as the desk panel does.
    struct Edge((i32, i32), bool);
    impl Application for Edge {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Resize"
        }
        fn size(&self) -> (i32, i32) {
            self.0
        }
        fn window_event(&mut self, event: onbit_core::WindowEvent) -> bool {
            if let onbit_core::WindowEvent::Resized { width, height, .. } = event {
                self.0 = (width, height);
            }
            false
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let (width, height) = self.0;
            let mut ui = Ui::default();
            ui.panel([0, 0, width, height], Fill::Rgb(OLD), 0);
            // A column in the middle whose field grows with it.
            let w = (width - 40).min(720);
            let x = (width - w) / 2;
            let form = |ui: &mut Ui| {
                ui.panel([x, 20, w, 140], Fill::Rgb(NEW), 12);
                ui.field([x + 12, 40, w - 24 - 68, 36], "Address", "address", false);
                ui.button(
                    [x + w - 72, 40, 60, 36],
                    "Add",
                    Action::none().id("add"),
                    Button::Normal,
                );
            };
            if self.1 {
                ui.scroll_area(
                    [0, 0, width, height],
                    "page",
                    ScrollAxes::Vertical,
                    [width, height + 200],
                    |ui, _| form(ui),
                );
            } else {
                form(&mut ui);
            }
            ui
        }
    }

    // All of the client area at once. Reading it does not paint the window.
    unsafe fn pixels(hwnd: HWND, width: i32, height: i32) -> Vec<u32> {
        let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE);
        let memory = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, width, height);
        let previous = SelectObject(memory, bitmap);
        BitBlt(memory, 0, 0, width, height, dc, 0, 0, SRCCOPY);
        let found = (0..height)
            .flat_map(|y| (0..width).map(move |x| [x, y]))
            .map(|[x, y]| rgb(GetPixel(memory, x, y)))
            .collect();
        SelectObject(memory, previous);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(hwnd, dc);
        found
    }

    /// Nothing of the earlier layout stays after the window changes its size:
    /// what is on the window is what painting all of it gives.
    #[test]
    fn a_resize_leaves_nothing_of_the_earlier_layout() {
        resized(false);
        resized(true);
    }

    fn resized(scrolls: bool) {
        super::super::with_window(Edge((420, 300), scrolls), false, |hwnd| unsafe {
            // A fully transparent window does not appear on the screen.
            let extra = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            let show = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 500, 340, show);
            pump(Duration::from_millis(300));
            let mut stale = Vec::new();
            let sizes = [[760, 420], [520, 340], [960, 700], [500, 340], [1000, 720]];
            for [width, height] in sizes {
                let flags = SWP_NOACTIVATE | SWP_NOZORDER;
                SetWindowPos(hwnd, null_mut(), 0, 0, width, height, flags);
                pump(Duration::from_millis(300));
                let mut client = RECT::default();
                GetClientRect(hwnd, &mut client);
                let seen = pixels(hwnd, client.right, client.bottom);
                let all = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW;
                RedrawWindow(hwnd, null(), null_mut(), all);
                pump(Duration::from_millis(300));
                let full = pixels(hwnd, client.right, client.bottom);
                // The pixels were read, not those of a window that has none.
                assert!(full.contains(&OLD) && full.contains(&NEW));
                let differs = seen.iter().zip(&full).enumerate();
                let differs: Vec<_> = differs
                    .filter(|(_, (a, b))| a != b)
                    .map(|(i, _)| [i as i32 % client.right, i as i32 / client.right])
                    .collect();
                if !differs.is_empty() {
                    let low = differs
                        .iter()
                        .fold([i32::MAX; 2], |a, p| [a[0].min(p[0]), a[1].min(p[1])]);
                    let high = differs
                        .iter()
                        .fold([0; 2], |a, p| [a[0].max(p[0]), a[1].max(p[1])]);
                    stale.push((width, height, differs.len(), low, high));
                }
            }
            assert!(stale.is_empty(), "scrolls {scrolls}: {stale:?}");
        });
    }
}
