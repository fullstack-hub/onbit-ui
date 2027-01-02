//! Win32 controls handle editing, keyboard input and native button semantics.
//! Owner-drawn buttons retain Win32 keyboard and accessibility semantics.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{
    surface,
    windows_state::{Field, WindowId, Windows},
};
use onbit_core::*;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    ptr::{null, null_mut},
};
use windows::{
    Win32::{
        Foundation::HWND as ComWindow,
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::Accessibility::{CLSID_AccPropServices, IAccPropServices, PROPID_ACC_NAME},
    },
    core::PCWSTR,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::*,
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
                GetWindowDpiAwarenessContext, SetProcessDpiAwarenessContext,
                SetThreadDpiAwarenessContext,
            },
            Input::{
                Ime::{
                    CPS_COMPLETE, GCS_COMPSTR, ImmGetCompositionStringW, ImmGetContext,
                    ImmNotifyIME, ImmReleaseContext, NI_COMPOSITIONSTR,
                },
                KeyboardAndMouse::{
                    GetFocus, GetKeyState, IsWindowEnabled, SetFocus, VK_CONTROL, VK_DOWN, VK_END,
                    VK_ESCAPE, VK_HOME, VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE,
                    VK_TAB, VK_UP,
                },
            },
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
struct Child {
    index: usize,
    hwnd: HWND,
    field_value: Option<String>,
    region: Vec<([i32; 4], i32)>,
}

struct Scene {
    key: String,
    ui: Ui,
    children: Vec<Child>,
}

struct Host {
    clock: crate::playback::Clock,
    app: RefCell<Box<dyn Application>>,
    ui: Ui,
    children: Vec<Child>,
    areas: Vec<scroll::Area>, // in the order of ui.scrolls
    scroll: crate::scroll::Tracker,
    // The same style can resolve to different faces for Hangul and Latin.
    fonts: RefCell<Vec<(Style, f64, bool, HFONT)>>,
    month_sizes: calendar::MonthSizes,
    row_metrics: fast_text::Cache,
    button_buffer: std::cell::Cell<Option<button::Scratch>>,
    icons: icons::NativeIcons,
    brushes: RefCell<Vec<(Fill, HBRUSH)>>,
    scene: Option<String>,
    cache: VecDeque<Scene>,
    created: usize,
    next_child_token: usize,
    revision: u64,
    full_rebuild: bool,
    paint_children: Cell<bool>,
    /// Delay of the running step timer.
    step: Option<u32>,
    scale: f64,
    // The scale that the native controls and fonts were sized for.
    laid_out: f64,
    names: Option<IAccPropServices>,
    tips: tooltips::Tips,
    /// Controls with a look under the pointer.
    hovered: Vec<HWND>,
}
#[derive(Default)]
pub(crate) struct WindowState {
    host: RefCell<Option<Host>>,
    input: RefCell<Option<events::Input>>,
    pointer: RefCell<crate::pointer::Pointer>,
    pub(crate) observer: RefCell<Option<crate::content::Observer>>,
    pub(crate) surfaces: RefCell<surface::Registry>,
    pub(crate) announced: RefCell<crate::accessibility::Tracker>,
    pub(crate) drag: RefCell<crate::drag::Tracker>,
    pub(crate) dialog: RefCell<crate::dialog::Slot>,
    panel: RefCell<Option<std::sync::Arc<dialogs::Shared>>>,
    cursor: std::cell::Cell<bool>,
    custom_cursor: RefCell<Option<cursor::Owned>>,
    drop_target: std::cell::Cell<bool>,
    pub(crate) wake: crate::wake::WakeQueue,
    frames: RefCell<frames::Frames>,
    fullscreen: RefCell<fullscreen::State>,
    dismissed_on: std::cell::Cell<HWND>,
    menu_dark: std::cell::Cell<bool>,
    pub(crate) frame: crate::frame::Frame,
    pub(crate) focus: crate::focus::Pending,
    pub(crate) button_ids: crate::focus::buttons::Ids,
    pub(crate) field_focus: crate::field_events::Focused,
    pub(crate) raw_keyboard: std::cell::Cell<bool>,
    pub(crate) limits: crate::limits::Stored,
}

thread_local! {
    pub(crate) static WINDOWS: Windows = Windows::default();
}
const HOST: Field<RefCell<Option<Host>>> = Field::new(|state| &state.host);

fn control_label(ui: &Ui, index: usize) -> &str {
    let name = ui.accessible_name(index);
    if !ui.items[index].text.is_empty() {
        return name;
    }
    match name {
        "chevron.left" => "뒤로",
        "chevron.right" => "앞으로",
        "arrow.up" => "홈",
        "sidebar.left" => "사이드바 표시 전환",
        "rectangle.split.2x1" => "분할 보기",
        "info.circle" => "파일 정보",
        "ellipsis.circle" => "더 보기",
        "xmark" => "닫기",
        _ => name,
    }
}
mod accessibility;
mod appearance;
mod bars;
mod button;
mod calendar;
mod chrome;
#[cfg(test)]
mod chrome_tests;
mod cues;
mod cursor;
mod dialogs;
mod disabled_text;
mod dpi;
mod dropping;
mod editing;
mod events;
mod fast_text;
mod field_events;
mod focus;
mod frames;
mod fullscreen;
mod icons;
mod items;
mod limits;
mod looks;
mod mixed;
mod pointer;
mod popup_scale;
mod repaint;
mod row_canvas;
mod row_names;
mod screen_gaps;
mod scroll;
mod stacking;
mod states;
mod surface_background;
mod tooltips;
mod tray;
mod typing;

use stacking::order_windows;

impl Host {
    fn px(&self, n: i32) -> i32 {
        (n as f64 * self.scale).round() as i32
    }
    unsafe fn font(&self, style: Style) -> HFONT {
        self.text_font(style, "")
    }
    unsafe fn text_font(&self, style: Style, text: &str) -> HFONT {
        let malgun = crate::fonts::use_malgun(style, text);
        let mut fonts = self.fonts.borrow_mut();
        if let Some((.., font)) = fonts.iter().find(|(cached, scale, korean, _)| {
            *korean == malgun && *scale == self.scale && crate::fonts::same_face(*cached, style)
        }) {
            return *font;
        }
        let font = crate::fonts::create(style, self.scale, malgun);
        if !font.is_null() {
            // Sizes chosen by the application are unbounded. Child windows
            // only hold the fixed faces, which stay cached.
            if fonts.len() >= 64
                && let Some(old) = fonts.iter().position(|(s, ..)| s.custom_font().is_some())
            {
                DeleteObject(fonts.remove(old).3);
            }
            fonts.push((style, self.scale, malgun, font));
        }
        font
    }
    unsafe fn brush(&self, fill: Fill) -> HBRUSH {
        let mut brushes = self.brushes.borrow_mut();
        if let Some((_, brush)) = brushes.iter().find(|(cached, _)| *cached == fill) {
            return *brush;
        }
        let brush = CreateSolidBrush(rgb(fill.rgb()));
        if !brush.is_null() {
            if brushes.len() >= 128 {
                let (_, old) = brushes.remove(0);
                DeleteObject(old);
            }
            brushes.push((fill, brush));
        }
        brush
    }

