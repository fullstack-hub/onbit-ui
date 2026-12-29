//! Overlay scroll bars. A scrolled window keeps its standard scroll bar style,
//! and with it the wheel, the keys and what screen readers hear, but gives the
//! bar no room. A thin thumb window lies over the content while it is in use.
use super::*;
use crate::bars::{ACTIVE_ALPHA, ALPHA, FADE_MS, HIDE_MS, MARGIN, SHORTEST, STRIP, WIDE, WIDTH};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};
use windows_sys::Win32::UI::{
    HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
    Input::KeyboardAndMouse::{
        ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    },
};

const CLASS: windows_sys::core::PCWSTR = w!("OnbitScrollThumb");
const TIMER: usize = 0x4e46;
/// Sideways first, as the constants of the two bars.
const BARS: [SCROLLBAR_CONSTANTS; 2] = [SB_HORZ, SB_VERT];
const FADE_STEPS: u32 = 6;
const MOUSE_LEAVE: u32 = 0x02a3;

#[derive(Clone, Copy, Default)]
struct Thumb {
    target: isize,
    axis: usize,
    alpha: u8,
    shaped: bool,
    painted: Option<(u32, u32)>,
    /// The pointer is on the thumb.
    over: bool,
    /// Where the pointer and the content were when a drag began.
    drag: Option<(i32, i32)>,
}

#[derive(Clone, Copy, Default)]
struct Target {
    thumbs: [isize; 2],
    position: [i32; 2],
}

thread_local! {
    static THUMBS: RefCell<HashMap<isize, Thumb>> = RefCell::default();
    static TARGETS: RefCell<HashMap<isize, Target>> = RefCell::default();
    /// Scrolled windows under a shade of the window, which show no thumbs.
    static COVERED: RefCell<HashSet<isize>> = RefCell::default();
    /// The thumb color, and the surface to mix it with without transparency.
    static COLORS: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0x808080, 0)) };
}

pub(super) fn colors(color: u32, surface: u32) {
    COLORS.set((color, surface));
}

fn thumb(hwnd: HWND) -> Thumb {
    THUMBS.with_borrow(|all| all.get(&(hwnd as isize)).copied().unwrap_or_default())
}

fn edit(hwnd: HWND, change: impl FnOnce(&mut Thumb)) {
    THUMBS.with_borrow_mut(|all| {
        if let Some(thumb) = all.get_mut(&(hwnd as isize)) {
            change(thumb);
        }
    });
}

fn target(hwnd: HWND) -> Option<Target> {
    TARGETS.with_borrow(|all| all.get(&(hwnd as isize)).copied())
}

/// Position, visible length and first and last position along one axis.
unsafe fn metrics(hwnd: HWND, axis: usize) -> [i32; 4] {
    let mut info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_ALL,
        ..Default::default()
    };
    if GetScrollInfo(hwnd, BARS[axis], &mut info) == 0 {
        return [0; 4];
    }
    let page = info.nPage as i32;
    let last = (info.nMax - (page - 1).max(0)).max(info.nMin);
    [info.nPos, page, info.nMin, last]
}

/// The contrast theme of the system decides the color.
pub(super) unsafe fn high_contrast() -> bool {
    #[repr(C)]
    struct Contrast {
        size: u32,
        flags: u32,
        scheme: *mut u16,
    }
    const GET: u32 = 0x42;
    let mut contrast = Contrast {
        size: std::mem::size_of::<Contrast>() as u32,
        flags: 0,
        scheme: null_mut(),
    };
    SystemParametersInfoW(GET, contrast.size, (&raw mut contrast).cast(), 0) != 0
        && contrast.flags & 1 != 0
}

fn layered(hwnd: HWND) -> bool {
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0 }
}

unsafe fn set_alpha(hwnd: HWND, alpha: u8) {
    if thumb(hwnd).alpha == alpha {
        return;
    }
    edit(hwnd, |thumb| thumb.alpha = alpha);
    if layered(hwnd) {
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
    }
}

unsafe fn resting(active: bool) -> u8 {
    if high_contrast() {
        255
    } else {
        ((if active { ACTIVE_ALPHA } else { ALPHA }) * 255.) as u8
    }
}

/// The window that holds the thumbs of `target`: an area holds its own, so that
/// they are clipped with it. A thumb of an editor lies beside the editor.
unsafe fn holder(target: HWND) -> HWND {
    if scroll::is_area(target) {
        target
    } else {
        GetParent(target)
    }
}

