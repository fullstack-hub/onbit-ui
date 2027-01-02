//! A scroll area is a child window with the standard scroll bars. It is the
//! parent of its controls, and draws the labels, boxes and images of the area
//! as the top-level window does for the rest. Behind them it repeats what that
//! window draws, because a child window hides the output of its parent.
use super::*;
use crate::scroll::Key;
use std::cell::Cell;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_END, VK_HOME, VK_MENU, VK_NEXT, VK_PRIOR,
};

pub(super) const CLASS: windows_sys::core::PCWSTR = w!("OnbitScrollArea");

/// The bars and their thumbs, sideways first.
const BARS: [SCROLLBAR_CONSTANTS; 2] = [SB_HORZ, SB_VERT];

pub(super) struct Area {
    pub(super) hwnd: HWND,
    /// Offset of the native content in physical pixels.
    pub(super) position: [i32; 2],
    pub(super) pending_rows: bool,
    pending_thumb: bool,
    pub(super) canvas: Option<row_canvas::Canvas>,
    wheel_fraction: Cell<f64>,
    pub(super) region: Vec<([i32; 4], i32)>,
}

pub(super) unsafe fn is_area(hwnd: HWND) -> bool {
    !hwnd.is_null() && GetWindowLongPtrW(hwnd, GWLP_WNDPROC) == area_proc as *const () as isize
}

/// Whether `child` is a control of the window, not a part of a control.
pub(super) unsafe fn owns(hwnd: HWND, child: HWND) -> bool {
    let parent = GetParent(child);
    parent == hwnd || (is_area(parent) && GetParent(parent) == hwnd)
}