    unsafe fn paint(&self, hwnd: HWND) {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Window);
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        // WS_CLIPCHILDREN leaves the old pixels under newly visible controls.
        // Their owner draw needs a readable host, which it lacks during render.
        // BeginPaint has validated the parent. Flush pending child paints before
        // copying the new background to the window.
        if self.paint_children.take() {
            RedrawWindow(hwnd, null(), null_mut(), RDW_UPDATENOW | RDW_ALLCHILDREN);
        }
        let area = ps.rcPaint;
        let (w, h) = (area.right - area.left, area.bottom - area.top);
        if w > 0 && h > 0 {
            // The background would flash through a picture that changes, such
            // as a video, if the layers went to the screen one by one.
            #[cfg(feature = "diagnostics")]
            let allocation = list_measure::span(list_measure::Stage::Buffer);
            let buffer = CreateCompatibleDC(dc);
            let bitmap = CreateCompatibleBitmap(dc, w, h);
            #[cfg(feature = "diagnostics")]
            drop(allocation);
            if buffer.is_null() || bitmap.is_null() {
                self.draw_window(dc, hwnd, area);
            } else {
                let previous = SelectObject(buffer, bitmap);
                SetViewportOrgEx(buffer, -area.left, -area.top, null_mut());
                self.draw_window(buffer, hwnd, area);
                #[cfg(feature = "diagnostics")]
                let _blit = list_measure::span(list_measure::Stage::Blit);
                BitBlt(
                    dc, area.left, area.top, w, h, buffer, area.left, area.top, SRCCOPY,
                );
                SelectObject(buffer, previous);
            }
            DeleteObject(bitmap);
            DeleteDC(buffer);
        }
        EndPaint(hwnd, &ps);
    }
    /// Draw the part of the window at `part` in window coordinates.
    unsafe fn draw_window(&self, dc: HDC, hwnd: HWND, part: RECT) {
        // An opaque base already covers the invalid area. Avoid clearing it twice.
        let covered = self.ui.items.first().is_some_and(|item| {
            let [x, y, w, h] = item.rect;
            matches!(item.kind, Kind::Box(fill, 0) if opaque(fill))
                && self.ui.scroll_of(0).is_none()
                && self.ui.item_opacity(0) >= 1.
                && self.px(x) <= part.left
                && self.px(y) <= part.top
                && self.px(x + w) >= part.right
                && self.px(y + h) >= part.bottom
        });
        if !covered {
            FillRect(dc, &part, self.base_brush());
        }
        SetBkMode(dc, TRANSPARENT as i32);
        let items = (0..self.ui.items.len()).filter(|&i| self.ui.scroll_of(i).is_none());
        self.paint_items(dc, items, [0, 0]);
        chrome::paint(self, hwnd, dc);
    }
    unsafe fn base_brush(&self) -> HBRUSH {
        if crate::frame::popup().is_some_and(|popup| popup.transparent) {
            self.brush(chrome::background(&self.ui, Fill::Canvas))
        } else if self.ui.dark {
            self.brush(Fill::Rgb(self.ui.theme.fill(Fill::Canvas)))
        } else {
            GetStockObject(WHITE_BRUSH)
        }
    }
    // Labels, boxes and images. `origin` is the pixel of the window that comes
    // to the corner of `dc`.
    unsafe fn paint_items(
        &self,
        dc: HDC,
        items: impl Iterator<Item = usize>,
        [left, top]: [i32; 2],
    ) {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Items);
        let focus = GetFocus();
        let focused_trigger = self.children.iter().find_map(|child| {
            let item = &self.ui.items[child.index];
            (focus == child.hwnd
                && SendMessageW(child.hwnd, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize == 0
                && self.ui.gestures.iter().any(
                    |g| matches!(g, Gesture::Choice { trigger, open: false, .. } if trigger == &item.action),
                ))
            .then_some(item.rect)
        });
        let rows = self
            .ui
            .gestures
            .iter()
            .any(|g| matches!(g, Gesture::Rows { .. }));
        // During a list blit the exposed strip is rectangular. Avoid a
        // GDI visibility query (and possible batch flush) for every item.
        let mut clip = RECT::default();
        let simple = rows && GetClipBox(dc, &mut clip) == SIMPLEREGION;
        for index in items {
            let item = &self.ui.items[index];
            if matches!(item.kind, Kind::Btn(_)) {
                continue;
            }
            let opacity = self.ui.item_opacity(index);
            let [x, y, w, h] = item.rect;
            let rect = RECT {
                left: self.px(x) - left,
                top: self.px(y) - top,
                right: self.px(x + w) - left,
                bottom: self.px(y + h) - top,
            };
            if let Some(&shadow) = self.ui.shadows.get(&index)
                && let Kind::Box(_, radius) = item.kind
            {
                let opacity = shadow.opacity * opacity;
                let shadow = Shadow { opacity, ..shadow };
                looks::cast(dc, rect, radius, shadow, self.scale);
            }
            if simple {
                if rect.bottom <= clip.top
                    || rect.top >= clip.bottom
                    || rect.left >= clip.right
                    || rect.right <= clip.left
                {
                    continue;
                }
            } else if RectVisible(dc, &rect) == 0 {
                continue;
            }
            let mut area = rect;
            if matches!(item.kind, Kind::Box(..)) {
                area.right += 1;
                area.bottom += 1;
            }
            items::blended(dc, area, opacity, |dc| match &item.kind {
                Kind::Image(raster) => images::draw(dc, rect, raster),
                Kind::Box(fill, r) => {
                    let mut rect = rect;
                    rect.right += 1;
                    rect.bottom += 1;
                    let is_trigger_edge = focused_trigger.is_some_and(|[a, b, c, d]| {
                        x == a - 6 && y == b - 1 && w == c + 12 && h == d + 2
                    });
                    let fill = if is_trigger_edge {
                        Fill::Rgb(self.ui.theme.primary())
                    } else {
                        *fill
                    };
                    #[cfg(feature = "diagnostics")]
                    let _panel = list_measure::span(list_measure::Stage::Panel);
                    self.fill_box(dc, rect, fill, *r);
                }
                Kind::Text(style) | Kind::Icon(_, style) => {
                    #[cfg(feature = "diagnostics")]
                    let _label = list_measure::span(if matches!(item.kind, Kind::Icon(..)) {
                        list_measure::Stage::Icon
                    } else {
                        list_measure::Stage::Text
                    });
                    self.draw_label(dc, item, *style, rect, rows);
                }
                _ => {}
            });
        }
    }
    // A box in physical pixels, with a logical corner radius.
    unsafe fn fill_box(&self, dc: HDC, rect: RECT, fill: Fill, radius: i32) {
        if let Fill::Gradient(gradient) = fill {
            let size = (rect.right - rect.left, rect.bottom - rect.top);
            if let Some(raster) = gradient_raster(gradient, size, self.px(radius)) {
                images::draw(dc, rect, &raster);
            }
        } else if radius == 0 {
            FillRect(dc, &rect, self.brush(fill));
        } else if self.smooth() {
            // The region of a GDI box ends one pixel earlier.
            let mut rect = rect;
            rect.right -= 1;
            rect.bottom -= 1;
            looks::shape(dc, rect, self.px(radius), Some(fill.rgb()), None);
        } else {
            appearance::rounded(dc, rect, self.px(radius), self.brush(fill));
        }
    }
    // Repaint what the parent shows behind the child window at `child`, up to
    // the items before `end`. GDI clips the parts outside the child.
    unsafe fn backdrop(&self, dc: HDC, area: RECT, child: usize, end: usize) {
        match backing(&self.ui, child, end) {
            Some((j, fill, radius))
                if matches!(fill, Fill::Gradient(_)) || self.ui.item_opacity(j) < 1. =>
            {
                let opacity = self.ui.item_opacity(j);
                // Corners and transparency show what lies below the box.
                if radius > 0 || !opaque(fill) || opacity < 1. {
                    self.backdrop(dc, area, child, j);
                }
                // A box behind a scroll area does not move with the child.
                let [x, y] = self.corner(child);
                let [left, top] = self.corner(j);
                let [a, b, c, d] = self.ui.items[j].rect;
                let rect = RECT {
                    left: left - x,
                    top: top - y,
                    right: left - x + self.px(a + c) - self.px(a) + 1,
                    bottom: top - y + self.px(b + d) - self.px(b) + 1,
                };
                items::blended(dc, rect, opacity, |dc| {
                    self.fill_box(dc, rect, fill, radius)
                });
            }
            found => {
                let fill = found.map_or_else(
                    || chrome::background(&self.ui, Fill::Card),
                    |(_, fill, _)| fill,
                );
                FillRect(dc, &area, self.brush(fill));
            }
        }
    }
    unsafe fn draw_label(&self, dc: HDC, item: &Item, style: Style, mut rect: RECT, rows: bool) {
        if let Kind::Icon(name, _) = &item.kind {
            match self.ui.vector_icon(name) {
                Some(icon) => items::vector_icon(dc, rect, icon, style.rgb()),
                None => self.icons.draw(dc, name, style, rect),
            }
            return;
        }
        let text = item.text.as_str();
        let font = self.text_font(style, text);
        let old = SelectObject(dc, font);
        if item.syntax.is_some() {
            item.styled_parts(self.ui.theme, style, |part, ink| {
                if rect.left >= rect.right {
                    return;
                }
                let part = wide(&crate::fonts::drawable(part));
                SetTextColor(dc, rgb(ink));
                let mut size = windows_sys::Win32::Foundation::SIZE::default();
                GetTextExtentPoint32W(dc, part.as_ptr(), part.len() as i32 - 1, &mut size);
                DrawTextW(
                    dc,
                    part.as_ptr(),
                    -1,
                    &mut rect,
                    DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );
                rect.left += size.cx;
            });
            SelectObject(dc, old);
            return;
        }
        SetTextColor(dc, rgb(style.rgb()));
        self.draw_plain_text(dc, item, font, style, rect, rows);
        SelectObject(dc, old);
    }

    unsafe fn draw_plain_text(
        &self,
        dc: HDC,
        item: &Item,
        font: HFONT,
        style: Style,
        mut rect: RECT,
        rows: bool,
    ) {
        let text = item.text.as_str();
        let lines = if text.contains('\n') {
            DT_WORDBREAK
        } else {
            DT_SINGLELINE | DT_VCENTER
        };
        // Small rows use the same fixed bound as the cached GDI advances.
        // Leave the normal Unicode conversion and joiner handling intact.
        let mut buf = [0u16; 129];
        let owned;
        let text = if rows && text.len() < buf.len() && text.is_ascii() {
            for (out, byte) in buf.iter_mut().zip(text.bytes()) {
                *out = u16::from(byte);
            }
            &buf[..=text.len()]
        } else {
            owned = wide(&crate::fonts::drawable(text));
            &owned[..]
        };
        if style.custom_font().is_some()
            || item.centered
            || lines != (DT_SINGLELINE | DT_VCENTER)
            || !(rows && self.row_metrics.draw(dc, font, text, &rect)
                || fast_text::draw(dc, text, &rect, false))
        {
            DrawTextW(
                dc,
                text.as_ptr(),
                -1,
                &mut rect,
                (if item.centered { DT_CENTER } else { DT_LEFT })
                    | lines
                    | DT_END_ELLIPSIS
                    | DT_NOPREFIX,
            );
        }
    }
    unsafe fn picker_accessibility(&self, hwnd: HWND, part: Option<forms::PickerPart>) {
        use windows::Win32::{
            System::Variant::VARIANT,
            UI::Accessibility::{
                PROPID_ACC_DESCRIPTION, PROPID_ACC_ROLE, ROLE_SYSTEM_BUTTONDROPDOWN,
                ROLE_SYSTEM_LISTITEM,
            },
        };
        let Some(names) = &self.names else { return };
        let win = ComWindow(hwnd);
        let client = OBJID_CLIENT as u32;
        if let Some(part) = part {
            let role = match part {
                forms::PickerPart::Trigger(_) => ROLE_SYSTEM_BUTTONDROPDOWN,
                forms::PickerPart::Option(_) => ROLE_SYSTEM_LISTITEM,
            };
            let _ = names.SetHwndProp(win, client, 0, PROPID_ACC_ROLE, &VARIANT::from(role as i32));
            let _ = names.SetHwndPropStr(
                win,
                client,
                0,
                PROPID_ACC_DESCRIPTION,
                PCWSTR(wide(part.description()).as_ptr()),
            );
        } else {
            let _ =
                names.ClearHwndProps(win, client, 0, &[PROPID_ACC_ROLE, PROPID_ACC_DESCRIPTION]);
        }
    }

    unsafe fn describe(&self, hwnd: HWND, text: &str) {
        if let Some(names) = &self.names {
            let _ = names.SetHwndPropStr(
                ComWindow(hwnd),
                OBJID_CLIENT as u32,
                0,
                states::DESCRIPTION,
                PCWSTR(wide(text).as_ptr()),
            );
        }
    }

    unsafe fn name_field(&self, hwnd: HWND, text: &str) {
        if let Some(names) = &self.names {
            let _ = names.SetHwndPropStr(
                ComWindow(hwnd),
                OBJID_CLIENT as u32,
                0,
                PROPID_ACC_NAME,
                PCWSTR(wide(text).as_ptr()),
            );
        }
    }
    unsafe fn native_palette(&self, hwnd: HWND, kind: &Kind) {
        let dark = self.ui.dark;
        match kind {
            Kind::Btn(_) => {}
            Kind::Calendar(_) => calendar::palette(hwnd, self.ui.theme),
            Kind::Progress(_) | Kind::IndeterminateProgress => {
                SetWindowTheme(hwnd, w!(""), w!(""));
                let accent = self.ui.theme.fill(Fill::Blue);
                SendMessageW(
                    hwnd,
                    PBM_SETBKCOLOR,
                    0,
                    rgb(self.ui.theme.fill(Fill::SurfaceContainer)) as isize,
                );
                SendMessageW(hwnd, PBM_SETBARCOLOR, 0, rgb(accent) as isize);
            }
            _ => {
                SetWindowTheme(
                    hwnd,
                    if dark {
                        w!("DarkMode_Explorer")
                    } else {
                        null()
                    },
                    null(),
                );
            }
        }
    }
    unsafe fn create_surface(&mut self, hwnd: HWND, index: usize) -> Option<Child> {
        let item = &self.ui.items[index];
        let child = CreateWindowExW(
            WS_EX_NOPARENTNOTIFY,
            SURFACE_CLASS,
            null(),
            WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
            0,
            0,
            0,
            0,
            self.native_parent(hwnd, index),
            (index + 100) as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        let handle = std::ptr::NonNull::new(child)?;
        self.place_surface(child, self.placed(&self.ui, index));
        surface::created(surface::name(item)?, NativeHandle::Win32(handle));
        self.created += 1;
        self.assign_child_token(child);
        Some(Child {
            index,
            hwnd: child,
            field_value: None,
            region: Vec::new(),
        })
    }

    // Compare native pixels, because a new DPI keeps the logical rectangle.
    unsafe fn place_surface(&self, child: HWND, [x, y, w, h]: [i32; 4]) {
        let mut current = RECT::default();
        GetWindowRect(child, &mut current);
        MapWindowPoints(
            null_mut(),
            GetParent(child),
            (&raw mut current).cast::<POINT>(),
            2,
        );
        let (w, h) = (w.max(0), h.max(0));
        let shown = w > 0 && h > 0;
        let visible = GetWindowLongPtrW(child, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        if [current.left, current.top, current.right, current.bottom] != [x, y, x + w, y + h]
            || shown != visible
        {
            let show = if shown {
                SWP_SHOWWINDOW
            } else {
                SWP_HIDEWINDOW
            };
            SetWindowPos(
                child,
                null_mut(),
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_NOZORDER | show,
            );
        }
    }

    // Decorations have no window that could be raised above a surface. Open the
    // surface's region where the parent draws them.
    unsafe fn shape_surfaces(&mut self, hwnd: HWND) {
        for slot in 0..self.children.len() {
            let index = self.children[slot].index;
            let rect = self.ui.items[index].rect;
            if surface::name(&self.ui.items[index]).is_none() {
                continue;
            }
            self.surface_background(self.children[slot].hwnd, index);
            let shapes = self.cut_shapes(rect, surface::cutouts(&self.ui, index));
            let child = &mut self.children[slot];
            if child.region == shapes {
                continue;
            }
            set_region(child.hwnd, &shapes);
            child.region = shapes;
            match self.ui.scroll_of(index) {
                Some(area) => {
                    InvalidateRect(self.areas[area].hwnd, null(), 0);
                }
                None => self.invalidate(hwnd, rect),
            }
        }
    }

    // The full window followed by the parts to remove, in its own pixels.
    fn cut_shapes(
        &self,
        rect: [i32; 4],
        cutouts: Vec<([i32; 4], Option<i32>)>,
    ) -> Vec<([i32; 4], i32)> {
        let (left, top) = (self.px(rect[0]), self.px(rect[1]));
        let mut shapes: Vec<_> = cutouts
            .into_iter()
            .map(|([x, y, w, h], radius)| {
                // `paint` extends a box by one pixel.
                let edge = i32::from(radius.is_some());
                let bounds = [
                    self.px(x) - left,
                    self.px(y) - top,
                    self.px(x + w) - left + edge,
                    self.px(y + h) - top + edge,
                ];
                (bounds, self.px(radius.unwrap_or(0) * 2))
            })
            .collect();
        if !shapes.is_empty() {
            shapes.insert(0, ([0, 0, self.px(rect[2]), self.px(rect[3])], 0));
        }
        shapes
    }

    unsafe fn sync_surfaces(&mut self, hwnd: HWND) {
        if !surface::empty() {
            let (shown, scale) = (window_shown(hwnd), self.scale);
            surface::sync(&mut **self.app.get_mut(), &self.ui, shown, scale);
        }
    }

    unsafe fn create_child(
        &mut self,
        hwnd: HWND,
        index: usize,
        reveal: &mut Vec<(HWND, HWND)>,
    ) -> Option<Child> {
        if surface::name(&self.ui.items[index]).is_some() {
            return self.create_surface(hwnd, index);
        }
        let app = self.app.borrow();
        let item = &self.ui.items[index];
        let placed = self.placed(&self.ui, index);
        let [x, y, width, height] = placed;
        let (class, style, ex, text) = match &item.kind {
            Kind::Btn(_) => (WC_BUTTONW, BS_OWNERDRAW, 0, control_label(&self.ui, index)),
            Kind::Field(secret) => (
                WC_EDITW,
                ES_AUTOHSCROLL | if *secret { ES_PASSWORD } else { 0 },
                WS_EX_CLIENTEDGE,
                app.value(&item.action),
            ),
            Kind::TextArea => (
                editing::multiline_class(),
                ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | WS_VSCROLL as i32,
                WS_EX_CLIENTEDGE,
                "",
            ),
            Kind::Calendar(_) => (MONTHCAL_CLASSW, MCS_NOTODAY as i32, 0, ""),
            Kind::Range(_) => (TRACKBAR_CLASSW, TBS_NOTICKS as i32, 0, ""),
            Kind::Tree(_) => (
                WC_TREEVIEWW,
                (TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT | TVS_SHOWSELALWAYS) as i32,
                WS_EX_CLIENTEDGE,
                "",
            ),
            // A segment without a label of its own is named by its action.
            Kind::Radio { .. } if self.ui.is_segment(index) => (
                WC_BUTTONW,
                BS_AUTORADIOBUTTON,
                0,
                control_label(&self.ui, index),
            ),
            Kind::Radio { .. } => (WC_BUTTONW, BS_AUTORADIOBUTTON, 0, &*item.text),
            Kind::Switch(_) | Kind::Check(_) => (WC_BUTTONW, BS_AUTOCHECKBOX, 0, &*item.text),
            Kind::Progress(_) => (PROGRESS_CLASSW, PBS_SMOOTH as i32, 0, ""),
            Kind::IndeterminateProgress => (PROGRESS_CLASSW, PBS_MARQUEE as i32, 0, ""),
            _ => return None,
        };
        #[cfg(feature = "diagnostics")]
        let _cost_create = crate::timing::stage("create");
        let tab_stop = if item.action.is_empty() && !matches!(item.kind, Kind::Tree(_)) {
            0
        } else {
            WS_TABSTOP
        };
        let parent = self.native_parent(hwnd, index);
        let child = CreateWindowExW(
            ex,
            class,
            wide(text).as_ptr(),
            WS_CHILD | WS_CLIPSIBLINGS | tab_stop | native_group(&self.ui, index) | style as u32,
            x,
            y,
            width,
            height,
            parent,
            (index + 100) as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if child.is_null() {
            return None;
        }
        // The themed month control ignores MCM_SETCOLOR. Opt out once,
        // then let fit set the final font without an extra layout pass.
        if matches!(item.kind, Kind::Calendar(_)) {
            SetWindowTheme(child, w!(""), w!(""));
        }
        self.native_palette(child, &item.kind);
        if !matches!(item.kind, Kind::Calendar(_)) {
            SendMessageW(child, WM_SETFONT, self.font(Style::Body) as usize, 0);
        }
        let field_value = match item.kind {
            Kind::Field(_) => {
                editing::center_single_line(child, self.ui.theme);
                set_placeholder(child, &item.text);
                self.name_field(child, &item.text);
                typing::watch(child, false);
                field_events::watch(child);
                Some(text.to_owned())
            }
            Kind::TextArea => {
                let value = app.value(&item.action);
                editing::configure_multiline(child, value);
                editing::multiline_theme(child, self.ui.theme);
                bars::editor(child);
                self.name_field(child, &item.text);
                typing::watch(child, true);
                field_events::watch(child);
                Some(value.to_owned())
            }
            Kind::Calendar(date) => {
                calendar::configure(child, date);
                calendar::fit(self, child, placed);
                self.name_field(child, &item.text);
                None
            }
            Kind::Tree(ref model) => {
                self.name_field(child, &item.text);
                tree::size_rows(self, child);
                tree::replace(child, model, self.ui.theme);
                None
            }
            Kind::Range(range) => {
                SendMessageW(child, TBM_SETRANGEMIN, 0, range.min() as isize);
                SendMessageW(child, TBM_SETRANGEMAX, 0, range.max() as isize);
                SendMessageW(
                    child,
                    TBM_SETPOS,
                    1,
                    range.value(app.value(&item.action)) as isize,
                );
                self.name_field(child, &item.text);
                None
            }
            Kind::Radio { on, .. } | Kind::Switch(on) | Kind::Check(on) => {
                if matches!(item.kind, Kind::Switch(_)) {
                    self.name_field(child, &item.text);
                }
                SendMessageW(child, BM_SETCHECK, on as usize, 0);
                None
            }
            Kind::Progress(value) => {
                SendMessageW(child, PBM_SETPOS, progress(value), 0);
                None
            }
            _ => None,
        };
        if appearance::custom_control(&item.kind) {
            appearance::attach(child);
        }
        items::fade_control(child, &item.kind, self.ui.item_opacity(index));
        // Reveal controls after their z-order, tokens and names are ready.
        reveal.push((parent, child));
        self.created += 1;
        if let Some(part) = self.ui.picker_part(index) {
            self.picker_accessibility(child, Some(part));
        }
        drop(app);
        self.assign_child_token(child);
        Some(Child {
            index,
            hwnd: child,
            field_value,
            region: Vec::new(),
        })
    }

    unsafe fn update_child(
        &self,
        child: &mut Child,
        index: usize,
        old: &Ui,
        defer_move: bool,
        row_names: Option<&row_names::Batch>,
    ) {
        let app = self.app.borrow();
        let before = &old.items[child.index];
        let item = &self.ui.items[index];
        let hwnd = child.hwnd;
        if surface::name(item).is_some() {
            if index != child.index {
                SetWindowLongPtrW(hwnd, GWLP_ID, (index + 100) as isize);
            }
            self.place_surface(hwnd, self.placed(&self.ui, index));
            child.index = index;
            return;
        }
        if old.dark != self.ui.dark
            || (old.theme != self.ui.theme
                && matches!(
                    item.kind,
                    Kind::Calendar(_)
                        | Kind::Progress(_)
                        | Kind::IndeterminateProgress
                        | Kind::Field(_)
                        | Kind::TextArea
                        | Kind::Tree(_)
                ))
        {
            self.native_palette(hwnd, &item.kind);
            if matches!(item.kind, Kind::Field(_)) {
                editing::single_line_theme(hwnd, self.ui.theme);
            }
            InvalidateRect(hwnd, null(), 0);
        }
        if index != child.index {
            SetWindowLongPtrW(hwnd, GWLP_ID, (index + 100) as isize);
        }
        if matches!(item.kind, Kind::Radio { .. })
            && native_group(old, child.index) != native_group(&self.ui, index)
        {
            let flags = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                ((flags & !WS_GROUP) | native_group(&self.ui, index)) as isize,
            );
        }
        let placed = self.placed(&self.ui, index);
        let moved = placed != self.placed(old, child.index);
        // Reassigned rows move together after their labels and IDs are current.
        if moved && !defer_move && !matches!(item.kind, Kind::Calendar(_)) {
            let [x, y, w, h] = placed;
            SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
        match (&before.kind, &item.kind) {
            (Kind::Field(_), Kind::Field(_)) => {
                if before.text != item.text {
                    set_placeholder(hwnd, &item.text);
                    self.name_field(hwnd, &item.text);
                }
                let next = app.value(&item.action);
                if child.field_value.as_deref() != Some(next) {
                    // A reset or explicit replacement changed the model. Leave the
                    // native editor, selection and marked text alone on other updates.
                    if !self.ui.edits_while_typing(&item.action) {
                        SetWindowTextW(hwnd, wide(next).as_ptr());
                        child.field_value = Some(next.to_owned());
                    } else if typing::replace(hwnd, false, next) {
                        child.field_value = Some(next.to_owned());
                    }
                }
            }
            (Kind::TextArea, Kind::TextArea) => {
                if old.theme != self.ui.theme {
                    editing::multiline_theme(hwnd, self.ui.theme);
                }
                if before.text != item.text {
                    self.name_field(hwnd, &item.text);
                }
                let next = app.value(&item.action);
                if child.field_value.as_deref() != Some(next) {
                    if !self.ui.edits_while_typing(&item.action) {
                        editing::set_multiline(hwnd, next);
                        child.field_value = Some(next.to_owned());
                    } else if typing::replace(hwnd, true, next) {
                        child.field_value = Some(next.to_owned());
                    }
                }
            }
            (Kind::Calendar(previous), Kind::Calendar(date)) => {
                if moved {
                    calendar::fit(self, hwnd, placed);
                }
                if before.text != item.text {
                    self.name_field(hwnd, &item.text);
                }
                if previous != date && calendar::value(hwnd) != Some(*date) {
                    calendar::set(hwnd, *date);
                }
            }
            (Kind::Tree(previous), Kind::Tree(model)) => {
                if self.ui.theme != old.theme {
                    tree::set_colors(hwnd, self.ui.theme);
                }
                if before.text != item.text {
                    self.name_field(hwnd, &item.text);
                }
                if previous != model {
                    tree::replace(hwnd, model, self.ui.theme);
                }
            }
            (Kind::Range(previous), Kind::Range(range)) => {
                if before.text != item.text {
                    self.name_field(hwnd, &item.text);
                }
                if previous != range {
                    SendMessageW(hwnd, TBM_SETRANGEMIN, 0, range.min() as isize);
                    SendMessageW(hwnd, TBM_SETRANGEMAX, 0, range.max() as isize);
                }
                let value = range.value(app.value(&item.action));
                if value != editing::range_pos(hwnd) {
                    SendMessageW(hwnd, TBM_SETPOS, 1, value as isize);
                }
            }
            (Kind::Btn(_), Kind::Btn(_)) => {
                if old.picker_part(child.index) != self.ui.picker_part(index) {
                    self.picker_accessibility(hwnd, self.ui.picker_part(index));
                }
                if before != item
                    || items::refaded(old, child.index, &self.ui, index)
                    || old.theme != self.ui.theme
                    || old.looks.get(&child.index) != self.ui.looks.get(&index)
                    || background_key(old, child.index) != background_key(&self.ui, index)
                {
                    InvalidateRect(hwnd, null(), 0);
                }
                let name = control_label(&self.ui, index);
                if name != control_label(old, child.index) {
                    if let Some(names) = row_names {
                        names.set(hwnd, name);
                    } else {
                        row_names::set_now(hwnd, name);
                    }
                }
            }
            (Kind::Check(_), Kind::Check(next))
            | (Kind::Switch(_), Kind::Switch(next))
            | (Kind::Radio { .. }, Kind::Radio { on: next, .. }) => {
                if SendMessageW(hwnd, BM_GETCHECK, 0, 0) != isize::from(*next) {
                    SendMessageW(hwnd, BM_SETCHECK, *next as usize, 0);
                }
                if self.ui.is_segment(index) {
                    let name = control_label(&self.ui, index);
                    if name != control_label(old, child.index) {
                        SetWindowTextW(hwnd, wide(name).as_ptr());
                    }
                    if overlays(old, child.index) != overlays(&self.ui, index) {
                        InvalidateRect(hwnd, null(), 0);
                    }
                } else if before.text != item.text {
                    SetWindowTextW(hwnd, wide(&item.text).as_ptr());
                    if matches!(item.kind, Kind::Switch(_)) {
                        self.name_field(hwnd, &item.text);
                    }
                }
            }
            (Kind::Progress(previous), Kind::Progress(next))
                if progress(*previous) != progress(*next) =>
            {
                SendMessageW(hwnd, PBM_SETPOS, progress(*next), 0);
            }
            _ => {}
        }
        if appearance::custom_control(&item.kind)
            && (before != item
                || items::refaded(old, child.index, &self.ui, index)
                || old.theme != self.ui.theme
                || old.looks.get(&child.index) != self.ui.looks.get(&index)
                || background_key(old, child.index) != background_key(&self.ui, index))
        {
            InvalidateRect(hwnd, null(), 0);
        }
        if old.item_opacity(child.index) != self.ui.item_opacity(index) {
            items::fade_control(hwnd, &item.kind, self.ui.item_opacity(index));
        }
        child.index = index;
    }

    unsafe fn assign_child_token(&mut self, child: HWND) {
        self.next_child_token += 1;
        SetWindowLongPtrW(child, GWLP_USERDATA, self.next_child_token as isize);
    }

    unsafe fn destroy_child(&self, child: Child) {
        POSTED.with_borrow_mut(|set| set.remove(&(child.hwnd as usize)));
        if !self.ui.descriptions.is_empty() {
            states::forget(self, child.hwnd, states::DESCRIPTION);
        }
        // Any control can carry a name, see `states`.
        if let Some(names) = &self.names {
            let _ = names.ClearHwndProps(
                ComWindow(child.hwnd),
                OBJID_CLIENT as u32,
                0,
                &[PROPID_ACC_NAME],
            );
        }
        if child.field_value.is_none() && self.names.is_some() {
            self.picker_accessibility(child.hwnd, None);
        }
        items::marquee(child.hwnd, false);
        DestroyWindow(child.hwnd);
    }

    unsafe fn render(&mut self, hwnd: HWND) {
        self.render_view(hwnd);
        for _ in 0..crate::scroll::SETTLE {
            if !self.scroll.report(&mut **self.app.get_mut(), &self.ui) {
                break;
            }
            self.render_view(hwnd);
        }
        self.restore_closed(hwnd);
        chrome::sync_blend(self, hwnd);
        events::associate_controls(&self.ui, &self.children);
        self.hover_again(hwnd);
        frames::sync(self, hwnd);
        items::animate_progress(self, hwnd);
        let title = self.app.get_mut().title();
        if crate::frame::title_changed(title) {
            SetWindowTextW(hwnd, wide(title).as_ptr());
        }
        chrome::sync_title(self, hwnd);
        cursor::refresh(hwnd, !self.ui.cursors.is_empty());
        menu::sync(hwnd, &**self.app.get_mut());
        tray::sync(hwnd, || self.app.get_mut().tray_icon());
        bars::colors(
            crate::bars::color(self.app.get_mut().scroll_bar_color(), self.ui.theme),
            self.ui.theme.fill(Fill::Card),
        );
        tooltips::sync(self, hwnd);
        if crate::limits::read(&**self.app.get_mut()) {
            limits::schedule(hwnd);
        }
        if crate::focus::collect(&mut **self.app.get_mut()) {
            focus::schedule(hwnd);
        }
        if crate::field_events::rendered(&self.ui) {
            field_events::schedule(hwnd);
        }
        if self.ui.raw_keyboard != crate::raw_keyboard::applied() {
            events::schedule_raw_keyboard(hwnd);
        }
        if crate::dialog::take(&mut **self.app.get_mut()) {
            dialogs::schedule_open(hwnd);
        }
    }

    unsafe fn render_view(&mut self, hwnd: HWND) {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Render);
        crate::fonts::set_scale(self.scale);
        if self.scale != self.laid_out {
            self.rescale(hwnd);
        }
        #[cfg(feature = "diagnostics")]
        let layout_start = crate::timing::layout_start();
        let mut next = {
            #[cfg(feature = "diagnostics")]
            let _model = list_measure::span(list_measure::Stage::Model);
            let app = self.app.get_mut();
            app.render()
                .settled(&self.ui, app.size(), &crate::fonts::label_width)
        };
        #[cfg(feature = "diagnostics")]
        crate::timing::layout_end(layout_start, next.items.len());
        #[cfg(any(feature = "svg", feature = "png"))]
        crate::content::resolve_images(&mut next, || self.scale);
        let reduced = !next.slides.is_empty() && frames::reduced_motion();
        self.clock.1.paint(&self.ui, &mut next, reduced);
        self.clock.sync(&self.ui, &next);
        if (self.clock.active() || self.app.get_mut().animating()) && frames::can_step(hwnd) {
            frames::start_step(self, hwnd);
        } else {
            frames::stop_step(self, hwnd);
        }

        #[cfg(feature = "diagnostics")]
        let appearance = crate::timing::stage("appearance");
        menu_theme::rendered(hwnd, next.dark);
        if next.dark != self.ui.dark {
            let dark = i32::from(next.dark);
            // DWMWA_USE_IMMERSIVE_DARK_MODE, ignored on older Windows versions.
            DwmSetWindowAttribute(hwnd, 20, std::ptr::from_ref(&dark).cast(), 4);
        }
        #[cfg(feature = "diagnostics")]
        drop(appearance);
        if self.full_rebuild {
            surface::release(&mut **self.app.get_mut(), &Ui::default());
        } else {
            surface::release(&mut **self.app.get_mut(), &next);
        }
        let next_key = if self.full_rebuild
            || surface::contained(&next)
            || next
                .items
                .iter()
                .any(|item| matches!(item.kind, Kind::Field(true)))
        {
            None
        } else {
            self.app.get_mut().scene_key()
        };
        let switching = next_key != self.scene.as_deref();
        let mut restored = false;
        if self.full_rebuild {
            while let Some(scene) = self.cache.pop_front() {
                for child in scene.children {
                    self.destroy_child(child);
                }
            }
            self.scene = None;
        } else if switching {
            let next_key = next_key.map(str::to_owned);
            let cached = next_key
                .as_ref()
                .and_then(|key| self.cache.iter().position(|scene| &scene.key == key))
                .and_then(|index| self.cache.remove(index));
            if let Some(key) = self.scene.take() {
                let focus = GetFocus();
                if !focus.is_null() && scroll::owns(hwnd, focus) {
                    SetFocus(hwnd);
                }
                for child in &self.children {
                    // Discard posts queued while departing this scene, even after it returns.
                    SetWindowLongPtrW(child.hwnd, GWLP_USERDATA, 0);
                }
                set_children_visible(&self.children, false);
                for child in &self.children {
                    items::marquee(child.hwnd, false);
                }
                self.cache.push_back(Scene {
                    key,
                    ui: std::mem::take(&mut self.ui),
                    children: std::mem::take(&mut self.children),
                });
                if self.cache.len() > 2
                    && let Some(evicted) = self.cache.pop_front()
                {
                    for child in evicted.children {
                        self.destroy_child(child);
                    }
                }
            }
            if let Some(scene) = cached {
                for child in std::mem::take(&mut self.children) {
                    self.destroy_child(child);
                }
                for area in self.areas.drain(..) {
                    DestroyWindow(area.hwnd);
                }
                for child in &scene.children {
                    self.assign_child_token(child.hwnd);
                }
                self.ui = scene.ui;
                self.children = scene.children;
                restored = true;
            }
            self.scene = next_key;
        }
        let switching = switching || next.dark != self.ui.dark;
        // Only preserve an opaque, fully unchanged suffix on a palette change.
        // Never cancel pending damage from an exposure or a moved child.
        let stable = if switching
            && !restored
            && !self.full_rebuild
            && self.ui.dark != next.dark
            && self.ui.scrolls.is_empty()
            && next.scrolls.is_empty()
            && self.ui.opacities.is_empty()
            && next.opacities.is_empty()
        {
            self.ui
                .items
                .iter()
                .rev()
                .zip(next.items.iter().rev())
                .take_while(|(a, b)| {
                    a == b
                        && matches!(
                            a.kind,
                            Kind::Box(Fill::Rgb(_), _) | Kind::Text(Style::Ink(_) | Style::Code)
                        )
                })
                .find_map(|(item, _)| {
                    if let Kind::Box(_, radius) = item.kind {
                        let [x, y, w, h] = item.rect;
                        (w > 2 * radius && h > 2 * radius).then(|| RECT {
                            left: self.px(x + radius),
                            right: self.px(x + w - radius),
                            top: self.px(y + radius),
                            bottom: self.px(y + h - radius),
                        })
                    } else {
                        None
                    }
                })
        } else {
            None
        };
        self.sync_controls(hwnd, next, switching);
        // A rows-only refresh also rebinds actions on existing HWNDs.
        crate::focus::buttons::sync(
            &self.ui,
            self.children.iter().map(|c| (c.index, c.hwnd as usize)),
        );
        self.apply_scroll_requests();
        if restored {
            set_children_visible(&self.children, true);
        }
        if switching {
            // Showing and hiding a scene changes the parent's entire clip region.
            let clean = stable.is_some() && GetUpdateRect(hwnd, null_mut(), 0) == 0;
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
            if clean && let Some(rect) = stable {
                ValidateRect(hwnd, &rect);
            }
        }
        self.sync_surfaces(hwnd);
        accessibility::sync(hwnd, &self.ui);
        #[cfg(any(feature = "svg", feature = "png"))]
        accessibility::images(hwnd, &self.ui);
    }

    unsafe fn sync_controls(&mut self, hwnd: HWND, next: Ui, switching: bool) {
        // Keep selection, scroll offsets and native IME state across palette changes.
        let replace_controls = self.full_rebuild;
        let mut stationary = None;
        let mut shifting = None;
        for area in 0..self.areas.len() {
            if std::mem::take(&mut self.areas[area].pending_rows) {
                if !switching && !replace_controls && self.same_row_area(area, &next) {
                    if self.same_row_slots(area, &next) {
                        stationary = Some(area);
                    } else {
                        // At either edge or after reversing direction the
                        // number of buffered rows can change. ScrollWindowEx
                        // would copy old pixels and move children before we
                        // bind and place them again. Use the final slots once.
                        shifting = Some(area);
                    }
                } else {
                    self.move_area(area);
                }
            }
        }
        for index in 0..self.areas.len() {
            if Some(index) != shifting && Some(index) != stationary {
                self.areas[index].canvas = None;
            } else if !self.same_overlap(index, &next)
                && let Some(canvas) = self.areas[index].canvas.as_mut()
            {
                canvas.invalidate();
            }
        }
        if let Some(index) = stationary
            && self.only_rows(index, &next)
        {
            self.refresh_rows(next);
            return;
        }
        #[cfg(feature = "diagnostics")]
        let _cost_reconcile = crate::timing::stage("reconcile");
        let mut reuse = if replace_controls {
            vec![None; next.items.len()]
        } else if next.items == self.ui.items
            && next.scrolls.is_empty()
            && self.ui.scrolls.is_empty()
        {
            (0..next.items.len()).map(Some).collect()
        } else {
            next.reuse_from(&self.ui)
        };
        // Prefer exact matches first. A control of the same native class and
        // action can also accept changed attributes without replacing its HWND.
        let mut taken = vec![false; self.ui.items.len()];
        for previous in reuse.iter().flatten() {
            taken[*previous] = true;
        }
        // A native parent belongs to one scroll area.
        let mut compatible = HashMap::<_, VecDeque<usize>>::new();
        for (i, item) in self.ui.items.iter().enumerate() {
            if !taken[i]
                && let Some(key) = control_key(item)
            {
                let key = (self.ui.place(i).0, key);
                compatible.entry(key).or_default().push_back(i);
            }
        }
        for (i, item) in next.items.iter().enumerate() {
            if !replace_controls
                && reuse[i].is_none()
                && let Some(queue) =
                    control_key(item).and_then(|key| compatible.get_mut(&(next.place(i).0, key)))
            {
                reuse[i] = queue.pop_front();
                if let Some(previous) = reuse[i] {
                    taken[previous] = true;
                }
            }
        }
        let edge = shifting.filter(|&area| self.isolated_rows(area, &next));
        let fixed = edge.map_or_else(Vec::new, |area| {
            self.keep_row_slots(area, &next, &mut taken, &mut reuse)
        });
        if !switching && !replace_controls && !self.ui.scrolls.is_empty() {
            let focus = GetFocus();
            let capture = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture();
            let candidates = self
                .children
                .iter()
                .filter(|c| c.hwnd != focus && c.hwnd != capture)
                .map(|c| c.index);
            crate::row_reuse::rebind(&self.ui, &next, candidates, &mut taken, &mut reuse);
        }
        if let Some(area) = stationary {
            for i in self.ui.scrolls[area].items.clone() {
                if matches!(self.ui.items[i].kind, Kind::Btn(_)) {
                    reuse[i] = Some(i);
                    taken[i] = true;
                }
            }
        }
        let old = std::mem::replace(&mut self.ui, next);
        #[cfg(feature = "diagnostics")]
        drop(_cost_reconcile);
        #[cfg(feature = "diagnostics")]
        let _cost_retire = crate::timing::stage("retire");
        let retired = if edge.is_some() {
            self.prepare_row_area(&old);
            Vec::new()
        } else {
            self.mount_areas(hwnd, &old)
        };
        // Hide outgoing sibling buttons together. A visible DestroyWindow
        // otherwise changes the parent's clip separately for every button.
        // Keep focused or captured buttons on the regular teardown path.
        let mut visibility = Vec::new();
        for child in &self.children {
            if !taken[child.index]
                && matches!(
                    old.items[child.index].kind,
                    Kind::Btn(_) | Kind::Check(_) | Kind::Switch(_) | Kind::Radio { .. }
                )
            {
                visibility.push((GetParent(child.hwnd), child.hwnd));
            }
        }
        if visibility.len() > 1 {
            let focus = GetFocus();
            let capture = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture();
            visibility.retain(|&(_, w)| w != focus && w != capture);
            change_visibility(&visibility, false);
        }
        visibility.clear();
        let mut slots: Vec<Option<Child>> = (0..old.items.len()).map(|_| None).collect();
        for child in std::mem::take(&mut self.children) {
            if taken[child.index] {
                let index = child.index;
                slots[index] = Some(child);
            } else {
                // WM_PAINT can be delivered synchronously while retiring
                // a child. Repaint the exposed parent area after destruction.
                let exposed = old.items[child.index].rect;
                if GetFocus() == child.hwnd {
                    SetFocus(hwnd);
                }
                let parent = GetParent(child.hwnd);
                self.destroy_child(child);
                if parent != hwnd {
                    InvalidateRect(parent, null(), 0);
                } else if !switching {
                    self.invalidate(hwnd, exposed);
                }
            }
        }
        for area in retired {
            DestroyWindow(area.hwnd);
        }
        // What changed under or on a button, by scroll area.
        let mut dirty = Vec::new();
        let mut damaged = |ui: &Ui, index: usize| {
            let area = ui.place(index).0.map(str::to_owned);
            dirty.push((area, looks::extent(ui, index)));
        };
        let row_names = edge.map(|area| row_names::Batch::new(self.areas[area].hwnd, false));
        let mut recycled = HashMap::<usize, Vec<usize>>::new();
        let mut preceding_decoration = None;
        #[cfg(feature = "diagnostics")]
        drop(_cost_retire);
        #[cfg(feature = "diagnostics")]
        let _cost_items = crate::timing::stage("items");
        for (i, previous) in reuse.into_iter().enumerate() {
            let item = &self.ui.items[i];
            if control_key(item).is_none() {
                // `mount_areas` compares what an area draws.
                let parent = !switching && self.ui.scroll_of(i).is_none();
                let changed = previous.is_none_or(|index| {
                    // A change in paint order can change which decoration is on top.
                    let reordered = preceding_decoration.is_some_and(|p| p > index);
                    preceding_decoration = preceding_decoration.max(Some(index));
                    reordered
                        || old.item_opacity(index) != self.ui.item_opacity(i)
                        || old.shadows.get(&index) != self.ui.shadows.get(&i)
                });
                if changed {
                    damaged(&self.ui, i);
                    if parent {
                        self.invalidate(hwnd, looks::extent(&self.ui, i));
                    }
                }
                continue;
            }
            if let Some(mut child) = previous.and_then(|index| slots[index].take()) {
                let rebound = if old.items[child.index].action != item.action
                    && matches!(item.kind, Kind::Btn(Button::Row | Button::ActiveRow))
                    && let Some(area) = self.ui.scroll_of(i)
                {
                    // Reject notifications queued for the previous row.
                    if POSTED.with_borrow_mut(|set| set.remove(&(child.hwnd as usize)))
                        || self.ui.control_tooltip(i).is_some()
                    {
                        self.assign_child_token(child.hwnd);
                    }
                    Some(area)
                } else {
                    None
                };
                #[cfg(feature = "diagnostics")]
                let _trace = rebound.map(|_| list_measure::span(list_measure::Stage::Rebind));
                // Include surviving rows with unchanged actions in the batch.
                // Their old logical offset already reflects the wheel event.
                let batch =
                    rebound.or_else(|| shifting.filter(|&a| self.ui.scrolls[a].items.contains(&i)));
                if let Some(area) = batch
                    && Some(area) != stationary
                    && fixed.get(i) != Some(&true)
                {
                    recycled.entry(area).or_default().push(self.children.len());
                }
                let stationary_row =
                    stationary.is_some_and(|a| self.ui.scrolls[a].items.contains(&i));
                self.update_child(
                    &mut child,
                    i,
                    &old,
                    batch.is_some() || stationary_row,
                    row_names.as_ref(),
                );
                self.children.push(child);
            } else if let Some(child) = self.create_child(hwnd, i, &mut visibility) {
                self.children.push(child);
            }
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_items);
        #[cfg(feature = "diagnostics")]
        let _cost_arrange = crate::timing::stage("arrange");
        for (area, rows) in recycled {
            self.move_rows(area, &rows);
        }
        for (i, item) in old.items.iter().enumerate() {
            if taken[i] {
                continue;
            }
            damaged(&old, i);
            if !switching && control_key(item).is_none() && old.scroll_of(i).is_none() {
                self.invalidate(hwnd, looks::extent(&old, i));
            }
        }
        if !switching {
            self.invalidate_buttons(&dirty, stationary.or(edge));
        }
        let direct = self.children.iter();
        let direct = direct.filter(|child| self.ui.scroll_of(child.index).is_none());
        let mut root: Vec<_> = direct.map(|child| (child.index, 1, child.hwnd)).collect();
        for (area, native) in self.ui.scrolls.iter().zip(&self.areas) {
            root.push((area.items.start, 0, native.hwnd));
            let own = self.children.iter();
            let own = own.filter(|child| area.items.contains(&child.index));
            order_windows(native.hwnd, own.rev().map(|child| child.hwnd));
        }
        root.sort_by_key(|&(index, layer, _)| (index, layer));
        order_windows(hwnd, root.into_iter().rev().map(|(.., child)| child));
        change_visibility(&visibility, true);
        if switching || !visibility.is_empty() {
            self.paint_children.set(true);
        }
        #[cfg(feature = "diagnostics")]
        drop(_cost_arrange);
        #[cfg(feature = "diagnostics")]
        let _cost_sync = crate::timing::stage("sync");
        self.shape_surfaces(hwnd);
        states::sync(self, hwnd, &old);
        looks::sync(self, &old);
        screen_gaps::sync_read_only(self, &old);
        for child in &self.children {
            if let Kind::Check(on) = self.ui.items[child.index].kind {
                mixed::sync(child.hwnd, self.ui.is_mixed(child.index), on);
            }
        }
        self.shape_areas(hwnd);
    }
    // DeferWindowPos requires one parent per batch. Stack each row just
    // below its next sibling, from the top down. order_windows still checks
    // the final order, including siblings newly added or moved independently.
    unsafe fn move_rows(&self, area: usize, slots: &[usize]) {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::MoveRows);
        let items = &self.ui.scrolls[area].items;
        let flags = SWP_NOACTIVATE | SWP_NOCOPYBITS;
        let mut batch = BeginDeferWindowPos(slots.len() as i32);
        for &slot in slots.iter().rev() {
            if batch.is_null() {
                break;
            }
            let child = &self.children[slot];
            let after = self
                .children
                .get(slot + 1)
                .filter(|next| items.contains(&next.index))
                .map_or(HWND_TOP, |next| next.hwnd);
            let [x, y, w, h] = self.placed(&self.ui, child.index);
            batch = DeferWindowPos(batch, child.hwnd, after, x, y, w, h, flags);
        }
        if !batch.is_null() && EndDeferWindowPos(batch) != 0 {
            return;
        }
        for &slot in slots {
            let child = &self.children[slot];
            let [x, y, w, h] = self.placed(&self.ui, child.index);
            SetWindowPos(child.hwnd, null_mut(), x, y, w, h, flags | SWP_NOZORDER);
        }
    }

    // A button draws the view inside it, so the parent's damage is its own too.
    unsafe fn invalidate_buttons(
        &self,
        dirty: &[(Option<String>, [i32; 4])],
        stationary: Option<usize>,
    ) {
        for child in &self.children {
            if stationary.is_some_and(|a| self.ui.scrolls[a].items.contains(&child.index)) {
                continue;
            }
            let item = &self.ui.items[child.index];
            if !matches!(item.kind, Kind::Btn(_)) {
                continue;
            }
            let scroll = self.ui.scroll_of(child.index).map(|i| &self.ui.scrolls[i]);
            let hit = dirty.iter().any(|(area, rect)| match (area, scroll) {
                (None, Some(scroll)) => button::meets(scroll.rect, *rect),
                (area, scroll) => {
                    area.as_deref() == scroll.map(|scroll| &*scroll.key)
                        && button::meets(item.rect, *rect)
                }
            });
            if hit {
                InvalidateRect(child.hwnd, null(), 0);
            }
        }
    }
    unsafe fn invalidate(&self, hwnd: HWND, [x, y, w, h]: [i32; 4]) {
        let rect = RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w) + 1,
            bottom: self.px(y + h) + 1,
        };
        InvalidateRect(hwnd, &rect, 0);
    }
    unsafe fn invalidate_choices(&self, hwnd: HWND) {
        for gesture in &self.ui.gestures {
            if let Gesture::Choice { trigger, .. } = gesture
                && let Some(index) = self.ui.items.iter().position(|it| it.action == *trigger)
            {
                if let Some(area) = self.ui.scroll_of(index) {
                    InvalidateRect(self.areas[area].hwnd, null(), 0);
                    continue;
                }
                let [x, y, w, h] = self.ui.items[index].rect;
                self.invalidate(hwnd, [x - 6, y - 2, w + 12, h + 4]);
            }
        }
    }
    unsafe fn tab_stop(&self, focus: HWND, backward: bool) -> Option<HWND> {
        // Win32 dialog navigation follows z-order. Draw the latest overlapping
        // item above earlier ones while respecting declaration order for Tab.
        let from = self.children.iter().find(|child| child.hwnd == focus);
        let from = from.map(|child| child.index);
        let tab_stops: Vec<_> = self
            .children
            .iter()
            .filter(|child| {
                let item = &self.ui.items[child.index];
                (!item.action.is_empty() || matches!(item.kind, Kind::Tree(_)))
                    && IsWindowEnabled(child.hwnd) != 0
                    && self.ui.tab_stops_at(child.index, from)
            })
            .map(|child| child.hwnd)
            .collect();
        match (tab_stops.iter().position(|&child| child == focus), backward) {
            (Some(i), true) => tab_stops.get((i + tab_stops.len() - 1) % tab_stops.len()),
            (Some(i), false) => tab_stops.get((i + 1) % tab_stops.len()),
            (None, true) => tab_stops.last(),
            (None, false) => tab_stops.first(),
        }
        .copied()
    }

    unsafe fn activation(&mut self, sender: HWND, token: usize) -> Option<onbit_core::Action> {
        let child = self.children.iter().find(|c| c.hwnd == sender)?;
        // A posted event can outlive a native handle and the same handle value
        // can be assigned to a new control by Windows.
        if token != GetWindowLongPtrW(sender, GWLP_USERDATA) as usize {
            return None;
        }
        let item = &self.ui.items[child.index];
        if let Kind::Tree(ref model) = item.kind {
            return tree::selection(sender, model)
                .map(|event| item.event().with(onbit_core::Input::Tree(event, None)));
        }
        if let Kind::Calendar(previous) = item.kind {
            let date = calendar::value(sender)?;
            if date == previous {
                return None;
            }
            self.app.get_mut().edit(&item.action, date.to_string());
        }
        if let Kind::Range(range) = item.kind {
            let value = editing::range_pos(sender);
            if range.value(self.app.get_mut().value(&item.action)) == value {
                return None;
            }
            self.app.get_mut().edit(&item.action, value.to_string());
        }
        Some(item.event())
    }

    unsafe fn refresh_filter(&mut self, hwnd: HWND, sender: HWND, token: usize) {
        let Some(child) = self.children.iter_mut().find(|c| c.hwnd == sender) else {
            return;
        };
        if token == 0 || token != GetWindowLongPtrW(sender, GWLP_USERDATA) as usize {
            return;
        }
        let item = &self.ui.items[child.index];
        let key = &item.action;
        let chosen = self.ui.edits_while_typing(key);
        if !chosen && (has_composition(sender) || !self.ui.filtering_choice(key)) {
            return;
        }
        let Some(previous) = child.field_value.as_mut() else {
            return;
        };
        let text = typing::committed(sender, matches!(item.kind, Kind::TextArea));
        if text != *previous {
            // Keep the native selection intact when reconciling the filtered rows.
            previous.clone_from(&text);
            self.app.get_mut().edit(key, text);
            self.render(hwnd);
        }
    }

    /// Give the model the text that the native editors hold.
    unsafe fn commit_fields(&mut self) {
        for child in &mut self.children {
            let Some(previous) = &mut child.field_value else {
                continue;
            };
            let key = &self.ui.items[child.index].action;
            if self.ui.edits_while_typing(key) && has_composition(child.hwnd) {
                continue;
            }
            let n = GetWindowTextLengthW(child.hwnd) + 1;
            let mut buf = vec![0; n as usize];
            let used = GetWindowTextW(child.hwnd, buf.as_mut_ptr(), n);
            let text = String::from_utf16_lossy(&buf[..used as usize]);
            let item = &self.ui.items[child.index];
            let text = if matches!(item.kind, Kind::TextArea) {
                editing::normalized(&text)
            } else {
                text
            };
            // A slider may already have updated a related HEX field in the model.
            // Only send edits made in the native editor since the last render.
            if text != *previous && text != self.app.get_mut().value(&item.action) {
                self.app.get_mut().edit(&item.action, text.clone());
            }
            *previous = text;
        }
    }

    unsafe fn prepare_event(&mut self, event: &onbit_core::Action) -> Option<String> {
        self.commit_fields();
        #[cfg(feature = "diagnostics")]
        crate::timing::dispatch();
        self.clock.1.input(&self.ui, event.key());
        self.ui.choice_trigger(event.key())
    }

    unsafe fn finish_event(&mut self, hwnd: HWND, trigger: Option<String>) {
        self.revision += 1;
        self.render(hwnd);
        if let Some(i) = trigger.and_then(|id| self.ui.choice_focus(&id))
            && let Some(child) = self.children.iter().find(|c| c.index == i)
        {
            SetFocus(child.hwnd);
            self.invalidate_choices(hwnd);
        }
        #[cfg(feature = "diagnostics")]
        crate::timing::updated();
    }
}

