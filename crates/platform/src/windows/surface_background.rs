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
//! covered with the canvas color first. So is the area that a window gains
//! when it grows.
//!
//! Windows shows a restored window, erases its controls and activates it
//! before it sends `WM_WINDOWPOSCHANGED` and `WM_SIZE`. The window is
//! therefore covered at the first message that finds it on the screen.
use super::*;
use std::collections::HashMap;

thread_local! {
    /// Minimized windows, with the client area covered on their way back.
    static MINIMIZED: RefCell<HashMap<usize, [i32; 2]>> = RefCell::default();
    /// The client area before the change of position under way.
    static SIZES: RefCell<HashMap<usize, [i32; 2]>> = RefCell::default();
}

/// Follows a top-level window and covers it when its content is lost.
pub(super) unsafe fn follow(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) {
    let key = hwnd as usize;
    let lost = match msg {
        WM_SIZE if wp == SIZE_MINIMIZED as usize => {
            MINIMIZED.with(|windows| windows.borrow_mut().insert(key, [0; 2]));
            false
        }
        WM_SIZE => MINIMIZED.with(|windows| windows.borrow_mut().remove(&key).is_some()),
        WM_WINDOWPOSCHANGED => (*(lp as *const WINDOWPOS)).flags & SWP_SHOWWINDOW != 0,
        WM_DISPLAYCHANGE => true,
        WM_NCDESTROY => {
            MINIMIZED.with(|windows| windows.borrow_mut().remove(&key));
            SIZES.with(|sizes| sizes.borrow_mut().remove(&key));
            false
        }
        _ => returning(hwnd),
    };
    if msg == WM_WINDOWPOSCHANGING {
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client);
        let size = [client.right, client.bottom];
        SIZES.with(|sizes| sizes.borrow_mut().insert(key, size));
    }
    if !window_shown(hwnd) {
        return;
    }
    if lost {
        cover(hwnd);
    } else if msg == WM_SIZE
        && let Some([width, height]) = SIZES.with(|sizes| sizes.borrow().get(&key).copied())
    {
        cover_gained(hwnd, width, height);
    }
}

/// Whether a minimized window is on the screen with an area that is not
/// covered yet. Covering sends messages, so the area is noted first.
unsafe fn returning(hwnd: HWND) -> bool {
    MINIMIZED.with(|windows| {
        let mut windows = windows.borrow_mut();
        let Some(covered) = windows.get_mut(&(hwnd as usize)) else {
            return false;
        };
        if !window_shown(hwnd) {
            return false;
        }
        let mut client = RECT::default();
        GetClientRect(hwnd, &mut client);
        let size = [client.right, client.bottom];
        std::mem::replace(covered, size) != size
    })
}

/// The controls are covered as well and draw themselves again. They erase at
/// once, while the host can still tell them their colors.
unsafe fn cover(hwnd: HWND) {
    if fill(hwnd, 0, |client| [client, RECT::default()]) {
        let flags = RDW_INVALIDATE | RDW_ERASE | RDW_ERASENOW | RDW_FRAME | RDW_ALLCHILDREN;
        RedrawWindow(hwnd, null(), null_mut(), flags);
    }
}

/// The strips to the right of and below the earlier client area. Windows
/// already asks for them to be painted.
unsafe fn cover_gained(hwnd: HWND, width: i32, height: i32) {
    // The controls have their places already. Nothing draws them again, so the
    // strips leave their pixels alone.
    fill(hwnd, DCX_CLIPCHILDREN, |client| {
        let right = RECT {
            left: width,
            ..client
        };
        let bottom = RECT {
            top: height,
            ..client
        };
        [right, bottom]
    });
}

