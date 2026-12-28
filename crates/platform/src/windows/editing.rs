use super::*;
use std::{rc::Rc, sync::OnceLock};
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows_sys::core::{BOOL, PCWSTR};

fn rich_edit_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| unsafe {
        !LoadLibraryExW(w!("Msftedit.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32).is_null()
    })
}

pub(super) fn multiline_class() -> PCWSTR {
    if rich_edit_available() {
        w!("RICHEDIT50W")
    } else {
        WC_EDITW
    }
}

// WS_EX_CLIENTEDGE paints an extra white inner bevel even on dark RichEdit controls.
unsafe fn themed_edge(dc: HDC, mut frame: RECT, outline: u32) {
    let old = SetDCBrushColor(dc, outline);
    let brush = GetStockObject(DC_BRUSH) as HBRUSH;
    FrameRect(dc, &frame, brush);
    InflateRect(&mut frame, -1, -1);
    FrameRect(dc, &frame, brush);
    SetDCBrushColor(dc, old);
}

pub(super) unsafe fn configure_multiline(hwnd: HWND, value: &str) {
    if rich_edit_available() {
        const EM_SETTEXTMODE: u32 = WM_USER + 89;
        const TM_PLAINTEXT: usize = 1;
        const TM_MULTILEVELUNDO: usize = 8;
        SendMessageW(hwnd, EM_SETTEXTMODE, TM_PLAINTEXT | TM_MULTILEVELUNDO, 0);
    }
    set_multiline(hwnd, value);
}

// Paint on the native non-client edge. The edit control still owns the
// selection, insertion point, scrollbars and composition window.
unsafe extern "system" fn multiline_focus(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    outline: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, multiline_focus, id);
    }
    let look = looks::dressed(hwnd);
    if look && msg == WM_NCPAINT {
        looks::paint_frame(hwnd);
        return 0;
    }
    let proposed = (msg == WM_NCCALCSIZE).then(|| *(lp as *const RECT));
    let result = DefSubclassProc(hwnd, msg, wp, lp);
    match msg {
        WM_NCDESTROY => looks::forget(hwnd),
        WM_NCCALCSIZE if look => {
            // Keep the room for the bar, which `bars` hands to the text.
            let rect = &mut *(lp as *mut RECT);
            let mut inner = proposed.expect("read above");
            let bar = (inner.right - rect.right) - (rect.left - inner.left);
            looks::inset(hwnd, &mut inner, None);
            inner.right -= bar;
            *rect = inner;
        }
        WM_PRINT if look => looks::frame(hwnd, wp as HDC),
        WM_ENABLE if look => looks::refresh(hwnd),
        WM_SETFOCUS | WM_KILLFOCUS if look => looks::refresh(hwnd),
        WM_SETFOCUS | WM_KILLFOCUS => {
            RedrawWindow(hwnd, null(), null_mut(), RDW_FRAME | RDW_INVALIDATE);
        }
        WM_NCPAINT | WM_PRINT => {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) == 0 {
                return result;
            }
            OffsetRect(&mut rect, -rect.left, -rect.top);
            let dc = if msg == WM_PRINT {
                wp as HDC
            } else {
                GetWindowDC(hwnd)
            };
            if !dc.is_null() {
                if GetFocus() == hwnd {
                    let brush = GetSysColorBrush(COLOR_HIGHLIGHT);
                    FrameRect(dc, &rect, brush);
                    InflateRect(&mut rect, -1, -1);
                    FrameRect(dc, &rect, brush);
                } else {
                    themed_edge(dc, rect, outline as u32);
                }
                if msg == WM_NCPAINT {
                    ReleaseDC(hwnd, dc);
                }
            }
        }
        _ => {}
    }
    result
}

pub(super) unsafe fn set_multiline(hwnd: HWND, value: &str) {
    let value = value.replace("\r\n", "\n").replace('\n', "\r\n");
    SetWindowTextW(hwnd, wide(&value).as_ptr());
}