unsafe fn dispatch_event(hwnd: HWND, event: &onbit_core::Action) {
    HOST.with(|slot| {
        crate::dispatch::with_paintable_host(
            slot,
            |host| host.prepare_event(event),
            |host| host.app.borrow_mut().dispatch(event),
            |host, trigger| host.finish_event(hwnd, trigger),
        );
    });
}

impl Drop for Host {
    fn drop(&mut self) {
        for (_, brush) in self.brushes.get_mut().drain(..) {
            unsafe { DeleteObject(brush) };
        }
        for (.., font) in self.fonts.get_mut().drain(..) {
            unsafe {
                DeleteObject(font);
            }
        }
    }
}

unsafe fn set_region(window: HWND, shapes: &[([i32; 4], i32)]) {
    let mut region = null_mut();
    for (i, &([left, top, right, bottom], corner)) in shapes.iter().enumerate() {
        let shape = if corner > 0 {
            CreateRoundRectRgn(left, top, right, bottom, corner, corner)
        } else {
            CreateRectRgn(left, top, right, bottom)
        };
        if i == 0 {
            region = shape;
        } else {
            CombineRgn(region, region, shape, RGN_DIFF);
            DeleteObject(shape);
        }
    }
    // Windows owns the region after this call. Null restores the full window.
    SetWindowRgn(window, region, 1);
}