unsafe fn create(owner: HWND, axis: usize) -> HWND {
    let instance = GetModuleHandleW(null());
    // Fails harmlessly once the class exists.
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(thumb_proc),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: CLASS,
        ..Default::default()
    });
    let make = |ex: u32| {
        CreateWindowExW(
            ex | WS_EX_NOPARENTNOTIFY,
            CLASS,
            null(),
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            holder(owner),
            null_mut(),
            instance,
            null(),
        )
    };
    let mut hwnd = make(WS_EX_LAYERED);
    if hwnd.is_null() {
        hwnd = make(0);
    }
    if !hwnd.is_null() {
        let thumb = Thumb {
            target: owner as isize,
            axis,
            ..Default::default()
        };
        THUMBS.with_borrow_mut(|all| all.insert(hwnd as isize, thumb));
        TARGETS.with_borrow_mut(|all| {
            all.entry(owner as isize).or_default().thumbs[axis] = hwnd as isize;
        });
    }
    hwnd
}

/// Place a thumb after the position of its content.
unsafe fn place(hwnd: HWND, rows_copied: bool) -> bool {
    let state = thumb(hwnd);
    let owner = state.target as HWND;
    let [position, page, first, last] = metrics(owner, state.axis);
    if last <= first {
        ShowWindow(hwnd, SW_HIDE);
        return false;
    }
    let mut client = RECT::default();
    GetClientRect(owner, &mut client);
    let parent = holder(owner);
    MapWindowPoints(owner, parent, (&raw mut client).cast::<POINT>(), 2);
    let scale = f64::from(GetDpiForWindow(owner)) / 96.;
    let px = |n: i32| (f64::from(n) * scale).round() as i32;
    let width = px(if state.over || state.drag.is_some() {
        WIDE
    } else {
        WIDTH
    });
    let margin = px(MARGIN);
    let corner = if metrics(owner, 1 - state.axis)[3] > metrics(owner, 1 - state.axis)[2] {
        px(STRIP)
    } else {
        0
    };
    let vertical = state.axis == 1;
    let track = if vertical {
        client.bottom - client.top
    } else {
        client.right - client.left
    } - corner
        - 2 * margin;
    let length =
        (i64::from(track) * i64::from(page) / i64::from(last - first + page).max(1)) as i32;
    let length = length.max(px(SHORTEST)).min(track.max(0));
    let along = margin
        + (i64::from(track - length) * i64::from(position - first) / i64::from(last - first))
            as i32;
    let [x, y, w, h] = if vertical {
        [
            client.right - margin - width,
            client.top + along,
            width,
            length,
        ]
    } else {
        [
            client.left + along,
            client.bottom - margin - width,
            length,
            width,
        ]
    };
    // Over the content, and under what already covers an editor.
    let mut above = HWND_TOP;
    if parent != owner {
        let previous = GetWindow(owner, GW_HWNDPREV);
        if previous == hwnd {
            above = GetWindow(hwnd, GW_HWNDPREV);
            if above.is_null() {
                above = HWND_TOP;
            }
        } else if !previous.is_null() {
            above = previous;
        }
    }
    let mut old = RECT::default();
    GetWindowRect(hwnd, &mut old);
    MapWindowPoints(null_mut(), parent, (&raw mut old).cast(), 2);
    let resized = old.right - old.left != w || old.bottom - old.top != h;
    let reorder = GetWindow(hwnd, GW_HWNDPREV) != above;
    // A successful row copy already painted the background underneath
    // the old thumb. Moving with normal invalidation dirties those same
    // rows again. Only a layered child retains its own pixels across the
    // copy. An ordinary child still needs reveal_inner to paint its face.
    let move_only = rows_copied
        && !resized
        && !reorder
        && state.shaped
        && !state.over
        && state.drag.is_none()
        && parent == owner
        && IsWindowVisible(hwnd) != 0
        && GetUpdateRect(hwnd, null_mut(), 0) == 0
        && state.painted == Some(COLORS.get())
        && state.alpha == resting(false);
    if move_only
        && ((old.left == x && old.top == y)
            || SetWindowPos(
                hwnd,
                null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOREDRAW | SWP_NOSENDCHANGING,
            ) != 0)
    {
        return layered(hwnd);
    }
    if resized || old.left != x || old.top != y || reorder {
        SetWindowPos(hwnd, above, x, y, w, h, SWP_NOACTIVATE);
    }
    // The rounded ends depend on the dimensions, not the scroll position.
    if !resized && state.shaped {
        return false;
    }
    let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, width, width);
    let shaped = SetWindowRgn(hwnd, region, 1) != 0;
    edit(hwnd, |s| s.shaped = shaped);
    if !shaped {
        DeleteObject(region);
    }
    false
}