pub(super) fn normalized(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub(super) unsafe fn range_pos(hwnd: HWND) -> i32 {
    const TBM_GETPOS: u32 = WM_USER;
    SendMessageW(hwnd, TBM_GETPOS, 0, 0) as i32
}

pub(super) unsafe fn multiline_theme(hwnd: HWND, theme: onbit_core::Theme) {
    SetWindowSubclass(
        hwnd,
        multiline_focus,
        1,
        rgb(theme.fill(Fill::Outline)) as usize,
    );
    if !rich_edit_available() {
        return;
    }
    if looks::dressed(hwnd) {
        looks::color_area(hwnd, true);
    } else {
        let fill = theme.fill(field_colors(false).0);
        disabled_text::attach(hwnd, fill, theme.ink(Style::Muted));
        set_colors(hwnd, theme.fill(Fill::Card), theme.ink(Style::Body));
    }
}

/// The colors of a text area with a look, in its present state.
pub(super) unsafe fn rich_colors(hwnd: HWND, fill: u32, ink: u32) {
    if rich_edit_available() {
        disabled_text::attach(hwnd, fill, ink);
        set_colors(hwnd, fill, ink);
    }
}

/// Rich Edit draws its own background and ignores the parent's CTLCOLOR.
unsafe fn set_colors(hwnd: HWND, fill: u32, ink: u32) {
    const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
    const EM_SETCHARFORMAT: u32 = WM_USER + 68;
    const CFM_COLOR: u32 = 0x4000_0000;

    #[repr(C)]
    struct CharFormat {
        size: u32,
        mask: u32,
        effects: u32,
        height: i32,
        offset: i32,
        color: COLORREF,
        charset: u8,
        pitch_and_family: u8,
        family: [u16; 32],
    }
    let format = CharFormat {
        size: std::mem::size_of::<CharFormat>() as u32,
        mask: CFM_COLOR,
        effects: 0,
        height: 0,
        offset: 0,
        color: rgb(ink),
        charset: 0,
        pitch_and_family: 0,
        family: [0; 32],
    };
    SendMessageW(hwnd, EM_SETBKGNDCOLOR, 0, rgb(fill) as isize);
    SendMessageW(
        hwnd,
        EM_SETCHARFORMAT,
        0,
        std::ptr::from_ref(&format) as isize,
    );
}

/// The room before and after the lines of a text area.
pub(super) unsafe fn area_margins(hwnd: HWND, [before, after]: [i32; 2]) {
    const BOTH: usize = (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize;
    let margins = (before & 0xffff) | after << 16;
    SendMessageW(hwnd, EM_SETMARGINS, BOTH, margins as isize);
}

/// Height and color of the first character, as Rich Edit reports them.
#[cfg(test)]
pub(super) unsafe fn char_format(hwnd: HWND) -> Option<(i32, COLORREF)> {
    const EM_GETCHARFORMAT: u32 = WM_USER + 58;
    // CHARFORMATW: size, mask, effects, height, offset, color, ...
    let mut format = [0u32; 23];
    format[0] = std::mem::size_of_val(&format) as u32;
    SendMessageW(hwnd, EM_GETCHARFORMAT, 0, format.as_mut_ptr() as isize);
    rich_edit_available().then_some((format[3] as i32, format[5]))
}

// comctl32's subclassing helpers let EDIT keep its native text, caret, selection and IME.
#[link(name = "comctl32")]
unsafe extern "system" {
    pub(super) fn SetWindowSubclass(
        hwnd: HWND,
        procedure: Subclass,
        id: usize,
        data: usize,
    ) -> BOOL;
    pub(super) fn RemoveWindowSubclass(hwnd: HWND, procedure: Subclass, id: usize) -> BOOL;
    pub(super) fn DefSubclassProc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT;
}

type Subclass = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;

struct LineLayout {
    focused: std::cell::Cell<bool>,
    height: std::cell::Cell<i32>,
    theme: std::cell::Cell<onbit_core::Theme>,
    placeholder: RefCell<Vec<u16>>,
    padding: std::cell::Cell<(i32, i32)>,
    /// The placeholder is on the screen.
    hinted: std::cell::Cell<bool>,
}

// The default Windows common controls do not always export GetWindowSubclass
// by name. Keep each edit's layout on its owner thread. A callback holds a
// reference across nested messages, even if one destroys the edit.
thread_local! {
    static LINES: RefCell<HashMap<usize, Rc<LineLayout>>> = RefCell::default();
}

fn line_layout(hwnd: HWND) -> Option<Rc<LineLayout>> {
    LINES.with_borrow(|lines| lines.get(&(hwnd as usize)).cloned())
}

impl LineLayout {
    unsafe fn hint_needs_paint(&self, hwnd: HWND) -> bool {
        let empty = GetWindowTextLengthW(hwnd) == 0 && !has_composition(hwnd);
        let hint = empty && !self.placeholder.borrow().is_empty();
        hint != self.hinted.get()
    }
}

pub(super) unsafe fn single_line_theme(hwnd: HWND, theme: onbit_core::Theme) {
    if let Some(layout) = line_layout(hwnd) {
        layout.theme.set(theme);
    }
}

#[cfg(feature = "diagnostics")]
pub(super) unsafe fn check_line(hwnd: HWND, dark: bool, text: &str) -> bool {
    line_layout(hwnd).is_some_and(|layout| {
        let layout = layout.as_ref();
        layout.theme.get().is_dark() == dark
            && layout
                .placeholder
                .borrow()
                .iter()
                .copied()
                .eq(text.encode_utf16())
    })
}

// Height of one line in the control's current font.
unsafe fn line_height(hwnd: HWND) -> Option<i32> {
    let dc = GetDC(hwnd);
    if dc.is_null() {
        return None;
    }
    let font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
    let previous = if font.is_null() {
        null_mut()
    } else {
        SelectObject(dc, font)
    };
    let mut metrics = TEXTMETRICW::default();
    let measured = GetTextMetricsW(dc, &mut metrics) != 0;
    if !previous.is_null() {
        SelectObject(dc, previous);
    }
    ReleaseDC(hwnd, dc);
    (measured && metrics.tmHeight > 0).then(|| metrics.tmHeight + 2)
}

pub(super) unsafe fn center_single_line(hwnd: HWND, theme: onbit_core::Theme) {
    let Some(height) = line_height(hwnd) else {
        return;
    };
    if let Some(layout) = line_layout(hwnd) {
        layout.height.set(height);
        layout.theme.set(theme);
        recalculate_frame(hwnd);
        return;
    }
    let layout = Rc::new(LineLayout {
        focused: std::cell::Cell::new(GetFocus() == hwnd),
        height: std::cell::Cell::new(height),
        theme: std::cell::Cell::new(theme),
        placeholder: RefCell::new(Vec::new()),
        padding: std::cell::Cell::new((0, 0)),
        hinted: std::cell::Cell::new(false),
    });
    if SetWindowSubclass(hwnd, single_line, 1, 0) == 0 {
        return;
    }
    LINES.with_borrow_mut(|lines| lines.insert(hwnd as usize, layout));
    recalculate_frame(hwnd);
}

pub(super) unsafe fn refit_single_line(hwnd: HWND) {
    if let Some(layout) = line_layout(hwnd)
        && let Some(height) = line_height(hwnd)
    {
        layout.height.set(height);
        recalculate_frame(hwnd);
    }
}

pub(super) unsafe fn recalculate_frame(hwnd: HWND) {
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

unsafe extern "system" fn single_line(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let Some(layout) = line_layout(hwnd) else {
        return DefSubclassProc(hwnd, message, wp, lp);
    };
    match message {
        WM_NCDESTROY => {
            RemoveWindowSubclass(hwnd, single_line, id);
            LINES.with_borrow_mut(|lines| lines.remove(&(hwnd as usize)));
            looks::forget(hwnd);
            DefSubclassProc(hwnd, message, wp, lp)
        }
        WM_NCCALCSIZE if lp != 0 && looks::dressed(hwnd) => {
            layout.padding.set((0, 0));
            looks::inset(hwnd, &mut *(lp as *mut RECT), Some(layout.height.get()));
            0
        }
        WM_NCPAINT if looks::dressed(hwnd) => {
            looks::paint_frame(hwnd);
            0
        }
        WM_PRINT if wp != 0 && looks::dressed(hwnd) => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            looks::frame(hwnd, wp as HDC);
            result
        }
        // The room around the text belongs to the field too.
        WM_NCHITTEST if looks::dressed(hwnd) => HTCLIENT as LRESULT,
        WM_ENABLE if looks::dressed(hwnd) => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            looks::refresh(hwnd);
            result
        }
        EM_SETCUEBANNER if lp != 0 => {
            let text = lp as *const u16;
            let mut len = 0;
            while *text.add(len) != 0 {
                len += 1;
            }
            layout
                .placeholder
                .replace(std::slice::from_raw_parts(text, len).to_vec());
            InvalidateRect(hwnd, null(), 0);
            1
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            layout.focused.set(message == WM_SETFOCUS);
            let result = DefSubclassProc(hwnd, message, wp, lp);
            if looks::dressed(hwnd) {
                looks::refresh(hwnd);
            }
            result
        }
        WM_PAINT if GetWindowTextLengthW(hwnd) == 0 && !has_composition(hwnd) => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            // The caret inverts what is under it, so it steps aside.
            let focused = layout.focused.get();
            if focused {
                HideCaret(hwnd);
            }
            layout.hinted.set(!layout.placeholder.borrow().is_empty());
            let dc = GetDC(hwnd);
            if !dc.is_null() {
                let mut rect = RECT::default();
                GetClientRect(hwnd, &mut rect);
                let margins = SendMessageW(hwnd, EM_GETMARGINS, 0, 0);
                rect.left += (margins & 0xffff) as i32;
                rect.right -= ((margins >> 16) & 0xffff) as i32;
                let font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
                let previous = SelectObject(dc, font);
                SetBkMode(dc, TRANSPARENT as i32);
                let ink =
                    looks::hint_color(hwnd).unwrap_or_else(|| layout.theme.get().ink(Style::Muted));
                SetTextColor(dc, rgb(ink));
                let text = layout.placeholder.borrow();
                if !text.is_empty() {
                    DrawTextW(
                        dc,
                        text.as_ptr(),
                        text.len() as i32,
                        &mut rect,
                        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }
                SelectObject(dc, previous);
                ReleaseDC(hwnd, dc);
            }
            if focused {
                ShowCaret(hwnd);
            }
            result
        }
        WM_PAINT => {
            layout.hinted.set(false);
            DefSubclassProc(hwnd, message, wp, lp)
        }
        // An edit draws only what it types, over the hint or next to it.
        WM_CHAR
        | WM_KEYDOWN
        | WM_SETTEXT
        | EM_REPLACESEL
        | WM_PASTE
        | WM_CUT
        | WM_CLEAR
        | WM_UNDO
        | EM_UNDO
        | WM_IME_STARTCOMPOSITION
        | WM_IME_COMPOSITION
        | WM_IME_CHAR
        | WM_IME_ENDCOMPOSITION => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            if layout.hint_needs_paint(hwnd) {
                InvalidateRect(hwnd, null(), 1);
            }
            result
        }
        WM_NCCALCSIZE if lp != 0 => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            // RECT is also the first field of NCCALCSIZE_PARAMS when wp is nonzero.
            let rect = &mut *(lp as *mut RECT);
            let extra = (rect.bottom - rect.top - layout.height.get()).max(0);
            let (top, bottom) = (extra / 2, extra - extra / 2);
            layout.padding.set((top, bottom));
            rect.top += top;
            rect.bottom -= bottom;
            if extra > 0 { 0 } else { result }
        }
        WM_PRINT if GetFocus() != hwnd && wp != 0 => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0 {
                OffsetRect(&mut rect, -rect.left, -rect.top);
                let dc = wp as HDC;
                let (_, edge) = field_colors(IsWindowEnabled(hwnd) != 0);
                themed_edge(dc, rect, rgb(layout.theme.get().fill(edge)));
            }
            result
        }
        WM_NCPAINT => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            let (top, bottom) = layout.padding.get();
            if top + bottom != 0 {
                paint_padding(hwnd, top, bottom, layout.theme.get());
            }
            result
        }
        WM_NCHITTEST => {
            let result = DefSubclassProc(hwnd, message, wp, lp);
            let (top, bottom) = layout.padding.get();
            if result != HTCLIENT as isize && top + bottom != 0 {
                let mut point = POINT {
                    x: (lp as u16 as i16) as i32,
                    y: ((lp >> 16) as u16 as i16) as i32,
                };
                let mut bounds = RECT::default();
                if ScreenToClient(hwnd, &mut point) != 0
                    && GetClientRect(hwnd, &mut bounds) != 0
                    && (0..bounds.right).contains(&point.x)
                    && (-top..bounds.bottom + bottom).contains(&point.y)
                {
                    return HTCLIENT as isize;
                }
            }
            result
        }
        _ => DefSubclassProc(hwnd, message, wp, lp),
    }
}

