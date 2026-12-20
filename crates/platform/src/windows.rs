//! Win32 controls handle editing, keyboard input and native button semantics.
//! Only non-interactive panels, labels and glyphs use the system GDI painter.
#![allow(unsafe_op_in_unsafe_fn)]
use naru_core::*;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*, HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::GetFocus,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn rgb(col: u32) -> u32 {
    (col & 255) << 16 | col & 0xff00 | col >> 16
}
struct Host {
    app: Box<dyn Application>,
    ui: Ui,
    children: Vec<(usize, HWND)>,
    fonts: Vec<HFONT>,
    scale: f64,
}
thread_local! {static HOST:RefCell<Option<Host>>=const{RefCell::new(None)};}
fn glyph(name: &str) -> &'static str {
    match name.trim_end_matches(".fill") {
        "folder" | "folder.open" => "📁",
        "desktopcomputer" | "display" | "macmini" | "laptopcomputer" => "▣",
        "star" => "★",
        "magnifyingglass" => "⌕",
        "gearshape" => "⚙",
        "plus" => "+",
        "xmark" => "×",
        "cloud" => "☁",
        "house" => "⌂",
        "chevron.left" => "‹",
        "chevron.right" => "›",
        "terminal" => ">_",
        "photo" => "▧",
        "clock" => "◴",
        "trash" => "♲",
        _ => "◇",
    }
}
impl Host {
    fn px(&self, n: i32) -> i32 {
        (n as f64 * self.scale).round() as i32
    }
    unsafe fn font(&self, style: Style) -> HFONT {
        let (size, bold, mono) = style.font();
        CreateFontW(
            -self.px(size),
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            5,
            0,
            if mono { w!("Consolas") } else { w!("Segoe UI") },
        )
    }
    unsafe fn paint(&self, hwnd: HWND) {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        FillRect(dc, &ps.rcPaint, GetStockObject(WHITE_BRUSH));
        SetBkMode(dc, TRANSPARENT as i32);
        for item in &self.ui.items {
            let [x, y, w, h] = item.rect;
            let mut rect = RECT {
                left: self.px(x),
                top: self.px(y),
                right: self.px(x + w),
                bottom: self.px(y + h),
            };
            match &item.kind {
                Kind::Box(fill, r) => {
                    let brush = CreateSolidBrush(rgb(fill.rgb()));
                    let d = self.px(*r * 2);
                    let region = CreateRoundRectRgn(
                        rect.left,
                        rect.top,
                        rect.right + 1,
                        rect.bottom + 1,
                        d,
                        d,
                    );
                    FillRgn(dc, region, brush);
                    DeleteObject(region);
                    DeleteObject(brush);
                }
                Kind::Text(style) | Kind::Icon(_, style) => {
                    let (text, align) = if let Kind::Icon(n, _) = &item.kind {
                        (glyph(n), DT_CENTER)
                    } else {
                        (item.text.as_str(), DT_LEFT)
                    };
                    let font = self.font(*style);
                    let old = SelectObject(dc, font);
                    SetTextColor(dc, rgb(style.rgb()));
                    let lines = if text.contains('\n') {
                        DT_WORDBREAK
                    } else {
                        DT_SINGLELINE | DT_VCENTER
                    };
                    DrawTextW(
                        dc,
                        wide(text).as_ptr(),
                        -1,
                        &mut rect,
                        align | lines | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                    SelectObject(dc, old);
                    DeleteObject(font);
                }
                _ => {}
            }
        }
        EndPaint(hwnd, &ps);
    }
    unsafe fn render(&mut self, hwnd: HWND) {
        SendMessageW(hwnd, WM_SETREDRAW, 0, 0);
        for (_, h) in self.children.drain(..) {
            DestroyWindow(h);
        }
        for f in self.fonts.drain(..) {
            DeleteObject(f);
        }
        self.ui = self.app.render();
        let font = self.font(Style::Body);
        self.fonts.push(font);
        for (idx, item) in self.ui.items.iter().enumerate() {
            let [x, y, w, h] = item.rect;
            let (class, style, ex, text) = match &item.kind {
                Kind::Btn(b) => {
                    let flags = match b {
                        Button::Primary | Button::Selected => BS_DEFPUSHBUTTON,
                        Button::Row | Button::ActiveRow => BS_FLAT | BS_LEFT,
                        Button::Plain => BS_FLAT,
                        _ => BS_PUSHBUTTON,
                    };
                    (WC_BUTTONW, flags, 0, self.ui.accessible_name(idx))
                }
                Kind::Field(secret) => (
                    WC_EDITW,
                    ES_AUTOHSCROLL | if *secret { ES_PASSWORD } else { 0 },
                    WS_EX_CLIENTEDGE,
                    self.app.value(&item.action),
                ),
                Kind::Check(_) => (WC_BUTTONW, BS_AUTOCHECKBOX, 0, item.text.as_str()),
                Kind::Progress(_) => (PROGRESS_CLASSW, 0, 0, ""),
                _ => continue,
            };
            let child = CreateWindowExW(
                ex,
                class,
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | style as u32,
                self.px(x),
                self.px(y),
                self.px(w),
                self.px(h),
                hwnd,
                (idx + 100) as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            if child.is_null() {
                continue;
            }
            SendMessageW(child, WM_SETFONT, font as usize, 1);
            match item.kind {
                Kind::Field(_) => {
                    SendMessageW(
                        child,
                        EM_SETCUEBANNER,
                        0,
                        wide(&item.text).as_ptr() as isize,
                    );
                }
                Kind::Check(on) => {
                    SendMessageW(child, BM_SETCHECK, on as usize, 0);
                }
                Kind::Progress(p) => {
                    SendMessageW(child, PBM_SETPOS, (p * 100.) as usize, 0);
                }
                _ => {}
            }
            self.children.push((idx, child));
        }
        SendMessageW(hwnd, WM_SETREDRAW, 1, 0);
        RedrawWindow(
            hwnd,
            null(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_ERASE,
        );
    }
    unsafe fn activate(&mut self, hwnd: HWND, idx: usize) {
        if idx >= self.ui.items.len() {
            return;
        }
        for &(i, h) in &self.children {
            let item = &self.ui.items[i];
            if matches!(item.kind, Kind::Field(_)) {
                let n = GetWindowTextLengthW(h) + 1;
                let mut buf = vec![0; n as usize];
                let used = GetWindowTextW(h, buf.as_mut_ptr(), n);
                self.app.edit(
                    &item.action,
                    String::from_utf16_lossy(&buf[..used as usize]),
                );
            }
        }
        self.app.dispatch(&self.ui.items[idx].event());
        self.render(hwnd);
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_PAINT => HOST.with(|s| {
            if let Ok(h) = s.try_borrow()
                && let Some(host) = h.as_ref()
            {
                host.paint(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }),
        WM_COMMAND if wp >> 16 == 0 && wp >= 100 => {
            PostMessageW(hwnd, WM_APP, wp - 100, 0);
            0
        }
        WM_APP => {
            HOST.with(|s| {
                if let Some(h) = s.borrow_mut().as_mut() {
                    h.activate(hwnd, wp)
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
pub fn run(app: impl Application + 'static) {
    unsafe {
        SetProcessDPIAware();
        InitCommonControls();
        let instance = GetModuleHandleW(null());
        let class = w!("NaruNativeWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let (w, h) = app.size();
        let mut desktop = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut desktop as *mut RECT).cast(), 0);
        let scale = (GetDpiForSystem() as f64 / 96.)
            .min((desktop.right - desktop.left - 32) as f64 / w as f64)
            .min((desktop.bottom - desktop.top - 64) as f64 / h as f64);
        let mut host = Host {
            app: Box::new(app),
            scale,
            children: vec![],
            fonts: vec![],
            ui: Ui::default(),
        };
        let flags = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: host.px(w),
            bottom: host.px(h),
        };
        AdjustWindowRect(&mut rect, flags, 0);
        let hwnd = CreateWindowExW(
            0,
            class,
            wide(host.app.title()).as_ptr(),
            flags,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        assert!(!hwnd.is_null());
        host.render(hwnd);
        HOST.with(|s| *s.borrow_mut() = Some(host));
        ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN && msg.wParam == 13 {
                let id = GetDlgCtrlID(GetFocus());
                if id >= 100 {
                    PostMessageW(hwnd, WM_APP, (id - 100) as usize, 0);
                    continue;
                }
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