pub(super) unsafe extern "system" fn area_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    let top = GetAncestor(hwnd, GA_ROOT);
    if let Some(result) = bars::area(hwnd, msg, wp) {
        return result;
    }
    match msg {
        WM_TIMER if wp == row_names::TIMER => {
            row_names::flush(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        // Drag regions and window edges work through the area.
        WM_NCHITTEST => {
            let mut hit = DefWindowProcW(hwnd, msg, wp, lp);
            // Presses in the room the bars gave up belong to the content.
            if hit == HTVSCROLL as LRESULT || hit == HTHSCROLL as LRESULT {
                hit = HTCLIENT as LRESULT;
            }
            if hit == HTCLIENT as LRESULT && SendMessageW(top, msg, wp, lp) != HTCLIENT as LRESULT {
                HTTRANSPARENT as LRESULT
            } else {
                hit
            }
        }
        WM_VSCROLL | WM_HSCROLL if lp == 0 => {
            in_window(top, || {
                bar(
                    top,
                    hwnd,
                    usize::from(msg == WM_VSCROLL),
                    (wp & 0xffff) as i32,
                )
            });
            0
        }
        // Controls report to their parent.
        WM_HSCROLL | WM_COMMAND | WM_NOTIFY | WM_DRAWITEM | WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC
        | WM_CTLCOLORBTN => SendMessageW(top, msg, wp, lp),
        WM_PAINT => {
            let painted = in_window(top, || {
                HOST.with(|slot| {
                    let slot = slot.try_borrow().ok()?;
                    let host = slot.as_ref()?;
                    let index = host.areas.iter().position(|area| area.hwnd == hwnd)?;
                    host.paint_area(index);
                    Some(())
                })
            });
            if painted.flatten().is_some() {
                0
            } else {
                repaint::missed(hwnd);
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn bar_info(hwnd: HWND, axis: usize) -> SCROLLINFO {
    let mut info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_ALL,
        ..Default::default()
    };
    GetScrollInfo(hwnd, BARS[axis], &mut info);
    info
}

unsafe fn bar(top: HWND, hwnd: HWND, axis: usize, code: i32) {
    scroll(top, |host| {
        let index = host.areas.iter().position(|area| area.hwnd == hwnd)?;
        let area = &host.ui.scrolls[index];
        let page = crate::scroll::page(area, axis);
        let mut offset = area.offset;
        match code {
            SB_LINEUP => offset[axis] -= crate::scroll::LINE,
            SB_LINEDOWN => offset[axis] += crate::scroll::LINE,
            SB_PAGEUP => offset[axis] -= page,
            SB_PAGEDOWN => offset[axis] += page,
            SB_TOP => offset[axis] = 0.,
            SB_BOTTOM => offset[axis] = f64::from(i32::MAX),
            // The message itself has only 16 bits for the position.
            SB_THUMBTRACK | SB_THUMBPOSITION => {
                offset[axis] = f64::from(bar_info(hwnd, axis).nTrackPos) / host.scale;
            }
            _ => return None,
        }
        Some((index, offset))
    });
}

/// Move one area, tell the application and paint without waiting for other
/// messages. Returns whether `pick` chose an area.
pub(super) unsafe fn scroll(
    top: HWND,
    pick: impl FnOnce(&Host) -> Option<(usize, [f64; 2])>,
) -> bool {
    let view = HOST.with(|slot| {
        let mut slot = slot.try_borrow_mut().ok()?;
        let host = slot.as_mut()?;
        let (index, offset) = pick(host)?;
        let area = &mut host.ui.scrolls[index];
        area.offset = area.clamp(offset);
        let view = host.areas[index].hwnd;
        let single = host.plain_rows(index);
        let changed = host.scroll.report(&mut **host.app.get_mut(), &host.ui);
        // For a scroll by whole rows, the native hit targets can stay put.
        // sync_controls verifies every physical rectangle before reusing them.
        let aligned = single && host.aligned_rows(index);
        if aligned {
            host.areas[index].pending_rows = true;
        } else {
            host.areas[index].canvas = None;
            host.move_area(index);
        }
        if changed || aligned {
            host.render(top);
        } else {
            host.sync_surfaces(top);
            cursor::refresh(top, !host.ui.cursors.is_empty());
            tooltips::sync(host, top);
            host.hover_again(top);
        }
        let painted = single
            && host.areas.get(index).is_some_and(|a| a.hwnd == view)
            && host.plain_rows(index)
            && host.blit_rows(index);
        // Moving a layered child changes the clipping of an outstanding
        // area DC. Finish the transfer and release that DC first, including
        // on failure, before changing the thumb window's position.
        if let Some(area) = host.areas.get_mut(index) {
            #[cfg(feature = "diagnostics")]
            let _thumb = list_measure::span(list_measure::Stage::Thumb);
            area.finish_thumb(painted);
        }
        if !painted && let Some(area) = host.areas.get_mut(index) {
            if aligned {
                RedrawWindow(
                    area.hwnd,
                    null(),
                    null_mut(),
                    RDW_INVALIDATE | RDW_ALLCHILDREN,
                );
            }
            area.canvas = None;
        }
        Some((view, painted))
    });
    let Some((view, painted)) = view else {
        return false;
    };
    if painted {
        return true;
    }
    if IsWindow(view) != 0 {
        RedrawWindow(view, null(), null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN);
    }
    true
}

/// Wheel and keys that neither the application nor a control has used.
pub(super) unsafe fn message(top: HWND, msg: &MSG) -> bool {
    match msg.message {
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => wheel(top, msg),
        WM_KEYDOWN => key(top, msg.wParam as u16),
        _ => false,
    }
}

unsafe fn wheel(top: HWND, msg: &MSG) -> bool {
    // Control and the wheel ask for a zoom.
    if msg.wParam & 0x8 != 0 {
        return false;
    }
    let turned = f64::from((msg.wParam >> 16) as i16) / 120.;
    let shift = msg.wParam & 0x4 != 0;
    let (axis, turned, setting) = if msg.message == WM_MOUSEHWHEEL {
        (0, turned, SPI_GETWHEELSCROLLCHARS)
    } else {
        (usize::from(!shift), -turned, SPI_GETWHEELSCROLLLINES)
    };
    let mut lines = 3_u32;
    SystemParametersInfoW(setting, 0, (&raw mut lines).cast(), 0);
    let mut point = msg.pt;
    ScreenToClient(top, &mut point);
    // An editor or tree inside the area comes first while it can move.
    let under = WindowFromPoint(msg.pt);
    let inner = HOST.with(|slot| {
        let slot = slot.try_borrow().ok()?;
        let host = slot.as_ref()?;
        let child = host.children.iter().find(|child| child.hwnd == under)?;
        host.ui.scroll_of(child.index)?;
        matches!(
            host.ui.items[child.index].kind,
            Kind::TextArea | Kind::Tree(_)
        )
        .then_some(under)
    });
    if let Some(inner) = inner {
        let info = bar_info(inner, axis);
        let end = info.nMax - (info.nPage as i32 - 1).max(0);
        let room = if turned < 0. {
            info.nPos > info.nMin
        } else {
            info.nPos < end
        };
        if room {
            SendMessageW(inner, msg.message, msg.wParam, msg.lParam);
            return true;
        }
    }
    scroll(top, |host| {
        let logical = |value: i32| (f64::from(value) / host.scale).floor() as i32;
        let index = host.ui.scroll_at(logical(point.x), logical(point.y))?;
        let area = &host.ui.scrolls[index];
        let mut offset = area.offset;
        let mut delta = crate::scroll::wheel(area, axis, turned, lines);
        if axis == 1
            && host.ui.gestures[area.gestures.clone()]
                .iter()
                .any(|g| matches!(g, Gesture::Rows { .. }))
        {
            let carry = &host.areas[index].wheel_fraction;
            let mut rem = carry.get();
            delta = crate::row_reuse::pixels(delta, &mut rem);
            let at = offset[axis] + delta;
            carry.set(if at <= 0. || at >= area.limit()[axis] {
                0.
            } else {
                rem
            });
        }
        offset[axis] += delta;
        Some((index, offset))
    })
}

unsafe fn key(top: HWND, code: u16) -> bool {
    let key = match code {
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        _ => return false,
    };
    let focus = GetFocus();
    if [VK_SHIFT, VK_CONTROL, VK_MENU]
        .into_iter()
        .any(|key| GetKeyState(i32::from(key)) < 0)
        || (!focus.is_null() && has_composition(focus))
    {
        return false;
    }
    scroll(top, |host| {
        let item = if focus.is_null() || focus == top {
            None
        } else {
            Some(host.children.iter().find(|c| c.hwnd == focus)?.index)
        };
        crate::scroll::key(&host.ui, item, key)
    })
}

/// Keep the keyboard focus in sight. `before` had the focus before `msg`.
/// Clicks do not scroll the control under the pointer.
pub(super) unsafe fn follow_focus(top: HWND, msg: &MSG, before: HWND) {
    let focus = GetFocus();
    let typed = msg.message == WM_CHAR;
    if focus.is_null()
        || !(typed || (matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) && focus != before))
        || !is_area(GetParent(focus))
    {
        return;
    }
    reveal(top, focus, typed);
}

unsafe fn reveal(top: HWND, control: HWND, only_hidden: bool) {
    scroll(top, |host| {
        let item = host.children.iter().find(|c| c.hwnd == control)?.index;
        let index = host.ui.scroll_of(item)?;
        let area = &host.ui.scrolls[index];
        if only_hidden && host.ui.visible_rect(item).is_some() {
            return None;
        }
        let offset = crate::scroll::reveal(area, area.relative(host.ui.items[item].rect));
        (offset != area.offset).then_some((index, offset))
    });
}

impl Host {
    pub(super) fn native_offset(&self, area: &ScrollArea) -> [i32; 2] {
        area.offset.map(|n| (n * self.scale).round() as i32)
    }

    /// The pixels of an item in its native parent.
    pub(super) fn placed(&self, ui: &Ui, index: usize) -> [i32; 4] {
        let [x, y, w, h] = ui.items[index].rect.map(|n| self.px(n));
        match ui.scroll_of(index) {
            None => [x, y, w, h],
            Some(area) => {
                let area = &ui.scrolls[area];
                let [dx, dy] = self.native_offset(area);
                [
                    x - self.px(area.rect[0]) - dx,
                    y - self.px(area.rect[1]) - dy,
                    w,
                    h,
                ]
            }
        }
    }

    /// The pixels of an item's corner in the window, after scrolling.
    pub(super) fn corner(&self, index: usize) -> [i32; 2] {
        let [x, y, ..] = self.ui.items[index].rect.map(|n| self.px(n));
        match self.ui.scroll_of(index) {
            None => [x, y],
            Some(area) => {
                let [dx, dy] = self.native_offset(&self.ui.scrolls[area]);
                [x - dx, y - dy]
            }
        }
    }

    pub(super) fn native_parent(&self, hwnd: HWND, index: usize) -> HWND {
        self.ui
            .scroll_of(index)
            .map_or(hwnd, |area| self.areas[area].hwnd)
    }

    /// Create and size the windows of the areas in the mounted view. Returns
    /// the windows that are no longer needed.
    pub(super) unsafe fn mount_areas(&mut self, hwnd: HWND, old: &Ui) -> Vec<Area> {
        self.ui.keep_scroll(old);
        let mut previous: Vec<_> = std::mem::take(&mut self.areas)
            .into_iter()
            .map(Some)
            .collect();
        for index in 0..self.ui.scrolls.len() {
            let area = &self.ui.scrolls[index];
            let prior = old.scrolls.iter().position(|it| it.key == area.key);
            let kept = prior.and_then(|prior| previous.get_mut(prior)?.take());
            let fresh = kept.is_none();
            let native = match kept {
                Some(native) => native,
                None => {
                    let child = CreateWindowExW(
                        WS_EX_CONTROLPARENT | WS_EX_NOPARENTNOTIFY,
                        CLASS,
                        null(),
                        WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                        0,
                        0,
                        0,
                        0,
                        hwnd,
                        null_mut(),
                        GetModuleHandleW(null()),
                        null(),
                    );
                    self.assign_child_token(child);
                    Area {
                        hwnd: child,
                        position: [0; 2],
                        pending_rows: false,
                        pending_thumb: false,
                        canvas: None,
                        wheel_fraction: Cell::new(0.),
                        region: Vec::new(),
                    }
                }
            };
            if fresh || old.dark != self.ui.dark {
                // The bars take the theme of an editor's bar.
                self.native_palette(native.hwnd, &Kind::TextArea);
            }
            self.areas.push(native);
            self.fit_area(index);
            let same = prior.is_some_and(|prior| {
                old.scrolls[prior].rect == self.ui.scrolls[index].rect
                    && old.theme == self.ui.theme
                    && old.dark == self.ui.dark
                    && painted(old, prior).eq(painted(&self.ui, index))
            });
            if !same {
                InvalidateRect(self.areas[index].hwnd, null(), 0);
            }
        }
        previous.into_iter().flatten().collect()
    }

    /// Apply the rectangle and extent, and read the visible size. The controls
    /// are placed afterwards.
    pub(super) unsafe fn fit_area(&mut self, index: usize) {
        let hwnd = self.areas[index].hwnd;
        let area = &self.ui.scrolls[index];
        let [x, y, w, h] = area.rect.map(|n| self.px(n));
        let mut current = RECT::default();
        GetWindowRect(hwnd, &mut current);
        MapWindowPoints(
            null_mut(),
            GetParent(hwnd),
            (&raw mut current).cast::<POINT>(),
            2,
        );
        if [current.left, current.top, current.right, current.bottom] != [x, y, x + w, y + h] {
            SetWindowPos(
                hwnd,
                null_mut(),
                x,
                y,
                w.max(0),
                h.max(0),
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        let axes = [area.axes.horizontal(), area.axes.vertical()];
        let content = area.content;
        // One bar takes space from the other direction.
        for _ in 0..2 {
            for axis in 0..2 {
                let client = client_size(hwnd)[axis];
                let extent = if axes[axis] {
                    self.px(content[axis])
                } else {
                    0
                };
                let end = (extent - 1).max(0);
                // A page beyond the end hides the bar.
                let page = client.clamp(1, end + 1) as u32;
                let current = bar_info(hwnd, axis);
                if (current.nMax, current.nPage) == (end, page) {
                    continue;
                }
                let info = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_RANGE | SIF_PAGE,
                    nMax: end,
                    nPage: page,
                    ..Default::default()
                };
                SetScrollInfo(hwnd, BARS[axis], &info, 1);
            }
        }
        let client = client_size(hwnd);
        let scale = self.scale;
        let area = &mut self.ui.scrolls[index];
        area.viewport = client.map(|n| (f64::from(n) / scale).floor() as i32);
        area.offset = area.clamp(area.offset);
        let position = self.native_offset(&self.ui.scrolls[index]);
        if self.areas[index].position != position {
            self.areas[index].position = position;
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
        set_thumbs(hwnd, position);
    }

    /// Bring the native content to the offset of the mounted view.
    pub(super) unsafe fn move_area(&mut self, index: usize) {
        let wanted = self.native_offset(&self.ui.scrolls[index]);
        let area = &mut self.areas[index];
        let hwnd = area.hwnd;
        let [dx, dy] = [0, 1].map(|axis| area.position[axis] - wanted[axis]);
        if [dx, dy] == [0, 0] {
            return;
        }
        area.position = wanted;
        ScrollWindowEx(
            hwnd,
            dx,
            dy,
            null(),
            null(),
            null_mut(),
            null_mut(),
            SW_SCROLLCHILDREN | SW_INVALIDATE,
        );
        // A hidden window may leave its children where they are.
        for child in &self.children {
            if self.ui.scroll_of(child.index) != Some(index)
                || matches!(self.ui.items[child.index].kind, Kind::Calendar(_))
            {
                continue;
            }
            let [x, y, ..] = self.placed(&self.ui, child.index);
            if origin(child.hwnd) != [x, y] {
                SetWindowPos(
                    child.hwnd,
                    null_mut(),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
        if !crate::scroll::flat_backdrop(&self.ui, index)
            || looks::over_area(&self.ui, index).next().is_some()
        {
            // The background stays while the content moves over it.
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
        set_thumbs(hwnd, wanted);
    }

    /// Before surfaces learn whether they can be seen.
    pub(super) unsafe fn apply_scroll_requests(&mut self) {
        for index in crate::scroll::take_requests(&mut **self.app.get_mut(), &mut self.ui) {
            self.move_area(index);
        }
    }

    unsafe fn paint_area(&self, index: usize) {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Area);
        let hwnd = self.areas[index].hwnd;
        if let Some(canvas) = &self.areas[index].canvas {
            canvas.repainted();
        }
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let area = ps.rcPaint;
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        if w > 0 && h > 0 {
            // The layers would flicker on the screen while content moves.
            #[cfg(feature = "diagnostics")]
            let allocation = list_measure::span(list_measure::Stage::Buffer);
            let buffer = CreateCompatibleDC(dc);
            let bitmap = CreateCompatibleBitmap(dc, w, h);
            #[cfg(feature = "diagnostics")]
            drop(allocation);
            let previous = SelectObject(buffer, bitmap);
            // BeginPaint excludes visible child windows. A memory DC does
            // not, so it would render text and icons a second time beneath
            // the owner-drawn rows. Map the system region into bitmap space.
            let visible = CreateRectRgn(0, 0, 0, 0);
            if !visible.is_null() {
                let mut origin = POINT::default();
                if GetRandomRgn(dc, visible, SYSRGN as i32) == 1
                    && GetDCOrgEx(dc, &mut origin) != 0
                    && OffsetRgn(visible, -origin.x - area.left, -origin.y - area.top) != 0
                {
                    SelectClipRgn(buffer, visible);
                }
                DeleteObject(visible);
            }
            self.draw_area(buffer, index, area);
            #[cfg(feature = "diagnostics")]
            let _blit = list_measure::span(list_measure::Stage::Blit);
            BitBlt(dc, area.left, area.top, w, h, buffer, 0, 0, SRCCOPY);
            SelectObject(buffer, previous);
            DeleteObject(bitmap);
            DeleteDC(buffer);
        }
        EndPaint(hwnd, &ps);
    }

    /// Draw the part of the area at `part` into the corner of `dc`.
    pub(super) unsafe fn draw_area(&self, dc: HDC, index: usize, part: RECT) {
        self.draw_region(dc, index, part, None)
    }
    pub(super) unsafe fn draw_region(
        &self,
        dc: HDC,
        index: usize,
        part: RECT,
        gap: Option<&mut std::ops::Range<i32>>,
    ) {
        let area = &self.ui.scrolls[index];
        let canvas = RECT {
            left: 0,
            top: 0,
            right: part.right - part.left,
            bottom: part.bottom - part.top,
        };
        FillRect(dc, &canvas, self.base_brush());
        SetBkMode(dc, TRANSPARENT as i32);
        let [x, y] = [
            self.px(area.rect[0]) + part.left,
            self.px(area.rect[1]) + part.top,
        ];
        let [dx, dy] = self.native_offset(area);
        let below = 0..area.items.start;
        self.paint_items(
            dc,
            below.filter(|&i| self.ui.scroll_of(i).is_none()),
            [x, y],
        );
        let origin = [x + dx, y + dy];
        let painted = gap.is_some_and(|gap| {
            if self.paint_columns(dc, index, origin, gap) {
                return true;
            }
            *gap = 0..0;
            false
        });
        if !painted {
            self.paint_items(dc, area.items.clone(), origin);
        }
        self.paint_items(dc, looks::over_area(&self.ui, index), [x, y]);
    }

    /// Later decorations belong to the top-level window. Open the area there.
    pub(super) unsafe fn shape_areas(&mut self, hwnd: HWND) {
        for index in 0..self.areas.len() {
            let rect = self.ui.scrolls[index].rect;
            let shapes = self.cut_shapes(rect, surface::cutouts_above_area(&self.ui, index));
            if self.areas[index].region != shapes {
                set_region(self.areas[index].hwnd, &shapes);
                self.areas[index].region = shapes;
                self.invalidate(hwnd, rect);
            }
            // A thumb is a window and would lie on top of a shade.
            let shaded = surface::veils(&self.ui, index).next().is_some();
            bars::cover(self.areas[index].hwnd, shaded);
        }
        for child in &self.children {
            let item = &self.ui.items[child.index];
            if matches!(item.kind, Kind::TextArea) && self.ui.scroll_of(child.index).is_none() {
                let shaded = surface::shades(&self.ui, item.rect, child.index + 1);
                bars::cover(child.hwnd, { shaded }.next().is_some());
            }
        }
    }
}

/// What an area draws: the background and its own decorations. The offset is
/// not a part of it.
fn painted(ui: &Ui, area: usize) -> impl Iterator<Item = ([i32; 4], &Item, f64, Option<&Shadow>)> {
    let own = ui.scrolls[area].items.clone();
    (0..own.end)
        .filter(move |&i| own.contains(&i) || ui.scroll_of(i).is_none())
        .chain(looks::over_area(ui, area))
        .map(|i| {
            let shadow = ui.shadows.get(&i);
            (ui.place(i).1, &ui.items[i], ui.item_opacity(i), shadow)
        })
        .filter(|(_, item, ..)| control_key(item).is_none())
}

unsafe fn client_size(hwnd: HWND) -> [i32; 2] {
    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    [client.right, client.bottom]
}

unsafe fn origin(child: HWND) -> [i32; 2] {
    let mut rect = RECT::default();
    GetWindowRect(child, &mut rect);
    MapWindowPoints(
        null_mut(),
        GetParent(child),
        (&raw mut rect).cast::<POINT>(),
        2,
    );
    [rect.left, rect.top]
}

unsafe fn set_thumbs(hwnd: HWND, position: [i32; 2]) {
    update_position(hwnd, position, false);
    bars::sync(hwnd);
}

impl Area {
    pub(super) unsafe fn prepare_thumb(&mut self, position: [i32; 2]) {
        // Keep the native scroll position current for accessibility. Moving
        // the separate layered window too early can present the old rows.
        update_position(self.hwnd, position, true);
        self.pending_thumb = true;
    }

    pub(super) unsafe fn finish_thumb(&mut self, rows_copied: bool) {
        if std::mem::take(&mut self.pending_thumb) {
            bars::sync_area(self.hwnd, rows_copied);
        }
    }
}

unsafe fn update_position(hwnd: HWND, position: [i32; 2], repainting_rows: bool) {
    for axis in 0..2 {
        if bar_info(hwnd, axis).nPos == position[axis] {
            continue;
        }
        let info = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_POS,
            nPos: position[axis],
            ..Default::default()
        };
        SetScrollInfo(hwnd, BARS[axis], &info, i32::from(!repainting_rows));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    const EM_GETSEL: u32 = 0x00b0;
    const EM_SETSEL: u32 = 0x00b1;
    const RED: u32 = 0xff0000;
    const LIME: u32 = 0x00ff00;
    const NAVY: u32 = 0x000080;

    #[derive(Default)]
    struct Data {
        rows: Cell<i32>,
        label: RefCell<String>,
        request: RefCell<Option<ScrollRequest>>,
        wants_render: Cell<bool>,
        positions: RefCell<Vec<ScrollPosition>>,
        renders: Cell<usize>,
        away: Cell<bool>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
            assert_eq!(area, "list");
            self.0.positions.borrow_mut().push(position);
            self.0.wants_render.get()
        }
        fn take_scroll_request(&mut self) -> Option<ScrollRequest> {
            self.0.request.take()
        }
        fn title(&self) -> &str {
            "Areas"
        }
        fn size(&self) -> (i32, i32) {
            (480, 360)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let data = &self.0;
            data.renders.set(data.renders.get() + 1);
            let mut ui = Ui::default();
            ui.panel([0, 0, 480, 360], Fill::Rgb(NAVY), 0);
            if data.away.get() {
                return ui;
            }
            let rows = data.rows.get();
            ui.scroll_area(
                [20, 40, 200, 100],
                "list",
                ScrollAxes::Vertical,
                [0, rows * 40],
                |ui, [x, y, ..]| {
                    ui.panel([x, y, 160, 80], Fill::Rgb(RED), 0);
                    ui.text([x, y, 160, 20], &*data.label.borrow(), Style::Body);
                    ui.field([x, y + 40, 120, 32], "Name", "name", false);
                    ui.native_surface([x, y + 80, 100, 40], "view");
                    for row in 3..rows {
                        let id = Action::none().id(format!("row-{row}"));
                        let rect = [x, y + row * 40, 120, 40];
                        ui.button(rect, format!("Row {row}"), id, Button::Normal);
                    }
                },
            );
            // Above the area, as an open menu.
            ui.panel([120, 60, 60, 40], Fill::Rgb(LIME), 0);
            let id = Action::none().id("add");
            ui.button([300, 40, 60, 30], "Add", id, Button::Normal);
            ui
        }
    }

    unsafe fn host<T>(f: impl FnOnce(&mut Host) -> T) -> T {
        HOST.with(|slot| f(slot.borrow_mut().as_mut().unwrap()))
    }

    unsafe fn child(action: &str) -> HWND {
        host(|h| {
            let named = |c: &&Child| h.ui.items[c.index].action == action;
            h.children.iter().find(named).unwrap().hwnd
        })
    }

    unsafe fn offset() -> f64 {
        host(|h| h.ui.scrolls[0].offset[1])
    }

    fn run(test: impl FnOnce(HWND, &Data)) {
        let data = Rc::new(Data::default());
        data.rows.set(20);
        *data.label.borrow_mut() = "First".into();
        with_window(Model(data.clone()), false, |hwnd| test(hwnd, &data));
    }

    /// Every control is where the view puts it.
    unsafe fn check(label: &str) {
        host(|h| {
            for child in &h.children {
                let [x, y, ..] = h.placed(&h.ui, child.index);
                let item = &h.ui.items[child.index];
                assert_eq!(origin(child.hwnd), [x, y], "{label}: {}", item.action);
            }
        });
    }

    unsafe fn to(hwnd: HWND, y: f64) {
        scroll(hwnd, |_| Some((0, [0., y])));
    }

    #[test]
    fn native_calendar_keeps_its_month_bounds_across_theme_moves_and_replacement() {
        use onbit_core::forms::Date;
        run(|hwnd, _| unsafe {
            let date = Date::new(2026, 12, 20).unwrap();
            let mount = |rect, theme| {
                let mut ui = Ui::default();
                ui.calendar(rect, "Calendar", "date", date);
                ui.apply_theme(theme);
                host(|h| h.sync_controls(hwnd, ui, false));
                let w = child("date");
                let mut size = RECT::default();
                GetWindowRect(w, &mut size);
                assert_eq!(calendar::value(w), Some(date));
                let [x, y, width, height] = host(|h| h.placed(&h.ui, 0));
                let bounds = [size.right - size.left, size.bottom - size.top];
                assert!(bounds[0] <= width && bounds[1] <= height);
                assert_eq!(
                    origin(w),
                    [x + (width - bounds[0]) / 2, y + (height - bounds[1]) / 2]
                );
                (w, bounds, SendMessageW(w, WM_GETFONT, 0, 0))
            };
            let rect = [16, 2, 328, 240];
            let small = mount(rect, Theme::Light);
            assert_eq!(mount(rect, Theme::Dark), small);
            assert_eq!(mount([51, 12, 328, 240], Theme::Dark), small);
            let large = mount([0, 0, 460, 350], Theme::Light);
            assert_eq!(large.0, small.0);
            assert!(large.1[0] >= small.1[0]);
            assert_eq!(mount(rect, Theme::Light), small);
            host(|h| h.sync_controls(hwnd, Ui::default(), false));
            let fresh = mount(rect, Theme::Dark);
            assert_eq!((fresh.1, fresh.2), (small.1, small.2));
            SendMessageW(hwnd, WM_FONTCHANGE, 0, 0);
            assert_eq!(mount([3, 7, 328, 240], Theme::Light), fresh);
        });
    }

    #[test]
    fn replacing_sibling_groups_keeps_each_parent_visible_and_ordered() {
        fn buttons(ui: &mut Ui, prefix: &str, y: i32) {
            for i in 0..3 {
                let id = Action::none().id(format!("{prefix}-{i}"));
                ui.button(
                    [10 + i * 60, y, 56, 22],
                    format!("항목 {i}"),
                    id,
                    Button::Normal,
                );
            }
        }
        run(|hwnd, _| unsafe {
            for n in 0..3 {
                let mut ui = Ui::default();
                buttons(&mut ui, &format!("root{n}"), 2);
                for (key, y) in [("upper", 30), ("lower", 82)] {
                    ui.scroll_area(
                        [0, y, 210, 48],
                        key,
                        ScrollAxes::Vertical,
                        [210, 100],
                        |ui, _| {
                            buttons(ui, &format!("{key}{n}"), y + 4);
                        },
                    );
                }
                ui.field([10, 134, 172, 26], "이름", "persistent", false);
                let kept = (n > 0).then(|| child("persistent"));
                if let Some(field) = kept {
                    SetFocus(field);
                }
                host(|h| h.sync_controls(hwnd, ui, false));
                check("replaced");
                if let Some(field) = kept {
                    assert_eq!(child("persistent"), field);
                    assert_eq!(GetFocus(), field);
                }
                let [upper, lower] = host(|h| [h.areas[0].hwnd, h.areas[1].hwnd]);
                for (name, parent) in [("root", hwnd), ("upper", upper), ("lower", lower)] {
                    let mut previous: HWND = null_mut();
                    for i in (0..3).rev() {
                        let w = child(&format!("{name}{n}-{i}"));
                        assert_eq!(GetParent(w), parent);
                        assert_ne!(GetWindowLongPtrW(w, GWL_STYLE) & WS_VISIBLE as isize, 0);
                        assert_ne!(GetWindowLongPtrW(w, GWLP_USERDATA), 0);
                        if !previous.is_null() {
                            assert_eq!(GetWindow(previous, GW_HWNDNEXT), w);
                        }
                        previous = w;
                    }
                }
            }
        });
    }

    #[test]
    fn rotating_windows_keeps_the_ordered_siblings_still() {
        thread_local! {static CHANGES:Cell<usize>=const{Cell::new(0)};}
        unsafe extern "system" fn record(
            hwnd: HWND,
            msg: u32,
            wp: WPARAM,
            lp: LPARAM,
            _: usize,
            _: usize,
        ) -> LRESULT {
            if msg == WM_WINDOWPOSCHANGED && (*(lp as *const WINDOWPOS)).flags & SWP_NOZORDER == 0 {
                CHANGES.set(CHANGES.get() + 1);
            }
            editing::DefSubclassProc(hwnd, msg, wp, lp)
        }
        run(|_, _| unsafe {
            let area = host(|h| h.areas[0].hwnd);
            let ordered = || {
                let mut handles = Vec::new();
                let mut w = GetTopWindow(area);
                while !w.is_null() {
                    if GetWindowLongPtrW(w, GWLP_USERDATA) != 0 {
                        handles.push(w);
                    }
                    w = GetWindow(w, GW_HWNDNEXT);
                }
                handles
            };
            let mut desired = ordered();
            let original = desired.clone();
            for &w in &original {
                assert_ne!(editing::SetWindowSubclass(w, record, 5, 0), 0);
            }
            for block in [1, 0, 3, desired.len() - 1] {
                desired.rotate_left(block);
                CHANGES.set(0);
                order_windows(area, desired.iter().copied());
                assert_eq!(ordered(), desired);
                assert_eq!(CHANGES.get(), block.min(desired.len() - block));
            }
            // Ignore a parked sibling when the remaining controls move.
            let parked = desired.remove(2);
            let token = SetWindowLongPtrW(parked, GWLP_USERDATA, 0);
            desired.rotate_left(4);
            order_windows(area, desired.iter().copied());
            assert_eq!(ordered(), desired);
            assert_eq!(GetWindowLongPtrW(parked, GWLP_USERDATA), 0);
            SetWindowLongPtrW(parked, GWLP_USERDATA, token);
            for &w in &original {
                editing::RemoveWindowSubclass(w, record, 5);
            }
            order_windows(area, original.iter().copied());
            assert_eq!(ordered(), original);
        });
    }

    #[test]
    fn text_columns_match_normal_row_painting() {
        run(|_, _| unsafe {
            host(|h| {
                let screen = GetDC(null_mut());
                let dc = CreateCompatibleDC(screen);
                let saved = std::mem::take(&mut h.ui);
                let scale = h.scale;
                for zoom in [1., 1.5, 1.75] {
                    h.scale = zoom;
                    let mut ui = Ui::default();
                    let mut list = RowList::new("files");
                    list.set_uniform_rows(10000, 48);
                    list.show(&mut ui, [0, 0, 800, 576], |ui, [x, y, w, _], row| {
                        let i = row.index + 1;
                        ui.panel([x, y + 12, 5, 14], Fill::Rgb(0x2961f8), 0);
                        ui.icon([x + 12, y + 13, 20, 20], Icon::Folder, Style::Accent);
                        ui.text(
                            [x + 44, y + 2, w - 180, 22],
                            if i == 4 {
                                "한글".into()
                            } else {
                                format!("File {i}")
                            },
                            Style::Body,
                        );
                        ui.text(
                            [x + 44, y + 24, w - 180, 18],
                            if i == 9 {
                                "long text ".repeat(20)
                            } else {
                                format!("Document {i}")
                            },
                            Style::Muted,
                        );
                        ui.text(
                            [x + w - 122, y + 12, 110, 22],
                            format!("{i} KB"),
                            Style::Body,
                        );
                        format!("Name {i}")
                    });
                    ui.apply_theme(Theme::Light);
                    h.ui = ui;
                    assert!(crate::row_reuse::plain(&h.ui, 0));
                    let (w, height) = (h.px(800), h.px(576));
                    let bitmap = CreateCompatibleBitmap(screen, w, height);
                    let old = SelectObject(dc, bitmap);
                    SetBkMode(dc, TRANSPARENT as i32);
                    let paint = |columns: bool, strip: i32| {
                        let saved = SaveDC(dc);
                        PatBlt(dc, 0, 0, w, height, WHITENESS);
                        SetViewportOrgEx(dc, 0, 7, null_mut());
                        IntersectClipRect(dc, 0, strip, w, height);
                        let mut gap = 0..w;
                        if columns {
                            assert!(h.paint_columns(dc, 0, [0, 0], &mut gap));
                        } else {
                            h.paint_items(dc, h.ui.scrolls[0].items.clone(), [0, 0]);
                        }
                        RestoreDC(dc, saved);
                        GdiFlush();
                        gap
                    };
                    let pixels = || {
                        let mut data = vec![0u32; (w * height) as usize];
                        let mut info = BITMAPINFO::default();
                        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                        info.bmiHeader.biWidth = w;
                        info.bmiHeader.biHeight = -height;
                        info.bmiHeader.biPlanes = 1;
                        info.bmiHeader.biBitCount = 32;
                        SelectObject(dc, old);
                        assert_eq!(
                            GetDIBits(
                                dc,
                                bitmap,
                                0,
                                height as u32,
                                data.as_mut_ptr().cast(),
                                &mut info,
                                DIB_RGB_COLORS
                            ),
                            height
                        );
                        SelectObject(dc, bitmap);
                        data
                    };
                    for strip in [0, h.px(286), h.px(528)] {
                        paint(false, strip);
                        let before = pixels();
                        assert!(before.iter().any(|p| p & 0xffffff != 0xffffff));
                        let gap = paint(true, strip);
                        if strip == h.px(528) {
                            // The narrow strip only contains short labels.
                            assert!(gap.end - gap.start > w / 4);
                        } else {
                            // A long label in row nine crosses the centre.
                            assert!(gap.start >= gap.end);
                        }
                        for line in before.chunks_exact(w as usize) {
                            assert!(
                                line[gap.start as usize..gap.end as usize]
                                    .iter()
                                    .all(|p| p & 0xffffff == 0xffffff)
                            );
                        }
                        assert!(before == pixels(), "scale={zoom}, clip={strip}");
                    }

                    SelectObject(dc, old);
                    DeleteObject(bitmap);
                }
                h.ui = saved;
                h.scale = scale;
                DeleteDC(dc);
                ReleaseDC(null_mut(), screen);
            });
        });
    }

    #[test]
    fn controls_live_in_the_area_and_the_area_between_its_neighbours() {
        run(|hwnd, _| unsafe {
            check("mounted");
            host(|h| {
                let area = &h.areas[0];
                assert_eq!(origin(area.hwnd), [h.px(20), h.px(40)]);
                assert_eq!(GetParent(area.hwnd), hwnd);
                assert!(is_area(area.hwnd) && !is_area(hwnd));
                for child in &h.children {
                    let inside = h.ui.scroll_of(child.index).is_some();
                    let parent = if inside { area.hwnd } else { hwnd };
                    assert_eq!(GetParent(child.hwnd), parent);
                    assert!(owns(hwnd, child.hwnd));
                }
                // The later button is above the area.
                let last = h.children.last().unwrap().hwnd;
                assert_eq!(GetTopWindow(hwnd), last);
                assert_eq!(GetWindow(last, GW_HWNDNEXT), area.hwnd);
                // The bar lies over the content and takes no space.
                let [width, height] = h.ui.scrolls[0].viewport;
                assert_eq!(width, 200);
                assert_eq!(height, 100);
                // The menu opens the area.
                let region = CreateRectRgn(0, 0, 0, 0);
                GetWindowRgn(area.hwnd, region);
                assert_eq!(PtInRegion(region, h.px(120), h.px(40)), 0);
                assert_ne!(PtInRegion(region, h.px(90), h.px(40)), 0);
                DeleteObject(region);
            });
        });
    }

    #[test]
    fn crossing_the_row_buffer_edge_keeps_matching_buttons_in_place() {
        struct Files(RowList);
        impl Application for Files {
            fn title(&self) -> &str {
                "Rows"
            }
            fn initially_visible(&self) -> bool {
                false
            }
            fn size(&self) -> (i32, i32) {
                (800, 600)
            }
            fn value(&self, _: &str) -> &str {
                ""
            }
            fn edit(&mut self, _: &str, _: String) {}
            fn dispatch(&mut self, _: &Action) {}
            fn scrolled(&mut self, key: &str, p: ScrollPosition) -> bool {
                self.0.scrolled(key, p)
            }
            fn render(&self) -> Ui {
                let mut ui = Ui::default();
                self.0
                    .show(&mut ui, [0, 12, 800, 576], |ui, [x, y, w, _], row| {
                        let name = format!("File {}", row.index + 1);
                        ui.panel(
                            [x + 2, y + 2, 14, 14],
                            Fill::Rgb(0x120000 | row.index as u32),
                            0,
                        );
                        ui.text([x + 28, y + 3, w - 36, 22], &name, Style::Body);
                        name
                    });
                ui
            }
        }
        thread_local! {
            static MOVES: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
        }
        unsafe extern "system" fn track(
            w: HWND,
            msg: u32,
            wp: WPARAM,
            lp: LPARAM,
            id: usize,
            _: usize,
        ) -> LRESULT {
            if msg == WM_MOVE {
                MOVES.with_borrow_mut(|a| a.push(w));
            }
            if msg == WM_NCDESTROY {
                editing::RemoveWindowSubclass(w, track, id);
            }
            editing::DefSubclassProc(w, msg, wp, lp)
        }
        let mut files = RowList::new("files");
        files.set_uniform_rows(10_000, 48);
        files.select(["1"]);
        with_window(Files(files), false, |hwnd| unsafe {
            // A hidden area has no visible DC. Exercise the real blit without
            // activating the test window or making its pixels visible.
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                ex | (WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
            );
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            for scale in [1., 1.5, 1.75] {
                host(|h| {
                    h.scale = scale;
                    h.render(hwnd);
                    assert!(h.plain_rows(0));
                });
                let mut bitmap = None;
                for first in [6, 12, 18, 12, 6, 0, 9978, 9984, 9988, 9982, 9976, 0] {
                    let mut slots = HashMap::new();
                    host(|h| {
                        for child in &h.children {
                            let w = child.hwnd;
                            assert_ne!(editing::SetWindowSubclass(w, track, 51, 0), 0);
                            // A pending activation for the previous file must
                            // never be delivered to a newly bound row.
                            POSTED.with_borrow_mut(|set| set.insert(w as usize));
                            slots.insert(origin(w), (w, GetWindowLongPtrW(w, GWLP_USERDATA)));
                        }
                    });
                    MOVES.with_borrow_mut(Vec::clear);
                    let advance = || to(hwnd, f64::from(first * 48));
                    #[cfg(feature = "diagnostics")]
                    {
                        let events = list_measure::trace_during(advance);
                        if let Some(pos) = events.iter().position(|&name| name == "thumb_move") {
                            assert!(events[..pos].contains(&"paint_return"), "thumb at {first}");
                        }
                    }
                    #[cfg(not(feature = "diagnostics"))]
                    advance();
                    check("row after scroll");
                    host(|h| {
                        let mut moves = MOVES.with_borrow_mut(std::mem::take);
                        let count = moves.len();
                        moves.sort_unstable();
                        moves.dedup();
                        let canvas = h.areas[0].canvas.as_ref().unwrap();
                        for row in 0..12 {
                            let (backing, color) = canvas.sample(h.px(8), h.px(row * 48 + 10));
                            assert_eq!(*bitmap.get_or_insert(backing), backing);
                            assert_eq!(
                                color,
                                rgb(0x120000 | (first + row) as u32),
                                "pixels at {first}/{row}"
                            );
                        }
                        let mut retained = 0;
                        for child in &h.children {
                            if let Some(&(previous, token)) = slots.get(&origin(child.hwnd)) {
                                assert_eq!(child.hwnd, previous, "slot at {first}");
                                assert!(!moves.contains(&previous), "moved slot at {first}");
                                assert_ne!(GetWindowLongPtrW(previous, GWLP_USERDATA), token);
                                retained += 1;
                            }
                            let label = wide(control_label(&h.ui, child.index));
                            assert_eq!(
                                crate::focus::buttons::id(child.hwnd as usize).as_deref(),
                                Some(h.ui.items[child.index].action.as_str()),
                            );
                            let mut buf = vec![0; label.len() + 1];
                            let n = GetWindowTextW(child.hwnd, buf.as_mut_ptr(), buf.len() as i32);
                            assert_eq!(&buf[..=n as usize], &label);
                            assert_eq!(
                                GetWindowLongPtrW(child.hwnd, GWLP_ID),
                                (child.index + 100) as isize
                            );
                        }
                        assert!(retained >= 12, "visible slots at {first}");
                        assert_eq!(count, moves.len(), "row {first}");
                        assert_eq!(count, slots.len().min(h.children.len()) - retained);
                    });
                }
            }
        });
    }

    #[test]
    fn recycled_row_names_are_visible_during_scroll_and_after_settling() {
        run(|_, _| unsafe {
            let area = host(|h| h.areas[0].hwnd);
            let row = child("row-3");
            let read = || {
                let n = GetWindowTextLengthW(row);
                let mut text = vec![0; n as usize + 1];
                assert_eq!(GetWindowTextW(row, text.as_mut_ptr(), n + 1), n);
                text
            };
            assert!(row_names::update(area, row, "목록 31", true));
            assert_eq!(read(), wide("목록 31"));
            assert!(row_names::update(area, row, "목록 📁 42", true));
            assert_eq!(read(), wide("목록 📁 42"));
            SendMessageW(area, WM_TIMER, row_names::TIMER, 0);
            assert_eq!(read(), wide("목록 📁 42"));
            assert!(row_names::update(area, row, "다음", true));
            SetWindowTextW(row, wide("최종").as_ptr());
            SendMessageW(area, WM_TIMER, row_names::TIMER, 0);
            assert_eq!(read(), wide("최종"));
            assert!(row_names::update(area, row, "대기", true));
            row_names::set_now(row, "새 이름 📂");
            assert_eq!(read(), wide("새 이름 📂"));
            SendMessageW(area, WM_TIMER, row_names::TIMER, 0);
            assert_eq!(read(), wide("새 이름 📂"));
        })
    }

    #[test]
    fn row_position_precedes_the_thumb_and_a_copy_avoids_background_damage() {
        run(|hwnd, _| unsafe {
            ShowWindow(hwnd, SW_SHOWNA);
            to(hwnd, 100.);
            let area = host(|h| h.areas[0].hwnd);
            let thumb = bars::shown(area, 1).unwrap();
            UpdateWindow(thumb);
            let ordinary = GetWindowLongPtrW(thumb, GWL_EXSTYLE) as u32 & WS_EX_LAYERED == 0;
            let before = origin(thumb);
            let start = bar_info(area, 1).nPos;
            let pos = start + host(|h| h.px(300));
            let [w, h] = client_size(thumb);
            let pixel = |at: [i32; 2]| {
                let dc = GetDCEx(area, null_mut(), DCX_CACHE | DCX_CLIPSIBLINGS);
                let color = GetPixel(dc, at[0] + w / 2, at[1] + h / 2);
                ReleaseDC(area, dc);
                color
            };
            let filled = pixel(before);
            host(|h| h.areas[0].prepare_thumb([0, pos]));
            assert_eq!(bar_info(area, 1).nPos, pos);
            assert_eq!(origin(thumb), before);
            // The copy itself must never move a layered child while the
            // area DC is checked out. Exercise the real Win32 transfer.
            host(|h| {
                assert!(h.blit_rows(0));
                assert!(h.areas[0].pending_thumb);
            });
            assert_eq!(origin(thumb), before);
            let cleared = pixel(before);
            assert_eq!(GetUpdateRect(area, null_mut(), 0), 0);
            let finish = || host(|h| h.areas[0].finish_thumb(true));
            #[cfg(feature = "diagnostics")]
            assert_eq!(list_measure::thumb_moves_during(finish), 1);
            #[cfg(not(feature = "diagnostics"))]
            finish();
            let after = origin(thumb);
            assert!(after[1] >= before[1] + h);
            if ordinary {
                assert_ne!(filled, cleared);
                assert_eq!(pixel(before), cleared);
                assert_eq!(pixel(after), filled);
                assert_eq!(GetUpdateRect(area, null_mut(), 0), 0);
                assert_eq!(GetUpdateRect(thumb, null_mut(), 0), 0);
            }
            #[cfg(feature = "diagnostics")]
            assert_eq!(list_measure::thumb_moves_during(finish), 0);
            #[cfg(not(feature = "diagnostics"))]
            finish();
            assert_eq!(bars::shown(area, 1), Some(thumb));
            if ordinary {
                // A small change can leave the thumb on the same pixel.
                // The area copy overwrites its face even without a move.
                for next in [pos + 1, pos + 2] {
                    host(|h| {
                        h.areas[0].prepare_thumb([0, next]);
                        assert!(h.blit_rows(0));
                        h.areas[0].finish_thumb(true);
                    });
                    assert_eq!(pixel(origin(thumb)), filled);
                    assert_eq!(GetUpdateRect(area, null_mut(), 0), 0);
                }
                // Without a successful transfer Windows still has to erase
                // the old thumb. Do not discard the exposed area's damage.
                host(|h| {
                    h.areas[0].prepare_thumb([0, start]);
                    h.areas[0].finish_thumb(false);
                });
                assert_eq!(origin(thumb), before);
                assert_ne!(GetUpdateRect(area, null_mut(), 0), 0);
            }
        })
    }

    #[test]
    fn a_thumb_shows_over_the_content_after_it_moves_and_leaves_alone() {
        run(|hwnd, _| unsafe {
            let area = host(|h| {
                ShowWindow(hwnd, SW_SHOWNA);
                h.areas[0].hwnd
            });
            assert_eq!(bars::shown(area, 1), None);
            to(hwnd, 100.);
            let thumb = bars::shown(area, 1).expect("a thumb after scrolling");
            assert_eq!(GetParent(thumb), area);
            assert_eq!(bars::shown(area, 0), None, "nothing to scroll sideways");
            let mut client = RECT::default();
            GetClientRect(area, &mut client);
            assert_eq!(client.right, host(|h| h.px(200)));
            UpdateWindow(thumb);
            let before = origin(thumb);
            let start = bar_info(area, 1).nPos;
            for pos in [start + 30, start + 90, start + 160] {
                set_thumbs(area, [0, pos]);
                assert_eq!(bars::shown(area, 1), Some(thumb));
                assert!(origin(thumb)[1] > before[1]);
            }
            set_thumbs(area, [0, start]);
            assert_eq!(origin(thumb), before);
            // The time without use passes, and then the steps of the fade.
            for _ in 0..8 {
                SendMessageW(thumb, WM_TIMER, 0x4e46, 0);
            }
            assert_eq!(bars::shown(area, 1), None);
        });
    }

    #[test]
    fn scrolling_moves_controls_without_a_render() {
        run(|hwnd, data| unsafe {
            let area = host(|h| h.areas[0].hwnd);
            let field = child("name");
            SetWindowTextW(field, wide("한글 입력").as_ptr());
            SetFocus(field);
            SendMessageW(field, EM_SETSEL, 1, 3);
            let renders = data.renders.get();

            SendMessageW(area, WM_VSCROLL, SB_LINEDOWN as usize, 0);
            assert_eq!(offset(), 40.);
            check("line");
            SendMessageW(area, WM_VSCROLL, SB_PAGEDOWN as usize, 0);
            assert_eq!(offset(), 100.);
            check("page");
            SendMessageW(area, WM_VSCROLL, SB_BOTTOM as usize, 0);
            assert_eq!(offset(), 700.);
            check("end");
            assert_eq!(bar_info(area, 1).nPos, host(|h| h.px(700)));
            assert_eq!(data.renders.get(), renders);
            assert_eq!(data.positions.borrow().last().unwrap().offset, [0., 700.]);
            // The window itself stays hidden here, so no visibility is reported.
            host(|h| {
                let named = |item: &Item| surface::name(item) == Some("view");
                let index = h.ui.items.iter().position(named).unwrap();
                assert_eq!(h.ui.visible_rect(index), None);
            });
            assert_eq!(GetFocus(), field);
            assert_eq!(SendMessageW(field, EM_GETSEL, 0, 0), 1 | 3 << 16);
            assert_eq!(GetWindowTextLengthW(field), 5);

            // The wheel moves the area under the pointer.
            let mut point = host(|h| POINT {
                x: h.px(30),
                y: h.px(50),
            });
            ClientToScreen(hwnd, &mut point);
            let mut turn = MSG {
                hwnd,
                message: WM_MOUSEWHEEL,
                wParam: 120 << 16,
                pt: point,
                ..Default::default()
            };
            assert!(message(hwnd, &turn));
            let after = offset();
            assert!(after < 700.);
            check("wheel");
            // A precise device turns in small steps.
            turn.wParam = 12 << 16;
            assert!(message(hwnd, &turn));
            assert!(offset() < after && offset() > after - 20.);
            turn.pt.x += host(|h| h.px(300));
            assert!(!message(hwnd, &turn));
        });
    }

    #[test]
    fn a_render_keeps_windows_and_position() {
        run(|hwnd, data| unsafe {
            to(hwnd, 300.);
            let area = host(|h| h.areas[0].hwnd);
            let (field, row, add) = (child("name"), child("row-10"), child("add"));
            *data.label.borrow_mut() = "Changed".into();
            data.rows.set(24);
            host(|h| h.render(hwnd));
            check("more rows");
            assert_eq!(host(|h| h.areas[0].hwnd), area);
            assert_eq!(
                [child("name"), child("row-10"), child("add")],
                [field, row, add]
            );
            assert_eq!(offset(), 300.);

            // The application asks for rows while the content moves.
            data.wants_render.set(true);
            let renders = data.renders.get();
            to(hwnd, 500.);
            assert_eq!(data.renders.get(), renders + 1);
            assert_eq!(offset(), 500.);
            check("rows");
            data.wants_render.set(false);

            data.rows.set(6);
            host(|h| h.render(hwnd));
            assert_eq!(offset(), 140.);
            check("fewer rows");

            data.away.set(true);
            host(|h| h.render(hwnd));
            assert_eq!(IsWindow(area), 0);
            assert!(host(|h| h.areas.is_empty() && h.children.is_empty()));
            data.away.set(false);
            host(|h| h.render(hwnd));
            assert_eq!(offset(), 0.);
            check("back");
        });
    }

    #[test]
    fn requests_and_focus_reveal_controls() {
        run(|hwnd, data| unsafe {
            *data.request.borrow_mut() = Some(ScrollRequest::item("list", "row-10"));
            host(|h| h.render(hwnd));
            assert_eq!(offset(), 340.);
            check("request");
            let tab = MSG {
                message: WM_KEYDOWN,
                wParam: VK_TAB as usize,
                ..Default::default()
            };
            SetFocus(child("row-4"));
            follow_focus(hwnd, &tab, null_mut());
            assert_eq!(offset(), 152.);
            check("focus");
            // A click keeps the content under the pointer.
            SetFocus(child("row-15"));
            let click = MSG {
                message: WM_LBUTTONDOWN,
                ..tab
            };
            follow_focus(hwnd, &click, null_mut());
            assert_eq!(offset(), 152.);
            // Typing returns to an editor that is out of sight.
            SetFocus(child("name"));
            let typed = MSG {
                message: WM_CHAR,
                ..tab
            };
            follow_focus(hwnd, &typed, child("name"));
            assert_eq!(offset(), 32.);
            SetFocus(child("add"));
            follow_focus(hwnd, &tab, null_mut());
            assert_eq!(offset(), 32.);
        });
    }

    #[test]
    fn a_scale_change_keeps_the_position() {
        run(|hwnd, _| unsafe {
            to(hwnd, 333.);
            let scale = host(|h| h.scale);
            for next in [scale * 1.5, scale * 1.25, scale] {
                host(|h| {
                    h.scale = next;
                    h.render(hwnd);
                    let area = &h.areas[0];
                    assert_eq!(origin(area.hwnd), [h.px(20), h.px(40)]);
                    assert_eq!(area.position[1], (333. * next).round() as i32);
                });
                assert_eq!(offset(), 333.);
                check("scale");
            }
        });
    }

    #[test]
    fn the_area_draws_its_labels_over_the_window_behind_it() {
        run(|hwnd, _| unsafe {
            let screen = GetDC(null_mut());
            let pixels = |points: &[[i32; 2]]| {
                host(|h| {
                    let part = RECT {
                        left: 0,
                        top: 0,
                        right: h.px(180),
                        bottom: h.px(100),
                    };
                    let dc = CreateCompatibleDC(screen);
                    let bitmap = CreateCompatibleBitmap(screen, part.right, part.bottom);
                    let previous = SelectObject(dc, bitmap);
                    h.draw_area(dc, 0, part);
                    let found: Vec<_> = points
                        .iter()
                        .map(|&[x, y]| rgb(GetPixel(dc, h.px(x), h.px(y))))
                        .collect();
                    SelectObject(dc, previous);
                    DeleteObject(bitmap);
                    DeleteDC(dc);
                    found
                })
            };
            assert_eq!(
                pixels(&[[140, 50], [140, 90], [170, 50]]),
                [RED, NAVY, NAVY]
            );
            to(hwnd, 60.);
            assert_eq!(pixels(&[[140, 10], [140, 50]]), [RED, NAVY]);
            ReleaseDC(null_mut(), screen);
            // Buttons on the window's background find its color.
            host(|h| {
                let row = h.ui.items.iter().position(|it| it.action == "row-19");
                assert_eq!(button_background(&h.ui, row.unwrap()), Fill::Rgb(NAVY));
            });
        });
    }
}