unsafe fn reveal(hwnd: HWND) {
    reveal_inner(hwnd, false);
}

unsafe fn reveal_inner(hwnd: HWND, rows_copied: bool) {
    if place(hwnd, rows_copied) {
        SetTimer(hwnd, TIMER, HIDE_MS, None);
        return;
    }
    let state = thumb(hwnd);
    let [_, _, first, last] = metrics(state.target as HWND, state.axis);
    if last <= first {
        return;
    }
    set_alpha(hwnd, resting(state.over || state.drag.is_some()));
    if IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOWNA);
    }
    InvalidateRect(hwnd, null(), 0);
    if rows_copied {
        UpdateWindow(hwnd);
    }
    SetTimer(hwnd, TIMER, HIDE_MS, None);
}

/// Show the thumbs of a scrolled window for a while.
unsafe fn show(owner: HWND, rows_copied: bool) {
    let covered = COVERED.with_borrow(|all| all.contains(&(owner as isize)));
    if covered || IsWindowVisible(owner) == 0 {
        return;
    }
    for axis in 0..2 {
        let [_, _, first, last] = metrics(owner, axis);
        let mut hwnd = target(owner).map_or(0, |it| it.thumbs[axis]) as HWND;
        if hwnd.is_null() && last > first {
            hwnd = create(owner, axis);
        }
        if !hwnd.is_null() {
            reveal_inner(hwnd, rows_copied);
        }
    }
}

/// Follow the scrolled window: a position that moved shows the thumbs.
pub(super) unsafe fn sync(owner: HWND) {
    sync_area(owner, false)
}
pub(super) unsafe fn sync_area(owner: HWND, rows_copied: bool) {
    let now = [metrics(owner, 0)[0], metrics(owner, 1)[0]];
    let moved = TARGETS.with_borrow_mut(|all| {
        let known = all.entry(owner as isize).or_default();
        std::mem::replace(&mut known.position, now) != now
    });
    if moved {
        show(owner, rows_copied);
    } else if let Some(known) = target(owner) {
        for hwnd in known.thumbs.map(|it| it as HWND) {
            if !hwnd.is_null() && IsWindowVisible(hwnd) != 0 {
                place(hwnd, false);
            }
        }
    }
}