unsafe fn set_children_visible(children: &[Child], visible: bool) {
    set_siblings_visible(children.iter().map(|child| child.hwnd), visible);
}

// Win32 requires one parent per deferred window-position batch. Keep
// the mount order across nested scroll areas, including the fallback.
unsafe fn change_visibility(windows: &[(HWND, HWND)], visible: bool) {
    for siblings in windows.chunk_by(|a, b| a.0 == b.0) {
        if visible || siblings.len() > 1 {
            set_siblings_visible(siblings.iter().map(|&(_, window)| window), visible);
        }
    }
    if visible {
        for &(_, window) in windows {
            InvalidateRect(window, null(), 0);
        }
    }
}

unsafe fn set_siblings_visible(
    windows: impl ExactSizeIterator<Item = HWND> + Clone,
    visible: bool,
) {
    let flags = SWP_NOMOVE
        | SWP_NOSIZE
        | SWP_NOZORDER
        | SWP_NOACTIVATE
        | SWP_NOREDRAW
        | if visible {
            SWP_SHOWWINDOW
        } else {
            SWP_HIDEWINDOW
        };
    if windows.len() > 1 {
        let mut batch = BeginDeferWindowPos(windows.len() as i32);
        for window in windows.clone() {
            if batch.is_null() {
                break;
            }
            batch = DeferWindowPos(batch, window, null_mut(), 0, 0, 0, 0, flags);
        }
        if !batch.is_null() && EndDeferWindowPos(batch) != 0 {
            return;
        }
    }
    for window in windows {
        SetWindowPos(window, null_mut(), 0, 0, 0, 0, flags);
    }
}