/// Fill and frame of a single line field. A disabled one is filled, because an
/// empty field would look the same.
pub(super) fn field_colors(enabled: bool) -> (Fill, Fill) {
    if enabled {
        (Fill::Card, Fill::Outline)
    } else {
        (Fill::Sidebar, Fill::Line)
    }
}

unsafe fn paint_padding(hwnd: HWND, top: i32, bottom: i32, theme: onbit_core::Theme) {
    let mut bounds = RECT::default();
    let mut window = RECT::default();
    let mut origin = POINT::default();
    if GetClientRect(hwnd, &mut bounds) == 0
        || GetWindowRect(hwnd, &mut window) == 0
        || ClientToScreen(hwnd, &mut origin) == 0
    {
        return;
    }
    let dc = GetWindowDC(hwnd);
    if dc.is_null() {
        return;
    }
    let (fill, edge) = field_colors(IsWindowEnabled(hwnd) != 0);
    SetDCBrushColor(dc, rgb(theme.fill(fill)));
    let brush = GetStockObject(DC_BRUSH) as HBRUSH;
    let left = origin.x - window.left;
    let right = left + bounds.right;
    let y = origin.y - window.top;
    let end = y + bounds.bottom;
    FillRect(
        dc,
        &RECT {
            left,
            top: y - top,
            right,
            bottom: y,
        },
        brush,
    );
    FillRect(
        dc,
        &RECT {
            left,
            top: end,
            right,
            bottom: end + bottom,
        },
        brush,
    );
    if GetFocus() != hwnd {
        let frame = RECT {
            left: 0,
            top: 0,
            right: window.right - window.left,
            bottom: window.bottom - window.top,
        };
        themed_edge(dc, frame, rgb(theme.fill(edge)));
    }
    ReleaseDC(hwnd, dc);
}