/// Fills parts of the client area with the canvas color at once.
unsafe fn fill(hwnd: HWND, clip: u32, parts: impl FnOnce(RECT) -> [RECT; 2]) -> bool {
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let parts = parts(client);
    if parts.iter().all(|part| IsRectEmpty(part) != 0) {
        return false;
    }
    HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return false;
        };
        let Some(host) = slot.as_ref() else {
            return false;
        };
        let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE | clip);
        if dc.is_null() {
            return false;
        }
        for part in &parts {
            if IsRectEmpty(part) == 0 {
                FillRect(dc, part, host.canvas_brush());
            }
        }
        ReleaseDC(hwnd, dc);
        GdiFlush();
        true
    })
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
    /// The color of the opaque box that lies under the whole view, if there
    /// is one. Nothing else is larger than such a box.
    unsafe fn canvas_brush(&self) -> HBRUSH {
        let base = self.ui.items.first().and_then(|item| match item.kind {
            Kind::Box(fill, 0)
                if opaque(fill)
                    && item.rect[..2] == [0, 0]
                    && self.ui.scroll_of(0).is_none()
                    && self.ui.item_opacity(0) >= 1. =>
            {
                let [_, _, width, height] = item.rect;
                let largest = self.ui.items.iter().enumerate().all(|(index, other)| {
                    self.ui.scroll_of(index).is_some()
                        || other.rect[2] <= width && other.rect[3] <= height
                });
                largest.then_some(fill)
            }
            _ => None,
        });
        base.map_or_else(|| self.base_brush(), |fill| self.brush(fill))
    }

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

    #[derive(Default)]
    struct Model {
        step: Rc<Cell<i32>>,
        canvas: Option<u32>,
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
            if let Some(color) = self.canvas {
                ui.panel([0, 0, 480, 320], Fill::Rgb(color), 0);
                let action = Action::none().id("button");
                ui.button([400, 260, 60, 40], "", action, Button::Plain);
                return ui;
            }
            ui.native_surface([0, 0, 400, 240], "view");
            let step = self.step.get();
            // A card that moves and then leaves.
            if step < 2 {
                ui.panel([20 + step * 160, 40, 100, 80], Fill::Rgb(RED), 0);
            }
            ui
        }
    }

    /// Windows of other tests that come and go at the same time make Windows cut
    /// child windows out of a device context, so these tests run one by one.
    fn alone(model: impl Application + 'static, run: impl FnOnce(HWND)) {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|it| it.into_inner());
        super::super::with_window(model, false, run);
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

    /// The colors of the window at these points, over the surface or not. A
    /// point that Windows has cut out of the device context has no color, so it
    /// is read again with another one.
    unsafe fn colors(hwnd: HWND, points: [[i32; 2]; 2]) -> [u32; 2] {
        let scale = HOST.with(|slot| slot.borrow().as_ref().unwrap().scale);
        let px = |v: i32| (f64::from(v) * scale).round() as i32;
        points.map(|[x, y]| {
            for _ in 0..200 {
                let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE);
                let found = GetPixel(dc, px(x), px(y));
                ReleaseDC(hwnd, dc);
                if found != CLR_INVALID {
                    return rgb(found);
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            panic!("no color at {x} {y}");
        })
    }

    #[test]
    fn a_card_leaves_nothing_on_an_undrawn_surface() {
        let step = Rc::new(Cell::new(0));
        let model = Model {
            step: step.clone(),
            canvas: None,
        };
        alone(model, |hwnd| unsafe {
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
        alone(Model::default(), |hwnd| unsafe {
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

    const CANVAS: u32 = 0x305070;

    /// Points of a window with a canvas. The second one lies on its button.
    const PLACES: [[i32; 2]; 2] = [[70, 80], [430, 280]];

    thread_local! {
        static SEEN: RefCell<Vec<[u32; 2]>> = RefCell::default();
    }

    /// Notes what a window shows after Windows has painted its frame, which
    /// comes before it erases the controls and changes the position.
    unsafe extern "system" fn watch(
        hwnd: HWND,
        msg: u32,
        wp: WPARAM,
        lp: LPARAM,
        id: usize,
        _: usize,
    ) -> LRESULT {
        let result = editing::DefSubclassProc(hwnd, msg, wp, lp);
        if msg == WM_NCDESTROY {
            editing::RemoveWindowSubclass(hwnd, watch, id);
        } else if msg == WM_NCPAINT && window_shown(hwnd) {
            SEEN.with_borrow_mut(|seen| seen.push(colors(hwnd, PLACES)));
        }
        result
    }

    #[test]
    fn a_window_that_comes_back_is_covered_before_its_controls_are_erased() {
        let model = Model {
            canvas: Some(CANVAS),
            ..Model::default()
        };
        alone(model, |hwnd| unsafe {
            show_unseen(hwnd);
            editing::SetWindowSubclass(hwnd, watch, 1, 0);
            for _ in 0..3 {
                ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
                pump();
                SEEN.with_borrow_mut(Vec::clear);
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let seen = SEEN.with_borrow_mut(std::mem::take);
                assert!(!seen.is_empty());
                assert!(seen.iter().all(|it| *it == [CANVAS; 2]), "{seen:x?}");
                pump();
            }
        });
    }

    #[test]
    fn a_view_that_changes_after_the_window_came_back_leaves_the_controls_covered() {
        let model = Model {
            canvas: Some(CANVAS),
            ..Model::default()
        };
        alone(model, |hwnd| unsafe {
            show_unseen(hwnd);
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            pump();
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            HOST.with(|slot| {
                let _held = slot.borrow_mut();
                // Moving a child window erases what is still to be erased.
                RedrawWindow(hwnd, null(), null_mut(), RDW_ERASENOW | RDW_ALLCHILDREN);
            });
            assert_eq!(colors(hwnd, PLACES), [CANVAS; 2]);
        });
    }

    /// Buttons over a canvas: one in the window, one in a scroll area, and a
    /// check box, which paints itself in another way.
    struct Controls;
    impl Application for Controls {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Restored controls"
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
            ui.panel([0, 0, 480, 320], Fill::Rgb(CANVAS), 0);
            let action = Action::none().id("button");
            ui.button([20, 20, 100, 40], "", action, Button::Primary);
            let size = [150, 200];
            ui.scroll_area(
                [150, 0, 150, 200],
                "area",
                ScrollAxes::Vertical,
                size,
                |ui, _| {
                    ui.panel([150, 0, 150, 200], Fill::Rgb(CANVAS), 0);
                    let action = Action::none().id("row");
                    ui.button([160, 20, 100, 40], "", action, Button::Primary);
                },
            );
            let action = Action::none().id("check");
            ui.check([20, 240, 200, 30], "", action, false);
            ui
        }
    }

    /// Runs the messages for long enough that a missed paint is asked for again.
    unsafe fn settle() {
        for _ in 0..50 {
            pump();
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
    }

    #[test]
    fn controls_that_cannot_reach_the_host_leave_the_canvas() {
        alone(Controls, |hwnd| unsafe {
            show_unseen(hwnd);
            settle();
            let scale = HOST.with(|slot| slot.borrow().as_ref().unwrap().scale);
            let px = |v: i32| (f64::from(v) * scale).round() as i32;
            // The two buttons, and the empty end of the check box.
            let seen = || {
                let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE);
                let found =
                    [[70, 40], [210, 40], [200, 255]].map(|[x, y]| rgb(GetPixel(dc, px(x), px(y))));
                ReleaseDC(hwnd, dc);
                found
            };
            let drawn = seen();
            assert!(drawn[0] != CANVAS && drawn[1] != CANVAS, "{drawn:x?}");
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            pump();
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            assert_eq!(seen(), [CANVAS; 3]);
            HOST.with(|slot| {
                let _held = slot.borrow_mut();
                let erase = RDW_INVALIDATE | RDW_ERASE | RDW_ERASENOW | RDW_ALLCHILDREN;
                RedrawWindow(hwnd, null(), null_mut(), erase);
                assert_eq!(seen(), [CANVAS; 3], "after the erase");
                RedrawWindow(hwnd, null(), null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN);
                assert_eq!(seen(), [CANVAS; 3], "after the paint");
            });
            settle();
            assert_eq!(seen(), drawn);
        });
    }

    #[test]
    fn a_window_that_grows_shows_the_canvas_in_the_new_area() {
        alone(Model::default(), |hwnd| unsafe {
            show_unseen(hwnd);
            let mut rect = RECT::default();
            GetWindowRect(hwnd, &mut rect);
            let size = [rect.right - rect.left, rect.bottom - rect.top];
            let points = [[600, 80], [230, 400]];
            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            for _ in 0..2 {
                SetWindowPos(hwnd, null_mut(), 0, 0, size[0] * 2, size[1] * 2, flags);
                assert_eq!(colors(hwnd, points), [WHITE, WHITE], "before the paint");
                pump();
                assert_eq!(colors(hwnd, points), [WHITE, WHITE], "after the paint");
                SetWindowPos(hwnd, null_mut(), 0, 0, size[0], size[1], flags);
                pump();
            }
            assert_eq!(colors(hwnd, [[70, 80], [230, 80]]), [RED, WHITE]);
        });
    }

    #[test]
    fn a_window_that_comes_back_shows_the_color_under_its_view() {
        let model = Model {
            canvas: Some(CANVAS),
            ..Model::default()
        };
        alone(model, |hwnd| unsafe {
            show_unseen(hwnd);
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            pump();
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            assert_eq!(colors(hwnd, [[70, 80], [230, 80]]), [CANVAS, CANVAS]);
        });
    }
}