// The last box before `end` that covers the control at `index`.
fn backing(ui: &Ui, index: usize, end: usize) -> Option<(usize, Fill, i32)> {
    let own = ui.scroll_of(index);
    (0..end)
        .rev()
        .filter(|&j| {
            let other = ui.scroll_of(j);
            other.is_none() || other == own
        })
        .find_map(|j| {
            let item = &ui.items[j];
            // Behind a scroll area, the whole area has to be covered.
            let [x, y, w, h] = match own {
                Some(area) if ui.scroll_of(j).is_none() => ui.scrolls[area].rect,
                _ => ui.items[index].rect,
            };
            let [a, b, c, d] = item.rect;
            if let Kind::Box(fill, radius) = item.kind
                && a <= x
                && b <= y
                && a + c >= x + w
                && b + d >= y + h
            {
                Some((j, fill, radius))
            } else {
                None
            }
        })
}

fn button_background(ui: &Ui, index: usize) -> Fill {
    backing(ui, index, index)
        .map_or_else(|| chrome::background(ui, Fill::Card), |(_, fill, _)| fill)
}

// What a child repaints for. A gradient also depends on where it sits.
fn background_key(ui: &Ui, index: usize) -> (Fill, [i32; 4], f64) {
    let fill = button_background(ui, index);
    let mut place = [0; 4];
    if matches!(fill, Fill::Gradient(_))
        && let Some((j, ..)) = backing(ui, index, index)
    {
        let [a, b, c, d] = ui.items[j].rect;
        let [x, y, ..] = ui.items[index].rect;
        place = [x - a, y - b, c, d];
    }
    let opacity = backing(ui, index, index).map_or(1., |(j, ..)| ui.item_opacity(j));
    (fill, place, opacity)
}