#[cfg(test)]
mod placeholder_tests {
    use super::*;

    #[test]
    fn refitting_hidden_fields_preserves_separate_hints_and_releases_their_layouts() {
        unsafe {
            let field = || {
                let edit = CreateWindowExW(
                    0,
                    WC_EDITW,
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    160,
                    25,
                    null_mut(),
                    null_mut(),
                    GetModuleHandleW(null()),
                    null(),
                );
                assert!(!edit.is_null());
                center_single_line(edit, onbit_core::Theme::Dark);
                edit
            };
            let first = field();
            let second = field();
            set_placeholder(first, "검색");
            set_placeholder(second, "Folder");
            center_single_line(first, onbit_core::Theme::Dark);
            refit_single_line(first);
            single_line_theme(first, onbit_core::Theme::Light);
            let check = |hwnd, hint: &str, dark| {
                let state = line_layout(hwnd).unwrap();
                let state = state.as_ref();
                assert_eq!(state.theme.get().is_dark(), dark);
                assert!(
                    state
                        .placeholder
                        .borrow()
                        .iter()
                        .copied()
                        .eq(hint.encode_utf16())
                );
            };
            check(first, "검색", false);
            check(second, "Folder", true);
            DestroyWindow(first);
            assert!(line_layout(first).is_none());
            check(second, "Folder", true);
            DestroyWindow(second);
            assert!(line_layout(second).is_none());
        }
    }