unsafe fn hide(owner: HWND) {
    if let Some(known) = target(owner) {
        for hwnd in known.thumbs.map(|it| it as HWND) {
            if !hwnd.is_null() {
                KillTimer(hwnd, TIMER);
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

/// Keep the thumbs of `owner` away while a shade lies over it.
pub(super) unsafe fn cover(owner: HWND, shaded: bool) {
    let key = owner as isize;
    if shaded {
        COVERED.with_borrow_mut(|all| all.insert(key));
        hide(owner);
    } else {
        COVERED.with_borrow_mut(|all| all.remove(&key));
    }
}

unsafe fn forget(owner: HWND) {
    COVERED.with_borrow_mut(|all| all.remove(&(owner as isize)));
    let known = TARGETS.with_borrow_mut(|all| all.remove(&(owner as isize)));
    for hwnd in known.into_iter().flat_map(|it| it.thumbs) {
        if hwnd != 0 && IsWindow(hwnd as HWND) != 0 {
            DestroyWindow(hwnd as HWND);
        }
    }
}

/// The non-client messages of a scroll area, whose bars take no room.
pub(super) unsafe fn area(hwnd: HWND, msg: u32, wp: WPARAM) -> Option<LRESULT> {
    match msg {
        WM_NCCALCSIZE | WM_NCPAINT => Some(0),
        WM_NCDESTROY => {
            forget(hwnd);
            None
        }
        WM_SHOWWINDOW if wp == 0 => {
            hide(hwnd);
            None
        }
        _ => None,
    }
}

/// Give the content of a multiline editor the room of its bar.
pub(super) unsafe fn editor(hwnd: HWND) {
    sync(hwnd);
    editing::SetWindowSubclass(hwnd, editor_proc, 6, 0);
    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
    );
}

unsafe extern "system" fn editor_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    const LINE_SCROLL: u32 = 0x00b6;
    let result = editing::DefSubclassProc(hwnd, msg, wp, lp);
    match msg {
        // Both forms of the message begin with the proposed client rectangle.
        WM_NCCALCSIZE if GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_VSCROLL != 0 => {
            (*(lp as *mut RECT)).right +=
                GetSystemMetricsForDpi(SM_CXVSCROLL, GetDpiForWindow(hwnd));
        }
        WM_MOUSEWHEEL | WM_KEYDOWN | WM_CHAR | WM_VSCROLL | WM_SIZE | WM_SETTEXT | WM_PASTE
        | WM_CUT | LINE_SCROLL | WM_LBUTTONUP => sync(hwnd),
        // A selection dragged past the edge scrolls.
        WM_MOUSEMOVE if wp & 1 != 0 => sync(hwnd),
        WM_SHOWWINDOW if wp == 0 => hide(hwnd),
        WM_NCDESTROY => {
            forget(hwnd);
            editing::RemoveWindowSubclass(hwnd, editor_proc, id);
        }
        _ => {}
    }
    result
}

/// The scrolled window at or around `hwnd`.
fn around(mut hwnd: HWND) -> Option<HWND> {
    while !hwnd.is_null() {
        if let Some(state) = THUMBS.with_borrow(|all| all.get(&(hwnd as isize)).copied()) {
            return Some(state.target as HWND);
        }
        if target(hwnd).is_some() {
            return Some(hwnd);
        }
        hwnd = unsafe { GetParent(hwnd) };
    }
    None
}

/// Whether `hwnd` is a thumb, which takes its press before the view below.
pub(super) fn is_thumb(hwnd: HWND) -> bool {
    THUMBS.with_borrow(|all| all.contains_key(&(hwnd as isize)))
}

/// A press beside a thumb that shows turns a page.
/// Returns whether the press was used.
pub(super) unsafe fn message(msg: &MSG) -> bool {
    if msg.message != WM_LBUTTONDOWN {
        return false;
    }
    let Some(owner) = around(msg.hwnd) else {
        return false;
    };
    let Some(known) = target(owner) else {
        return false;
    };
    let mut client = RECT::default();
    GetClientRect(owner, &mut client);
    let mut point = msg.pt;
    ScreenToClient(owner, &mut point);
    let strip = (f64::from(STRIP) * f64::from(GetDpiForWindow(owner)) / 96.).round() as i32;
    for (axis, hwnd) in known.thumbs.into_iter().enumerate() {
        let hwnd = hwnd as HWND;
        let (along, across, edge) = if axis == 1 {
            (point.y, point.x, client.right)
        } else {
            (point.x, point.y, client.bottom)
        };
        if hwnd.is_null()
            || hwnd == msg.hwnd
            || IsWindowVisible(hwnd) == 0
            || !(edge - strip..edge).contains(&across)
        {
            continue;
        }
        let mut at = RECT::default();
        GetWindowRect(hwnd, &mut at);
        MapWindowPoints(null_mut(), owner, (&raw mut at).cast::<POINT>(), 2);
        let start = if axis == 1 { at.top } else { at.left };
        let code = if along < start {
            SB_PAGEUP
        } else {
            SB_PAGEDOWN
        };
        let message = if axis == 1 { WM_VSCROLL } else { WM_HSCROLL };
        SendMessageW(owner, message, code as usize, 0);
        return true;
    }
    false
}

/// Move the content to a position of its bar.
unsafe fn move_to(owner: HWND, axis: usize, position: i32) {
    if scroll::is_area(owner) {
        let top = GetAncestor(owner, GA_ROOT);
        in_window(top, || {
            scroll::scroll(top, |host| {
                let index = host.areas.iter().position(|area| area.hwnd == owner)?;
                let mut offset = host.ui.scrolls[index].offset;
                offset[axis] = f64::from(position) / host.scale;
                Some((index, offset))
            })
        });
    } else {
        let code = SB_THUMBPOSITION as usize | ((position as usize & 0xffff) << 16);
        let message = if axis == 1 { WM_VSCROLL } else { WM_HSCROLL };
        SendMessageW(owner, message, code, 0);
    }
}

unsafe fn drag(hwnd: HWND, from: (i32, i32)) {
    let state = thumb(hwnd);
    let owner = state.target as HWND;
    let mut point = POINT::default();
    GetCursorPos(&mut point);
    let mut client = RECT::default();
    GetClientRect(owner, &mut client);
    let mut own = RECT::default();
    GetWindowRect(hwnd, &mut own);
    let (pointer, track, length) = if state.axis == 1 {
        (point.y, client.bottom, own.bottom - own.top)
    } else {
        (point.x, client.right, own.right - own.left)
    };
    let [_, _, first, last] = metrics(owner, state.axis);
    let room = (track - length).max(1);
    let moved = i64::from(pointer - from.0) * i64::from(last - first) / i64::from(room);
    let position = (i64::from(from.1) + moved).clamp(i64::from(first), i64::from(last)) as i32;
    move_to(owner, state.axis, position);
}

unsafe extern "system" fn thumb_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Both the layered and ordinary paths can reposition the child.
    // Record the OS notification, not an attempted SetWindowPos call.
    #[cfg(feature = "diagnostics")]
    if msg == WM_WINDOWPOSCHANGED && lp != 0 && (*(lp as *const WINDOWPOS)).flags & SWP_NOMOVE == 0
    {
        list_measure::mark("thumb_move");
    }
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            let (color, surface) = COLORS.get();
            edit(hwnd, |s| s.painted = Some((color, surface)));
            let color = if high_contrast() {
                GetSysColor(COLOR_WINDOWTEXT)
            } else if layered(hwnd) {
                rgb(color)
            } else {
                // Mixed by hand where a child window cannot be transparent.
                let alpha = f64::from(thumb(hwnd).alpha) / 255.;
                let part = |shift: u32| {
                    let [over, under] = [color, surface].map(|c| f64::from((c >> shift) & 255));
                    ((under + (over - under) * alpha).round() as u32) << shift
                };
                rgb(part(16) | part(8) | part(0))
            };
            let brush = CreateSolidBrush(color);
            FillRect(dc, &paint.rcPaint, brush);
            DeleteObject(brush);
            EndPaint(hwnd, &paint);
            0
        }
        WM_MOUSEMOVE => {
            if let Some(from) = thumb(hwnd).drag {
                drag(hwnd, from);
            } else if !thumb(hwnd).over {
                edit(hwnd, |thumb| thumb.over = true);
                let mut leave = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut leave);
                reveal(hwnd);
            }
            0
        }
        MOUSE_LEAVE => {
            edit(hwnd, |thumb| thumb.over = false);
            reveal(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            let state = thumb(hwnd);
            let along = if state.axis == 1 { point.y } else { point.x };
            let position = metrics(state.target as HWND, state.axis)[0];
            edit(hwnd, |thumb| thumb.drag = Some((along, position)));
            SetCapture(hwnd);
            reveal(hwnd);
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            0
        }
        WM_CAPTURECHANGED => {
            edit(hwnd, |thumb| thumb.drag = None);
            reveal(hwnd);
            0
        }
        WM_TIMER if wp == TIMER => {
            fade(hwnd);
            0
        }
        WM_NCDESTROY => {
            THUMBS.with_borrow_mut(|all| all.remove(&(hwnd as isize)));
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// One step after the thumb was last used. The timer ends with the thumb.
unsafe fn fade(hwnd: HWND) {
    let state = thumb(hwnd);
    if state.over || state.drag.is_some() {
        SetTimer(hwnd, TIMER, HIDE_MS, None);
        return;
    }
    let step = resting(false).div_ceil(FADE_STEPS as u8);
    let next = state.alpha.saturating_sub(step);
    if next == 0 || !layered(hwnd) || frames::reduced_motion() {
        KillTimer(hwnd, TIMER);
        ShowWindow(hwnd, SW_HIDE);
    } else {
        set_alpha(hwnd, next);
        SetTimer(hwnd, TIMER, FADE_MS / FADE_STEPS, None);
    }
}

/// The thumb of a scrolled window along one axis, if it shows.
#[cfg(test)]
pub(super) unsafe fn shown(owner: HWND, axis: usize) -> Option<HWND> {
    let hwnd = target(owner)?.thumbs[axis] as HWND;
    // The window itself may be hidden in a test.
    (!hwnd.is_null() && GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & WS_VISIBLE != 0).then_some(hwnd)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Model(String);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Editor bar"
        }
        fn size(&self) -> (i32, i32) {
            (240, 160)
        }
        fn value(&self, _: &str) -> &str {
            &self.0
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.text_area([20, 20, 200, 100], "Notes", "notes");
            ui
        }
    }

    #[test]
    fn a_multiline_editor_shows_no_system_bar() {
        let lines = "a\r\n".repeat(40);
        super::super::with_window(Model(lines), false, |hwnd| unsafe {
            // A fully transparent window does not appear on the screen.
            let extra = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
            let editor = HOST.with(|slot| {
                let slot = slot.borrow();
                slot.as_ref().unwrap().children[0].hwnd
            });
            RedrawWindow(
                hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN | RDW_FRAME,
            );
            let mut frame = RECT::default();
            GetWindowRect(editor, &mut frame);
            let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
            let dc = GetWindowDC(editor);
            // Blank room beside the short lines, and where the bar would be.
            let blank = GetPixel(dc, w / 2, h / 2);
            let edge: Vec<u32> = (4..16).map(|x| GetPixel(dc, w - x, h / 2)).collect();
            ReleaseDC(editor, dc);
            assert_eq!(edge, vec![blank; 12]);
        });
    }
}
