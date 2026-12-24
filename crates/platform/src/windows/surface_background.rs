//! What a native surface shows where the application has not drawn.
//!
//! A surface and the window share one bitmap. Where a card or a control leaves
//! the surface, the window's earlier drawing stays there until something
//! paints over it, so the surface erases what it regains with the color
//! around it. Each surface keeps that color in its window's extra bytes, since
//! it can be asked to erase while the view is being rendered.
//!
//! A window that comes back from the taskbar, or that is shown again, starts
//! with an empty bitmap, which looks black until every paint is done. It is
//! covered with the canvas color first.
use super::*;
use std::collections::HashSet;

thread_local! {
    static MINIMIZED: RefCell<HashSet<usize>> = RefCell::default();
}

/// Follows a top-level window and covers it when its content is lost.
pub(super) unsafe fn follow(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
    let key = hwnd as usize;
    let lost = match msg {
        WM_SIZE if wp == SIZE_MINIMIZED as usize => {
            MINIMIZED.with(|windows| windows.borrow_mut().insert(key));
            false
        }
        WM_SIZE => MINIMIZED.with(|windows| windows.borrow_mut().remove(&key)),
        WM_WINDOWPOSCHANGED => (*(lp as *const WINDOWPOS)).flags & SWP_SHOWWINDOW != 0,
        WM_DISPLAYCHANGE => true,
        WM_NCDESTROY => {
            MINIMIZED.with(|windows| windows.borrow_mut().remove(&key));
            false
        }
        _ => false,
    };
    if lost && window_shown(hwnd) {
        cover(hwnd);
    }
}

/// The controls are covered as well and draw themselves again.
unsafe fn cover(hwnd: HWND) {
    let covered = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE);
        if dc.is_null() {
            return None;
        }
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect);
        FillRect(dc, &rect, host.base_brush());
        ReleaseDC(hwnd, dc);
        GdiFlush();
        Some(())
    });
    if covered.is_some() {
        let flags = RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN;
        RedrawWindow(hwnd, null(), null_mut(), flags);
    }
}

/// Window extra bytes of the surface class. They hold the color plus one, and
/// zero leaves the surface as it is.
pub(super) const EXTRA: i32 = std::mem::size_of::<isize>() as i32;

/// `WM_ERASEBKGND` of a surface. The device context is clipped to the part
/// that lost its content.
pub(super) unsafe fn erase(hwnd: HWND, dc: HDC) -> LRESULT {
    let stored = GetWindowLongPtrW(hwnd, 0);
    if stored != 0 {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect);
        SetDCBrushColor(dc, (stored - 1) as u32);
        FillRect(dc, &rect, GetStockObject(DC_BRUSH));
    }
    1
}

impl Host {
    /// The color that the view shows around an item.
    pub(super) fn behind(&self, index: usize) -> u32 {
        backing(&self.ui, index, index).map_or_else(
            || {
                if crate::frame::popup().is_some_and(|popup| popup.transparent) {
                    chrome::background(&self.ui, Fill::Canvas).rgb()
                } else if self.ui.dark {
                    self.ui.theme.fill(Fill::Canvas)
                } else {
                    0xffffff
                }
            },
            |(_, fill, _)| fill.rgb(),
        )
    }

    /// Before the application hears of a new surface, so that the first erase
    /// cannot cover what it draws.
    pub(super) unsafe fn surface_background(&self, child: HWND, index: usize) {
        let stored = rgb(self.behind(index)) as isize + 1;
        if GetWindowLongPtrW(child, 0) != stored {
            SetWindowLongPtrW(child, 0, stored);
            let flags = RDW_INVALIDATE | RDW_ERASE | RDW_ERASENOW;
            RedrawWindow(child, null(), null_mut(), flags);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    const RED: u32 = 0xff0000;
    const WHITE: u32 = 0xffffff;

    struct Model {
        step: Rc<Cell<i32>>,
    }
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Surface background"
        }
        fn size(&self) -> (i32, i32) {
            (480, 320)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.native_surface([0, 0, 400, 240], "view");
            let step = self.step.get();
            // A card that moves and then leaves.
            if step < 2 {
                ui.panel([20 + step * 160, 40, 100, 80], Fill::Rgb(RED), 0);
            }
            ui
        }
    }

    unsafe fn pump() {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            super::super::process_message(&msg);
        }
    }

    // USER keeps update regions only for shown windows. A fully transparent
    // one is composed into its own bitmap without appearing on the screen.
    unsafe fn show_unseen(hwnd: HWND) {
        let extra = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
        SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
        pump();
    }

    /// The colors of the window at these points, over the surface or not.
    unsafe fn colors(hwnd: HWND, points: [[i32; 2]; 2]) -> [u32; 2] {
        let scale = HOST.with(|slot| slot.borrow().as_ref().unwrap().scale);
        let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE);
        let found = points.map(|[x, y]| {
            let px = |v: i32| (f64::from(v) * scale).round() as i32;
            rgb(GetPixel(dc, px(x), px(y)))
        });
        ReleaseDC(hwnd, dc);
        found
    }

    #[test]
    fn a_card_leaves_nothing_on_an_undrawn_surface() {
        let step = Rc::new(Cell::new(0));
        let model = Model { step: step.clone() };
        super::super::with_window(model, false, |hwnd| unsafe {
            show_unseen(hwnd);
            let points = [[70, 80], [230, 80]];
            assert_eq!(colors(hwnd, points), [RED, WHITE]);
            for (next, expected) in [(1, [WHITE, RED]), (2, [WHITE, WHITE])] {
                step.set(next);
                HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
                pump();
                assert_eq!(colors(hwnd, points), expected, "step {next}");
            }
        });
    }

    #[test]
    fn a_window_that_comes_back_shows_the_canvas_first() {
        let step = Rc::new(Cell::new(0));
        super::super::with_window(Model { step }, false, |hwnd| unsafe {
            show_unseen(hwnd);
            let points = [[70, 80], [230, 80]];
            assert_eq!(colors(hwnd, points), [RED, WHITE]);
            for [leave, back] in [
                [SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE],
                [SW_HIDE, SW_SHOWNA],
            ] {
                ShowWindow(hwnd, leave);
                pump();
                ShowWindow(hwnd, back);
                assert_eq!(colors(hwnd, points), [WHITE, WHITE], "before {back}");
                pump();
                assert_eq!(colors(hwnd, points), [RED, WHITE], "after {back}");
            }
        });
    }
}