    #[test]
    fn a_focused_field_keeps_its_placeholder_until_it_holds_text() {
        unsafe {
            // USER keeps update regions only for shown windows. A fully
            // transparent one does not appear on the screen.
            let extra = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let edit = CreateWindowExW(
                extra,
                WC_EDITW,
                null(),
                WS_POPUP,
                0,
                0,
                200,
                30,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!edit.is_null());
            SetLayeredWindowAttributes(edit, 0, 0, LWA_ALPHA);
            center_single_line(edit, onbit_core::Theme::Dark);
            set_placeholder(edit, "Search");
            ShowWindow(edit, SW_SHOWNOACTIVATE);
            let layout = line_layout(edit).unwrap();
            let layout = layout.as_ref();
            layout.focused.set(true);
            // A noninteractive window station (e.g. SSH) keeps no update
            // regions even for WS_VISIBLE. Exercise the same paint handler
            // and transition decision there, keeping USER's region checks
            // on a visible desktop.
            let visible = IsWindowVisible(edit) != 0;
            let paint = || {
                if visible {
                    InvalidateRect(edit, null(), 1);
                    UpdateWindow(edit);
                } else {
                    SendMessageW(edit, WM_PAINT, 0, 0);
                }
                layout.hinted.get()
            };
            let dirty = || {
                if visible {
                    GetUpdateRect(edit, null_mut(), 0) != 0
                } else {
                    layout.hint_needs_paint(edit)
                }
            };
            assert!(paint());
            assert!(!dirty());
            SendMessageW(edit, WM_CHAR, 'a' as usize, 0);
            assert!(dirty(), "the first letter clears the hint");
            assert!(!paint());
            SendMessageW(edit, WM_CHAR, 'b' as usize, 0);
            assert_eq!(GetWindowTextLengthW(edit), 2);
            assert!(!paint());
            SendMessageW(edit, WM_SETTEXT, 0, wide("").as_ptr() as isize);
            assert!(dirty(), "an empty field shows it again");
            assert!(paint());
            DestroyWindow(edit);
        }
    }
}