fn opaque(fill: Fill) -> bool {
    !matches!(fill, Fill::Gradient(gradient) if !gradient.opaque())
}

// Child windows repaint often, so keep the last few gradient images.
fn gradient_raster(
    gradient: Gradient,
    (width, height): (i32, i32),
    radius: i32,
) -> Option<media::Raster> {
    type Key = (Gradient, i32, i32, i32);
    thread_local! {
        static CACHE: RefCell<VecDeque<(Key, media::Raster)>> = RefCell::default();
    }
    let key = (gradient, width, height, radius);
    CACHE.with_borrow_mut(|cache| {
        if let Some((_, raster)) = cache.iter().find(|(held, _)| *held == key) {
            return Some(raster.clone());
        }
        let (w, h) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        // Rejects empty and oversized boxes before allocating the pixels.
        if w == 0 || h == 0 || w > 8192 || h > 8192 || w * h > 8192 * 4320 {
            return None;
        }
        let pixels = gradient.rasterize(w, h, radius.max(0) as usize);
        let raster = media::Raster::from_rgba(w, h, pixels).ok()?;
        if cache.len() >= 4 {
            cache.pop_front();
        }
        cache.push_back((key, raster.clone()));
        Some(raster)
    })
}

fn control_key(item: &Item) -> Option<(&str, u8)> {
    let class = match item.kind {
        Kind::Btn(_) => 0,
        Kind::Field(false) => 1,
        Kind::Field(true) => 2,
        Kind::Check(_) => 3,
        // A progress control has no action. Its full geometry is matched by the
        // shared diff, or the unmatched progress controls are reused in order.
        Kind::Progress(_) => 4,
        Kind::IndeterminateProgress => 13,
        Kind::TextArea => 5,
        Kind::Range(_) => 6,
        Kind::Radio { .. } => 7,
        Kind::Switch(_) => 8,
        Kind::Calendar(_) => 10,
        Kind::Tree(_) => 11,
        Kind::NativeSurface(ref name) => return Some((name, 12)),
        _ => return None,
    };
    Some((&item.action, class))
}
fn overlays(ui: &Ui, index: usize) -> &[Item] {
    let rest = &ui.items[index + 1..];
    &rest[..rest
        .iter()
        .position(|it| !it.action.is_empty())
        .unwrap_or(rest.len())]
}
fn native_group(ui: &Ui, index: usize) -> u32 {
    let Kind::Radio { ref group, .. } = ui.items[index].kind else {
        return WS_GROUP;
    };
    // The nearest later control leads the native order, since sibling HWNDs
    // are stacked in reverse declaration order for overlapping geometry.
    let next = ui.items[index + 1..]
        .iter()
        .find(|item| control_key(item).is_some());
    if next.is_some_and(
        |item| matches!(&item.kind, Kind::Radio { group: other, .. } if other == group),
    ) {
        0
    } else {
        WS_GROUP
    }
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: HWND,
        attr: u32,
        value: *const std::ffi::c_void,
        size: u32,
    ) -> i32;
}
#[link(name = "uxtheme")]
unsafe extern "system" {
    fn SetWindowTheme(hwnd: HWND, subapp: *const u16, subid: *const u16) -> i32;
}
fn progress(value: f64) -> usize {
    (value.clamp(0., 1.) * 100.) as usize
}
unsafe fn set_placeholder(hwnd: HWND, text: &str) {
    SendMessageW(hwnd, EM_SETCUEBANNER, 0, wide(text).as_ptr() as isize);
}

unsafe fn has_composition(hwnd: HWND) -> bool {
    let context = ImmGetContext(hwnd);
    if context.is_null() {
        return false;
    }
    let composing = ImmGetCompositionStringW(context, GCS_COMPSTR, null_mut(), 0) > 0;
    ImmReleaseContext(hwnd, context);
    composing
}

// Only a control that actually queued an activation needs a fresh native
// token on reassignment. Keep the flag until rebind even for multiple posts.
thread_local! {
    static POSTED: RefCell<std::collections::HashSet<usize>> = RefCell::default();
}
unsafe fn queue_action(parent: HWND, child: HWND) {
    let token = GetWindowLongPtrW(child, GWLP_USERDATA) as usize;
    if token != 0 {
        POSTED.with_borrow_mut(|set| set.insert(child as usize));
        PostMessageW(parent, WM_APP, token, child as isize);
    }
}

const FILTER_CHANGED: u32 = WM_APP + 1;

const SURFACE_CLASS: windows_sys::core::PCWSTR = w!("OnbitNativeSurface");

// The parent receives the pointer, and focus never enters a surface.
unsafe extern "system" fn surface_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_ERASEBKGND => surface_background::erase(hwnd, wp as HDC),
        _ => accessibility::element_proc(hwnd, msg, wp, lp),
    }
}

/// Read from the control, so that it needs no host.
unsafe fn owner_drawn(button: HWND) -> bool {
    GetWindowLongW(button, GWL_STYLE) & BS_TYPEMASK == BS_OWNERDRAW
}

unsafe fn window_shown(hwnd: HWND) -> bool {
    IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    WINDOWS.with(|windows| {
        if msg == WM_NCCREATE {
            let id = WindowId((*(lp as *const CREATESTRUCTW)).lpCreateParams as usize);
            windows.bind_native(id, hwnd as usize);
        }
        let Some(id) = windows.id_for_native(hwnd as usize) else {
            return DefWindowProcW(hwnd, msg, wp, lp);
        };
        let result = windows
            .scope(id, || window_proc(hwnd, msg, wp, lp))
            .unwrap_or(0);
        if msg == WM_NCDESTROY {
            windows.remove(id);
        }
        result
    })
}

unsafe fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if matches!(msg, WM_FONTCHANGE | WM_SETTINGCHANGE | WM_THEMECHANGED) {
        HOST.with(|slot| {
            if let Ok(host) = slot.try_borrow()
                && let Some(host) = host.as_ref()
            {
                host.month_sizes.clear();
            }
        });
    }
    if msg == WM_DESTROY {
        dialogs::close();
        dropping::revoke(hwnd);
    }
    surface_background::follow(hwnd, msg, wp, lp);
    if msg == WM_SETCURSOR
        && let Some(result) = cursor::set(hwnd, lp)
    {
        return result;
    }
    if let Some(result) = popup_scale::message(hwnd, msg, lp) {
        return result;
    }
    if let Some(result) = chrome::message(hwnd, msg, wp, lp) {
        return result;
    }
    if let Some(result) = menu::message(hwnd, msg, wp, lp) {
        return result;
    }
    if let Some(result) = dialogs::message(hwnd, msg, wp) {
        return result;
    }
    if let Some(result) = frames::message(hwnd, msg, wp) {
        return result;
    }
    if let Some(result) = events::window_message(hwnd, msg, wp, lp) {
        return result;
    }
    if let Some(result) = limits::message(hwnd, msg, wp, lp) {
        return result;
    }
    if let Some(result) = focus::message(hwnd, msg, wp, lp) {
        return result;
    }
    if let Some(result) = field_events::message(hwnd, msg) {
        return result;
    }
    if WINDOWS.with(|windows| windows.root() == Some(windows.current()))
        && let Some(result) = tray::message(hwnd, msg, wp, lp)
    {
        return result;
    }
    match msg {
        WM_TIMER if wp == frames::STEP => {
            HOST.with(|s| {
                if let Ok(mut h) = s.try_borrow_mut()
                    && let Some(h) = h.as_mut()
                {
                    frames::stop_step(h, hwnd);
                    let animate = h.app.get_mut().animating();
                    if animate {
                        h.app.get_mut().tick();
                    }
                    if h.clock.advance(&h.ui, &mut **h.app.get_mut()) || animate {
                        h.render(hwnd);
                    } else if h.clock.active() && frames::can_step(hwnd) {
                        frames::start_step(h, hwnd);
                    }
                }
            });
            0
        }
        WM_DESTROY => {
            pointer::cancel();
            WINDOWS.with(|windows| {
                let id = windows.current();
                if Some(id) == windows.root() {
                    for child in windows.ids().into_iter().filter(|&child| child != id) {
                        if let Some(native) = windows.native(child) {
                            DestroyWindow(native as HWND);
                        }
                    }
                    PostQuitMessage(0);
                }
            });
            0
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => {
            pointer::cancel();
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        // An owner-drawn button paints every pixel, and erasing it first
        // flickers. It is told so even while the host is busy: the default
        // procedure would erase it with the light system face.
        WM_CTLCOLORBTN if owner_drawn(lp as HWND) => GetStockObject(NULL_BRUSH) as isize,
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => HOST.with(|h| {
            if let Ok(b) = h.try_borrow()
                && let Some(host) = b.as_ref()
            {
                let dc = wp as HDC;
                if let Some((fill, ink)) = looks::field_colors(lp as HWND) {
                    SetTextColor(dc, rgb(ink));
                    SetBkColor(dc, rgb(fill));
                    return host.brush(Fill::Rgb(fill)) as isize;
                }
                let ink = if IsWindowEnabled(lp as HWND) == 0 {
                    Style::Muted
                } else {
                    Style::Body
                };
                SetTextColor(dc, rgb(host.ui.theme.ink(ink)));
                // A disabled field asks as a static control does.
                let field = host.children.iter().any(|child| {
                    child.hwnd == lp as HWND
                        && matches!(host.ui.items[child.index].kind, Kind::Field(_))
                });
                let enabled = !field || IsWindowEnabled(lp as HWND) != 0;
                let (fill, _) = editing::field_colors(enabled);
                let background = Fill::Rgb(host.ui.theme.fill(fill));
                SetBkColor(dc, rgb(background.rgb()));
                return host.brush(background) as isize;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }),
        WM_DRAWITEM if lp != 0 => HOST.with(|h| {
            let d = &*(lp as *const DRAWITEMSTRUCT);
            if d.CtlType == ODT_BUTTON
                && let Ok(b) = h.try_borrow()
                && let Some(host) = b.as_ref()
                && host.draw_button(d)
            {
                return 1;
            }
            if d.CtlType == ODT_BUTTON {
                repaint::missed(d.hwndItem);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }),
        WM_PAINT => HOST.with(|s| {
            if let Ok(h) = s.try_borrow()
                && let Some(host) = h.as_ref()
            {
                host.paint(hwnd);
                return 0;
            }
            repaint::missed(hwnd);
            DefWindowProcW(hwnd, msg, wp, lp)
        }),
        WM_NOTIFY
            if lp != 0
                && matches!(
                    (*(lp as *const NMHDR)).code,
                    MCN_SELCHANGE | TVN_SELCHANGEDW
                ) =>
        {
            queue_action(hwnd, (*(lp as *const NMHDR)).hwndFrom);
            0
        }
        WM_HSCROLL if lp != 0 && (wp & 0xffff) != TB_ENDTRACK as usize => {
            queue_action(hwnd, lp as HWND);
            0
        }
        WM_COMMAND if wp >> 16 == EN_CHANGE as usize && lp != 0 => {
            typing::forget_redo(lp as HWND);
            // Let EDIT complete its notification before changing sibling controls.
            HOST.with(|s| {
                if let Ok(borrow) = s.try_borrow()
                    && let Some(host) = borrow.as_ref()
                    && host.children.iter().any(|c| {
                        let key = &host.ui.items[c.index].action;
                        c.hwnd == lp as HWND
                            && (host.ui.filtering_choice(key) || host.ui.edits_while_typing(key))
                    })
                {
                    let token = GetWindowLongPtrW(lp as HWND, GWLP_USERDATA) as usize;
                    PostMessageW(hwnd, FILTER_CHANGED, token, lp);
                }
            });
            0
        }
        FILTER_CHANGED => {
            HOST.with(|s| {
                if let Ok(mut borrow) = s.try_borrow_mut()
                    && let Some(host) = borrow.as_mut()
                {
                    host.refresh_filter(hwnd, lp as HWND, wp);
                }
            });
            0
        }
        WM_COMMAND if wp >> 16 == BN_CLICKED as usize && lp != 0 => {
            queue_action(hwnd, lp as HWND);
            0
        }
        WM_APP => {
            let action = HOST.with(|s| {
                s.try_borrow_mut()
                    .ok()?
                    .as_mut()?
                    .activation(lp as HWND, wp)
            });
            if let Some(action) = action {
                dispatch_event(hwnd, &action);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
#[cfg(feature = "diagnostics")]
mod diagnostics;
#[cfg(feature = "diagnostics")]
mod list_measure;
#[cfg(feature = "diagnostics")]
pub use list_measure::measure_list;
mod images;
mod menu;
pub(crate) use menu::context_menu;
mod menu_theme;
mod tree;

#[cfg(feature = "diagnostics")]
pub use diagnostics::{benchmark, measure_actions, verify};

pub fn run(app: impl Application + 'static) {
    with_window(app, true, |_| unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            process_message(&msg);
        }
    });
}

unsafe fn process_message(msg: &MSG) {
    let hwnd = GetAncestor(msg.hwnd, GA_ROOT);
    let routed = in_window(hwnd, || {
        if matches!(
            msg.message,
            WM_LBUTTONDOWN
                | WM_RBUTTONDOWN
                | WM_MBUTTONDOWN
                | WM_XBUTTONDOWN
                | WM_NCLBUTTONDOWN
                | WM_NCRBUTTONDOWN
                | WM_NCMBUTTONDOWN
        ) {
            chrome::pressed();
            cues::pressed(hwnd);
        }
        let previous = SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(hwnd));
        let focus = GetFocus();
        process_window_message(hwnd, msg);
        scroll::follow_focus(hwnd, msg, focus);
        if !previous.is_null() {
            SetThreadDpiAwarenessContext(previous);
        }
    });
    if routed.is_none() {
        TranslateMessage(msg);
        DispatchMessageW(msg);
    }
}

fn in_window<T>(hwnd: HWND, f: impl FnOnce() -> T) -> Option<T> {
    WINDOWS.with(|windows| windows.scope(windows.id_for_native(hwnd as usize)?, f))
}

unsafe fn process_window_message(hwnd: HWND, msg: &MSG) {
    field_events::press(hwnd, msg);
    if events::input(hwnd, msg) || menu::accelerator(hwnd, msg) || field_events::key(hwnd, msg) {
        return;
    }
    if screen_gaps::select_key(hwnd, msg) || screen_gaps::edit_key(msg) {
        return;
    }
    if msg.message == WM_KEYDOWN {
        // Dialog navigation is handled here instead of IsDialogMessage.
        // Reveal cues on navigation, without a broadcast on each typed letter.
        if matches!(
            msg.wParam as u16,
            VK_TAB
                | VK_RETURN
                | VK_SPACE
                | VK_ESCAPE
                | VK_UP
                | VK_DOWN
                | VK_LEFT
                | VK_RIGHT
                | VK_HOME
                | VK_END
        ) && SendMessageW(hwnd, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize != 0
        {
            SendMessageW(
                hwnd,
                WM_CHANGEUISTATE,
                UIS_CLEAR as usize | ((UISF_HIDEFOCUS as usize) << 16),
                0,
            );
        }
        let key = msg.wParam as u16;
        // Home and End without shift, control or alt.
        let end = matches!(key, VK_HOME | VK_END)
            && ![VK_SHIFT, VK_CONTROL, VK_MENU]
                .into_iter()
                .any(|held| GetKeyState(i32::from(held)) < 0);
        if matches!(key, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) || end {
            let target = HOST.with(|slot| {
                let h = slot.try_borrow().ok()?;
                let host = h.as_ref()?;
                let focus = GetFocus();
                let from = host
                    .children
                    .iter()
                    .find(|child| child.hwnd == focus)?
                    .index;
                let to = if end {
                    host.ui.end_radio(from, key == VK_END)?
                } else {
                    host.ui
                        .adjacent_radio(from, matches!(key, VK_RIGHT | VK_DOWN))?
                };
                host.children
                    .iter()
                    .find(|child| child.index == to)
                    .map(|child| child.hwnd)
            });
            if let Some(target) = target {
                SetFocus(target);
                HOST.with_borrow(|h| {
                    if let Some(h) = h {
                        h.invalidate_choices(hwnd);
                    }
                });
                queue_action(hwnd, target);
                return;
            }
        }
        use onbit_core::forms::ChoiceKey;
        let key = match msg.wParam as u16 {
            VK_UP => Some(ChoiceKey::Up),
            VK_DOWN => Some(ChoiceKey::Down),
            VK_ESCAPE => Some(ChoiceKey::Dismiss),
            _ => None,
        };
        if let Some(key) = key {
            let focus = GetFocus();
            let target = HOST.with(|slot| {
                let b = slot.try_borrow().ok()?;
                let h = b.as_ref()?;
                let i = h.children.iter().find(|c| c.hwnd == focus);
                if i.is_some_and(|c| {
                    c.field_value.is_some() || matches!(h.ui.items[c.index].kind, Kind::Range(_))
                }) {
                    return None;
                }
                let index = h.ui.choice_key(key, i.map(|c| c.index))?;
                h.children.iter().find(|c| c.index == index).map(|c| c.hwnd)
            });
            if let Some(child) = target {
                if matches!(key, ChoiceKey::Dismiss) {
                    queue_action(hwnd, child);
                } else {
                    SetFocus(child);
                    HOST.with_borrow(|h| {
                        if let Some(h) = h {
                            h.invalidate_choices(hwnd);
                        }
                    });
                }
                return;
            }
        }
    }
    if bars::message(msg) || pointer::message(hwnd, msg) || scroll::message(hwnd, msg) {
        return;
    }
    if msg.message == WM_KEYDOWN && [VK_RETURN as usize, VK_TAB as usize].contains(&msg.wParam) {
        let focus = GetFocus();
        if !focus.is_null() && scroll::owns(hwnd, focus) {
            if has_composition(focus) {
                TranslateMessage(msg);
                DispatchMessageW(msg);
                return;
            }
            if msg.wParam == VK_RETURN as usize {
                let is_multiline = HOST.with(|slot| {
                    let holder = slot.borrow();
                    let host = holder.as_ref().unwrap();
                    host.children.iter().any(|c| {
                        c.hwnd == focus && matches!(host.ui.items[c.index].kind, Kind::TextArea)
                    })
                });
                if is_multiline {
                    TranslateMessage(msg);
                    DispatchMessageW(msg);
                    return;
                }
                queue_action(hwnd, focus);
                return;
            }
        }
        if msg.wParam == VK_TAB as usize {
            let backward = GetKeyState(VK_SHIFT as i32) < 0;
            let next = HOST.with(|host| {
                let host = host.borrow();
                let host = host.as_ref().unwrap();
                host.tab_stop(focus, backward)
            });
            if let Some(next) = next {
                SetFocus(next);
                HOST.with_borrow(|h| {
                    if let Some(h) = h {
                        h.invalidate_choices(hwnd);
                    }
                });
                return;
            }
        }
    }
    if events::types_into_window(hwnd, msg) || IsDialogMessageW(hwnd, msg) == 0 {
        TranslateMessage(msg);
        DispatchMessageW(msg);
    }
}

fn with_window(app: impl Application + 'static, enable_tray: bool, operation: impl FnOnce(HWND)) {
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        if app.observes_window_events() {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        } else {
            SetProcessDPIAware();
        }
        InitCommonControls();
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_DATE_CLASSES | ICC_TREEVIEW_CLASSES,
        });
        let instance = GetModuleHandleW(null());
        let class = w!("OnbitNativeWindow");
        let [icon, small] = icons::of_application();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class,
            hIcon: icon,
            hIconSm: small,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(surface_proc),
            hInstance: instance,
            hCursor: wc.hCursor,
            lpszClassName: SURFACE_CLASS,
            cbWndExtra: surface_background::EXTRA,
            ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(scroll::area_proc),
            hInstance: instance,
            hCursor: wc.hCursor,
            lpszClassName: scroll::CLASS,
            ..Default::default()
        });
        #[cfg(feature = "diagnostics")]
        list_measure::mark("platform_ready");
        let hwnd = open_window(Box::new(app), enable_tray).expect("create root window");
        operation(hwnd);
        if IsWindow(hwnd) != 0 {
            DestroyWindow(hwnd);
        }
        if com {
            CoUninitialize();
        }
    }
}

unsafe fn open_window(mut app: Box<dyn Application>, enable_tray: bool) -> Option<HWND> {
    WINDOWS.with(|windows| {
        // A window opened while another one runs belongs to it as a popup.
        let parent = windows.root().map(|_| windows.current());
        let id = windows.insert();
        let window = windows
            .scope(id, || {
                if enable_tray || windows.root() != Some(id) {
                    let mut animations = 1_i32;
                    if SystemParametersInfoW(
                        SPI_GETCLIENTAREAANIMATION,
                        0,
                        (&raw mut animations).cast(),
                        0,
                    ) != 0
                    {
                        app.set_reduced_motion(animations == 0);
                    }
                }
                let previous = if app.observes_window_events() {
                    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
                } else {
                    null_mut()
                };
                let window = create_window(app, enable_tray, parent);
                if !previous.is_null() {
                    SetThreadDpiAwarenessContext(previous);
                }
                window
            })
            .flatten();
        if window.is_none() {
            windows.remove(id);
        }
        window
    })
}

unsafe fn create_window(
    mut app: Box<dyn Application>,
    enable_tray: bool,
    parent: Option<WindowId>,
) -> Option<HWND> {
    crate::frame::open(&*app);
    let popup = crate::frame::popup();
    if let Some(popup) = popup {
        WINDOWS.with(|windows| {
            windows.set_popup(windows.current(), parent, popup.close_on_outside_click)
        });
    }
    let owner = parent.and_then(|id| WINDOWS.with(|windows| windows.native(id)));
    let observes_events = app.observes_window_events();
    let initial_mode = app.initial_window_mode();
    let names = CoCreateInstance(&CLSID_AccPropServices, None, CLSCTX_INPROC_SERVER).ok();
    let instance = GetModuleHandleW(null());
    if observes_events {
        app.monitors_changed(&events::monitors());
    }
    let initial = app
        .initial_window_bounds()
        .filter(|r| crate::content::valid_bounds(*r));
    let initially_visible = app.initially_visible();
    let (w, h) = app.size();
    let mut desktop = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut desktop as *mut RECT).cast(), 0);
    // A popup keeps its size, for example one that covers the whole display.
    let placed = popup.map(|popup| {
        let owner = owner.map(|hwnd| hwnd as HWND);
        chrome::placement(popup, owner, (w, h))
    });
    let scale = placed.map_or_else(
        || {
            (GetDpiForSystem() as f64 / 96.)
                .min((desktop.right - desktop.left - 32) as f64 / w as f64)
                .min((desktop.bottom - desktop.top - 64) as f64 / h as f64)
        },
        |(_, scale)| scale,
    );
    let host = Host {
        clock: Default::default(),
        app: RefCell::new(app),
        names,
        scale,
        laid_out: scale,
        children: vec![],
        areas: vec![],
        scroll: Default::default(),
        fonts: RefCell::default(),
        month_sizes: Default::default(),
        row_metrics: fast_text::Cache::default(),
        button_buffer: Default::default(),
        icons: icons::NativeIcons::default(),
        brushes: RefCell::default(),
        scene: None,
        cache: VecDeque::new(),
        created: 0,
        next_child_token: 0,
        revision: 0,
        full_rebuild: false,
        paint_children: Cell::new(false),
        step: None,
        ui: Ui::default(),
        tips: Default::default(),
        hovered: Vec::new(),
    };
    let mut flags = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    if observes_events {
        flags |= WS_THICKFRAME | WS_MAXIMIZEBOX;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: host.px(w),
        bottom: host.px(h),
    };
    let mut extended = 0;
    let [mut left, mut top] = [CW_USEDEFAULT; 2];
    if let Some((popup, ([x, y, width, height], _))) = popup.zip(placed) {
        flags = WS_POPUP | WS_CLIPCHILDREN;
        extended = chrome::extended_style(popup);
        (left, top) = (x, y);
        (rect.right, rect.bottom) = (width, height);
    } else {
        AdjustWindowRect(&mut rect, flags, 0);
        // The content of an extended title bar covers the caption.
        if crate::frame::title_bar(&**host.app.borrow()).is_some() {
            rect.top = 0;
        }
    }
    let hwnd = CreateWindowExW(
        extended,
        w!("OnbitNativeWindow"),
        wide(host.app.borrow().title()).as_ptr(),
        flags,
        left,
        top,
        rect.right - rect.left,
        rect.bottom - rect.top,
        owner.map_or(null_mut(), |hwnd| {
            if popup.is_some() {
                hwnd as HWND
            } else {
                null_mut()
            }
        }),
        null_mut(),
        instance,
        WINDOWS.with(Windows::current).0 as *const std::ffi::c_void,
    );
    if hwnd.is_null() {
        return None;
    }
    #[cfg(feature = "diagnostics")]
    list_measure::mark("hwnd_ready");
    if popup.is_none() && host.app.borrow().dialog_window() {
        screen_gaps::dialog_role(hwnd);
    }
    let tray = HOST.with(|slot| {
        let mut slot = slot.borrow_mut();
        let host = slot.insert(host);
        let window = NativeHandle::Win32(std::ptr::NonNull::new(hwnd).expect("created window"));
        surface::open(host.app.get_mut().as_mut(), window);
        if host.app.get_mut().accepts_file_drops() {
            dropping::register(hwnd);
        }
        events::start(hwnd, host.app.get_mut().as_mut());
        crate::limits::read(&**host.app.get_mut());
        chrome::prepare(hwnd);
        chrome::sync_title(host, hwnd);
        if !observes_events {
            host.render(hwnd);
        }
        enable_tray
            .then(|| host.app.get_mut().tray_config())
            .flatten()
            .map(|config| (config, host.app.get_mut().title().to_owned()))
    });
    menu::apply(hwnd);
    limits::apply(hwnd);
    if let Some(bounds) = initial {
        events::place(hwnd, bounds);
    }
    if initial_mode == WindowMode::Fullscreen && initially_visible {
        fullscreen::start(hwnd);
    }
    events::geometry(hwnd);
    let hidden = tray.is_some_and(|(config, title)| tray::install(hwnd, config, &title));
    if !hidden && initially_visible {
        #[cfg(feature = "diagnostics")]
        list_measure::before_show(hwnd);
        ShowWindow(
            hwnd,
            if popup.is_some_and(|popup| !popup.focusable) {
                SW_SHOWNOACTIVATE
            } else {
                SW_SHOW
            },
        );
    }
    Some(hwnd)
}

#[test]
fn the_parent_receives_the_pointer_over_a_surface() {
    let hit = unsafe { surface_proc(null_mut(), WM_NCHITTEST, 0, 0) };
    assert_eq!(hit, HTTRANSPARENT as LRESULT);
}
