//! Colors and corners that the application chose. Buttons are owner-drawn
//! already. A field and a text area keep their native text, caret, selection
//! and composition, and take their colors and the frame around the text here.
use super::*;
use std::collections::BTreeSet;
use windows::Win32::UI::Accessibility::PROPID_ACC_DESCRIPTION;

/// What a field or text area is painted with. Its frame is asked for while the
/// host is busy, so it is kept beside the window.
#[derive(Clone, Copy, PartialEq)]
struct State {
    painted: Painted,
    scale: f64,
    /// The color around the round corners.
    behind: u32,
    /// The ring of a focused control whose look has none of its own.
    ring: u32,
    hovered: bool,
    area: bool,
}

struct Hint {
    text: Vec<u16>,
    color: u32,
    font: Style,
    shown: bool,
}

thread_local! {
    static STATES: RefCell<HashMap<usize, State>> = RefCell::default();
    /// The surface and text color that Rich Edit has.
    static COLORED: RefCell<HashMap<usize, (u32, u32)>> = RefCell::default();
    static HINTS: RefCell<HashMap<usize, Hint>> = RefCell::default();
}

fn state(hwnd: HWND) -> Option<State> {
    STATES.with_borrow(|states| states.get(&(hwnd as usize)).copied())
}

pub(super) fn dressed(hwnd: HWND) -> bool {
    state(hwnd).is_some()
}

/// Before the window is gone, since its handle can be used again.
pub(super) fn forget(hwnd: HWND) {
    STATES.with_borrow_mut(|states| states.remove(&(hwnd as usize)));
    COLORED.with_borrow_mut(|colored| colored.remove(&(hwnd as usize)));
}

unsafe fn paint(hwnd: HWND, state: &State) -> Paint {
    let enabled = IsWindowEnabled(hwnd) != 0;
    let focused = GetFocus() == hwnd;
    let mut paint = state.painted.at(Held {
        hovered: state.hovered && enabled,
        pressed: false,
        focused,
    });
    if focused && !state.painted.own_ring {
        paint.border = Some((state.ring, 2));
    }
    if !enabled {
        paint.ink = state.painted.hint;
    }
    paint
}

/// The surface and the text color of a field with a look.
pub(super) unsafe fn field_colors(hwnd: HWND) -> Option<(u32, u32)> {
    let state = state(hwnd)?;
    let paint = paint(hwnd, &state);
    Some((paint.fill.unwrap_or(state.behind), paint.ink))
}

pub(super) fn hint_color(hwnd: HWND) -> Option<u32> {
    Some(state(hwnd)?.painted.hint)
}

/// Draw a control again after the pointer or the keyboard came or left.
pub(super) unsafe fn refresh(hwnd: HWND) {
    if state(hwnd).is_none() {
        InvalidateRect(hwnd, null(), 0);
        return;
    }
    color_area(hwnd, false);
    RedrawWindow(
        hwnd,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_FRAME,
    );
}

/// Rich Edit keeps its colors itself. A new font resets them.
pub(super) unsafe fn color_area(hwnd: HWND, reset: bool) {
    if state(hwnd).is_some_and(|state| state.area)
        && let Some(colors) = field_colors(hwnd)
    {
        let known = COLORED.with_borrow_mut(|all| all.insert(hwnd as usize, colors));
        if reset || known != Some(colors) {
            editing::rich_colors(hwnd, colors.0, colors.1);
        }
    }
}

/// The client rectangle inside a proposed window rectangle: the text, with the
/// room beside it. `line` is the height of the only line of a field.
pub(super) fn inset(hwnd: HWND, rect: &mut RECT, line: Option<i32>) -> bool {
    let Some(state) = state(hwnd) else {
        return false;
    };
    let px = |n: i32| (f64::from(n) * state.scale).round() as i32;
    let edge = px(2);
    match line {
        Some(line) => {
            let [before, after] = state.painted.padding.map(|n| px(n).max(edge));
            let width = rect.right - rect.left;
            rect.left += before.min(width / 2);
            rect.right -= after.min(width / 2);
            let spare = (rect.bottom - rect.top - line).max(0);
            rect.top += spare / 2;
            rect.bottom -= spare - spare / 2;
        }
        None => {
            // Rich Edit adds the rest of the padding as the margins of its text.
            let side = area_edge(&state);
            let above = side.max(px(6));
            rect.left += side;
            rect.right -= side;
            rect.top += above;
            rect.bottom -= side;
        }
    }
    true
}

/// The room that keeps the text area off the curve of its corners.
fn area_edge(state: &State) -> i32 {
    let curve = f64::from(state.painted.radius) * 0.3;
    (curve.max(2.) * state.scale).ceil() as i32
}

/// The rest of the padding, between the client area and the text.
fn margins(state: &State) -> [i32; 2] {
    let edge = area_edge(state);
    let px = |n: i32| (f64::from(n) * state.scale).round() as i32;
    state.painted.padding.map(|n| (px(n) - edge).max(0))
}

/// The edge, the corners and the room around the text. `dc` covers the window.
pub(super) unsafe fn frame(hwnd: HWND, dc: HDC) {
    let Some(state) = state(hwnd) else { return };
    let mut window = RECT::default();
    let mut inner = RECT::default();
    if GetWindowRect(hwnd, &mut window) == 0 || GetClientRect(hwnd, &mut inner) == 0 {
        return;
    }
    MapWindowPoints(hwnd, null_mut(), (&raw mut inner).cast::<POINT>(), 2);
    OffsetRect(&mut inner, -window.left, -window.top);
    OffsetRect(&mut window, -window.left, -window.top);
    let paint = paint(hwnd, &state);
    let width = |n: i32| ((f64::from(n) * state.scale).round() as i32).max(1);
    let radius = (f64::from(state.painted.radius) * state.scale).round() as i32;
    let saved = SaveDC(dc);
    ExcludeClipRect(dc, inner.left, inner.top, inner.right, inner.bottom);
    let buffer = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, window.right, window.bottom);
    if !buffer.is_null() && !bitmap.is_null() {
        let previous = SelectObject(buffer, bitmap);
        solid(buffer, window, state.behind);
        let border = paint.border.map(|(color, n)| (color, width(n)));
        shape(buffer, window, radius, paint.fill, border);
        marks(hwnd, buffer);
        BitBlt(dc, 0, 0, window.right, window.bottom, buffer, 0, 0, SRCCOPY);
        SelectObject(buffer, previous);
    }
    if !bitmap.is_null() {
        DeleteObject(bitmap);
    }
    if !buffer.is_null() {
        DeleteDC(buffer);
    }
    RestoreDC(dc, saved);
}

/// What a view puts on the padding of a field, such as the icon of a search.
/// The field's window hides what the parent draws there.
unsafe fn marks(hwnd: HWND, dc: HDC) {
    // A window that goes away with its thread still paints its frame.
    if WINDOWS.try_with(|_| ()).is_err() {
        return;
    }
    in_window(GetAncestor(hwnd, GA_ROOT), || {
        HOST.with(|slot| {
            let Ok(host) = slot.try_borrow() else {
                repaint::missed(hwnd);
                return;
            };
            let Some(host) = host.as_ref() else { return };
            let Some(index) = (GetDlgCtrlID(hwnd) as usize).checked_sub(100) else {
                return;
            };
            let Some(item) = host.ui.items.get(index) else {
                return;
            };
            if !matches!(item.kind, Kind::Field(_)) {
                return;
            }
            let origin = [host.px(item.rect[0]), host.px(item.rect[1])];
            SetBkMode(dc, TRANSPARENT as i32);
            host.paint_items(dc, items::on_segment(&host.ui, index).into_iter(), origin);
        });
    });
}

/// `WM_NCPAINT` of a control with a look.
pub(super) unsafe fn paint_frame(hwnd: HWND) {
    let dc = GetWindowDC(hwnd);
    if !dc.is_null() {
        frame(hwnd, dc);
        ReleaseDC(hwnd, dc);
    }
}

unsafe fn solid(dc: HDC, rect: RECT, color: u32) {
    if rect.right > rect.left && rect.bottom > rect.top {
        SetDCBrushColor(dc, rgb(color));
        FillRect(dc, &rect, GetStockObject(DC_BRUSH));
    }
}

fn part(color: u32, shift: u32) -> f64 {
    f64::from((color >> shift) & 255)
}

/// The top left corner of a box as straight alpha pixels: how much of each one
/// lies inside the edge and inside the surface.
fn corner(size: i32, radius: i32, fill: Option<u32>, border: Option<(u32, i32)>) -> Vec<[f64; 4]> {
    let covered = |x: f64, y: f64, inset: f64, radius: f64| {
        if x < inset || y < inset {
            return 0.;
        }
        let [dx, dy] = [x, y].map(|n| inset + radius - n);
        if dx > 0. && dy > 0. && radius > 0. {
            (radius - dx.hypot(dy) + 0.5).clamp(0., 1.)
        } else {
            1.
        }
    };
    let (edge, width) = border.unwrap_or((0, 0));
    let (radius, width) = (f64::from(radius), f64::from(width));
    let mut pixels = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let [x, y] = [x, y].map(|n| f64::from(n) + 0.5);
            let inside = covered(x, y, width, (radius - width).max(0.));
            let line = (covered(x, y, 0., radius) - inside).max(0.);
            let surface = if fill.is_some() { inside } else { 0. };
            let alpha = line + surface;
            let mix = |shift| {
                if alpha > 0. {
                    (part(edge, shift) * line + part(fill.unwrap_or(0), shift) * surface) / alpha
                } else {
                    0.
                }
            };
            pixels.push([mix(16), mix(8), mix(0), alpha * 255.]);
        }
    }
    pixels
}

/// A box with smooth corners, in pixels. GDI draws only hard ones.
pub(super) unsafe fn shape(
    dc: HDC,
    rect: RECT,
    radius: i32,
    fill: Option<u32>,
    border: Option<(u32, i32)>,
) {
    let RECT {
        left,
        top,
        right,
        bottom,
    } = rect;
    let half = (right - left).min(bottom - top) / 2;
    if half <= 0 {
        if let Some(fill) = fill {
            solid(dc, rect, fill);
        }
        return;
    }
    let radius = radius.clamp(0, half);
    let border = border.map(|(color, width)| (color, width.clamp(1, half)));
    let edge = border.map_or(0, |(_, width)| width);
    let size = radius.max(edge);
    let area = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    if let Some(fill) = fill {
        solid(
            dc,
            area(left + edge, top + size, right - edge, bottom - size),
            fill,
        );
        for (from, to) in [(top + edge, top + size), (bottom - size, bottom - edge)] {
            solid(dc, area(left + size, from, right - size, to), fill);
        }
    }
    if let Some((color, width)) = border {
        solid(dc, area(left + size, top, right - size, top + width), color);
        solid(
            dc,
            area(left + size, bottom - width, right - size, bottom),
            color,
        );
        solid(
            dc,
            area(left, top + size, left + width, bottom - size),
            color,
        );
        solid(
            dc,
            area(right - width, top + size, right, bottom - size),
            color,
        );
    }
    if size == 0 {
        return;
    }
    let tile = corner(size, radius, fill, border);
    for (flip_x, flip_y) in [(false, false), (true, false), (false, true), (true, true)] {
        let at = |n: i32, flip: bool| if flip { size - 1 - n } else { n };
        let pixels = (0..size * size)
            .flat_map(|i| {
                let (x, y) = (at(i % size, flip_x), at(i / size, flip_y));
                tile[(y * size + x) as usize].map(|n| n.round() as u8)
            })
            .collect();
        let x = if flip_x { right - size } else { left };
        let y = if flip_y { bottom - size } else { top };
        if let Ok(raster) = media::Raster::from_rgba(size as usize, size as usize, pixels) {
            images::draw(dc, area(x, y, x + size, y + size), &raster);
        }
    }
}

/// The room that an item takes with its shadow.
pub(super) fn extent(ui: &Ui, index: usize) -> [i32; 4] {
    let [x, y, w, h] = ui.items[index].rect;
    let Some(shadow) = ui.shadows.get(&index) else {
        return [x, y, w, h];
    };
    let blur = shadow.blur.max(0);
    let [dx, dy] = shadow.offset;
    let [left, top] = [(blur - dx).max(0), (blur - dy).max(0)];
    let [right, bottom] = [(blur + dx).max(0), (blur + dy).max(0)];
    [x - left, y - top, w + left + right, h + top + bottom]
}

/// Later drawing of the window that also shows on a scroll area: what lets it
/// show through, and the shadows that fall on it.
pub(super) fn over_area(ui: &Ui, area: usize) -> impl Iterator<Item = usize> {
    let held = &ui.scrolls[area];
    let cast = ui.shadows.range(held.items.end..).map(|(&index, _)| index);
    let cast = cast.filter(|&index| {
        ui.scroll_of(index).is_none() && button::meets(held.rect, extent(ui, index))
    });
    let all: BTreeSet<usize> = surface::veils(ui, area).chain(cast).collect();
    all.into_iter()
}

/// The part of a normal distribution below `x` deviations.
fn below(x: f64) -> f64 {
    // Abramowitz and Stegun 7.1.27
    let z = x.abs() / std::f64::consts::SQRT_2;
    let sum = 1. + z * (0.278_393 + z * (0.230_389 + z * (0.000_972 + z * 0.078_108)));
    let outside = 0.5 / sum.powi(4);
    if x < 0. { outside } else { 1. - outside }
}

/// The shadow of the box at `rect`, only where the box does not cover it.
pub(super) unsafe fn cast(dc: HDC, rect: RECT, radius: i32, shadow: Shadow, scale: f64) {
    let px = |n: i32| (f64::from(n) * scale).round() as i32;
    let blur = px(shadow.blur.max(0));
    let [dx, dy] = shadow.offset.map(px);
    let near = |value: i32, from: i32, to: i32| {
        let deviation = (f64::from(blur) / 2.).max(0.01);
        let at = |edge: i32| below((f64::from(value - edge) + 0.5) / deviation);
        at(from) - at(to)
    };
    let radius = px(radius).max(0);
    let [left, right] = [rect.left + dx, rect.right + dx];
    let [top, bottom] = [rect.top + dy, rect.bottom + dy];
    let outer = [left - blur, top - blur, right + blur, bottom + blur];
    let hole = [
        rect.left + radius,
        rect.top + radius,
        rect.right - radius,
        rect.bottom - radius,
    ];
    let [r, g, b] = [16, 8, 0].map(|shift| part(shadow.color, shift) as u8);
    let strength = shadow.opacity.clamp(0., 1.) * 255.;
    for strip in [
        [outer[0], outer[1], outer[2], hole[1]],
        [outer[0], hole[3].max(hole[1]), outer[2], outer[3]],
        [outer[0], hole[1], hole[0], hole[3]],
        [hole[2].max(hole[0]), hole[1], outer[2], hole[3]],
    ] {
        let strip = RECT {
            left: strip[0],
            top: strip[1],
            right: strip[2],
            bottom: strip[3],
        };
        let (w, h) = (strip.right - strip.left, strip.bottom - strip.top);
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 || RectVisible(dc, &strip) == 0 {
            continue;
        }
        let across: Vec<f64> = (strip.left..strip.right)
            .map(|x| near(x, left, right))
            .collect();
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in strip.top..strip.bottom {
            let down = near(y, top, bottom) * strength;
            for x in &across {
                pixels.extend([r, g, b, (x * down).round() as u8]);
            }
        }
        if let Ok(raster) = media::Raster::from_rgba(w as usize, h as usize, pixels) {
            images::draw(dc, strip, &raster);
        }
    }
}

impl Host {
    /// A view with looks has smooth corners everywhere.
    pub(super) fn smooth(&self) -> bool {
        !self.ui.looks.is_empty() || !self.ui.shadows.is_empty()
    }

    /// Mark what is under a point of the view. Nothing runs while it rests.
    pub(super) unsafe fn hover(&mut self, at: Option<(i32, i32)>) {
        if self.ui.looks.is_empty() && self.hovered.is_empty() {
            return;
        }
        let over = at.map_or_else(Vec::new, |(x, y)| self.ui.hovered(x, y));
        let over = self.children.iter().filter(|c| over.contains(&c.index));
        let over: Vec<HWND> = over.map(|child| child.hwnd).collect();
        let before = std::mem::replace(&mut self.hovered, over);
        let mut changed = Vec::new();
        for child in &self.children {
            let [was, is] = [&before, &self.hovered].map(|list| list.contains(&child.hwnd));
            if was != is {
                STATES.with_borrow_mut(|states| {
                    if let Some(state) = states.get_mut(&(child.hwnd as usize)) {
                        state.hovered = is;
                    }
                });
                refresh(child.hwnd);
                changed.push(child.index);
            }
        }
        // A button on another one draws that one's surface around its corners.
        for child in &self.children {
            let on = |&below: &usize| {
                below < child.index
                    && button::within(self.ui.items[child.index].rect, self.ui.items[below].rect)
                    && self.ui.scroll_of(below) == self.ui.scroll_of(child.index)
            };
            if matches!(self.ui.items[child.index].kind, Kind::Btn(_)) && changed.iter().any(on) {
                InvalidateRect(child.hwnd, null(), 0);
            }
        }
    }

    /// The controls moved, not the pointer.
    pub(super) unsafe fn hover_again(&mut self, hwnd: HWND) {
        if self.ui.looks.is_empty() && self.hovered.is_empty() {
            return;
        }
        let at = pointer_in(hwnd).map(|[x, y]| {
            let logical = |value: i32| (f64::from(value) / self.scale).floor() as i32;
            (logical(x), logical(y))
        });
        self.hover(at);
    }

    /// A list closed because its place moved. Its trigger takes the keyboard
    /// back when one of the choices had it.
    pub(super) unsafe fn restore_closed(&mut self, hwnd: HWND) {
        if let Some(trigger) = self.scroll.take_closed(&self.ui)
            && GetFocus() == hwnd
            && let Some(child) = self.children.iter().find(|child| child.index == trigger)
        {
            SetFocus(child.hwnd);
        }
    }
}

/// The pointer in the pixels of the window, unless another window has it.
pub(super) unsafe fn pointer_in(hwnd: HWND) -> Option<[i32; 2]> {
    let mut point = POINT::default();
    if IsWindowVisible(hwnd) == 0 || GetCursorPos(&mut point) == 0 {
        return None;
    }
    let under = WindowFromPoint(point);
    if under.is_null() || GetAncestor(under, GA_ROOT) != hwnd {
        return None;
    }
    (ScreenToClient(hwnd, &mut point) != 0).then_some([point.x, point.y])
}

/// Give the fields, text areas and chosen buttons what the view asks for.
pub(super) unsafe fn sync(host: &Host, old: &Ui) {
    let ui = &host.ui;
    let chosen = |ui: &Ui| (0..ui.items.len()).any(|index| ui.is_selected(index));
    let chosen = chosen(old) || chosen(ui);
    for child in &host.children {
        let (hwnd, index) = (child.hwnd, child.index);
        match ui.items[index].kind {
            Kind::Field(_) | Kind::TextArea => dress(host, hwnd, index),
            Kind::Btn(_)
                if chosen
                    && ui.picker_part(index).is_none()
                    && ui.item_description(index).is_none() =>
            {
                if ui.is_selected(index) {
                    host.describe(hwnd, forms::PickerPart::Option(true).description());
                } else {
                    states::forget(host, hwnd, PROPID_ACC_DESCRIPTION);
                }
            }
            _ => {}
        }
    }
}

unsafe fn dress(host: &Host, hwnd: HWND, index: usize) {
    let ui = &host.ui;
    let area = matches!(ui.items[index].kind, Kind::TextArea);
    let before = state(hwnd);
    let next = ui.painted(index).map(|painted| State {
        painted,
        scale: host.scale,
        behind: host.behind(index),
        ring: ui.theme.ink(Style::Accent),
        hovered: host.hovered.contains(&hwnd),
        area,
    });
    if before != next {
        STATES.with_borrow_mut(|states| match next {
            Some(next) => states.insert(hwnd as usize, next),
            None => states.remove(&(hwnd as usize)),
        });
        let shape = |state: &State| (state.painted.padding, state.painted.radius, state.scale);
        let font = |state: &State| state.painted.font;
        if before.as_ref().map(font) != next.as_ref().map(font) {
            let font = host.font(next.map_or(Style::Body, |next| next.painted.font));
            SendMessageW(hwnd, WM_SETFONT, font as usize, 0);
            if !area {
                editing::refit_single_line(hwnd);
            }
        }
        if before.as_ref().map(shape) != next.as_ref().map(shape) {
            editing::recalculate_frame(hwnd);
        }
        if area {
            let margins = next.as_ref().map_or([0; 2], margins);
            editing::area_margins(hwnd, margins);
            editing::multiline_theme(hwnd, ui.theme);
        }
        refresh(hwnd);
    }
    if area {
        hint(ui, hwnd, index);
    }
}

unsafe fn hint(ui: &Ui, hwnd: HWND, index: usize) {
    let painted = ui.painted(index);
    let next = ui.placeholders.get(&index).map(|text| Hint {
        text: text.encode_utf16().collect(),
        color: painted.map_or(ui.theme.ink(Style::Muted), |look| look.hint),
        font: painted.map_or(Style::Body, |look| look.font),
        shown: blank(hwnd),
    });
    let known = HINTS.with_borrow(|hints| {
        let known = hints.get(&(hwnd as usize));
        let key = |hint: &Hint| (hint.text.clone(), hint.color, hint.font);
        known.map(key) == next.as_ref().map(key)
    });
    if known {
        return;
    }
    let shown = next.is_some();
    HINTS.with_borrow_mut(|hints| match next {
        Some(next) => hints.insert(hwnd as usize, next),
        None => hints.remove(&(hwnd as usize)),
    });
    if shown {
        editing::SetWindowSubclass(hwnd, hinted, 7, 0);
    } else {
        editing::RemoveWindowSubclass(hwnd, hinted, 7);
    }
    InvalidateRect(hwnd, null(), 1);
}

unsafe fn blank(hwnd: HWND) -> bool {
    GetWindowTextLengthW(hwnd) == 0 && !has_composition(hwnd)
}

/// Rich Edit has no cue banner, so draw the hint over an empty text.
unsafe extern "system" fn hinted(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    const EM_REPLACESEL: u32 = 0x00c2;
    const EM_UNDO: u32 = 0x00c7;
    const EM_REDO: u32 = WM_USER + 84;
    if message == WM_NCDESTROY {
        HINTS.with_borrow_mut(|hints| hints.remove(&(hwnd as usize)));
        editing::RemoveWindowSubclass(hwnd, hinted, id);
    }
    let result = editing::DefSubclassProc(hwnd, message, wp, lp);
    match message {
        WM_PAINT if blank(hwnd) => {
            HideCaret(hwnd);
            let dc = GetDC(hwnd);
            if !dc.is_null() {
                draw_hint(hwnd, dc);
                ReleaseDC(hwnd, dc);
            }
            ShowCaret(hwnd);
        }
        WM_PRINTCLIENT if blank(hwnd) => draw_hint(hwnd, wp as HDC),
        WM_CHAR
        | WM_KEYDOWN
        | WM_SETTEXT
        | WM_PASTE
        | WM_CUT
        | WM_CLEAR
        | WM_UNDO
        | WM_IME_STARTCOMPOSITION
        | WM_IME_COMPOSITION
        | WM_IME_ENDCOMPOSITION
        | EM_REPLACESEL
        | EM_UNDO
        | EM_REDO => {
            let now = blank(hwnd);
            let changed = HINTS.with_borrow_mut(|hints| {
                let hint = hints.get_mut(&(hwnd as usize));
                hint.is_some_and(|hint| std::mem::replace(&mut hint.shown, now) != now)
            });
            if changed {
                InvalidateRect(hwnd, null(), 1);
            }
        }
        _ => {}
    }
    result
}

unsafe fn draw_hint(hwnd: HWND, dc: HDC) {
    const EM_GETRECT: u32 = 0x00b2;
    let mut area = RECT::default();
    SendMessageW(hwnd, EM_GETRECT, 0, (&raw mut area) as isize);
    let [before, after] = state(hwnd).as_ref().map_or([0; 2], margins);
    area.left += before;
    area.right -= after;
    HINTS.with_borrow(|hints| {
        let Some(hint) = hints.get(&(hwnd as usize)) else {
            return;
        };
        let font = in_window(GetAncestor(hwnd, GA_ROOT), || {
            HOST.with(|slot| Some(slot.try_borrow().ok()?.as_ref()?.font(hint.font)))
        });
        let saved = SaveDC(dc);
        if let Some(font) = font.flatten() {
            SelectObject(dc, font);
        }
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, rgb(hint.color));
        DrawTextW(
            dc,
            hint.text.as_ptr(),
            hint.text.len() as i32,
            &mut area,
            DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        RestoreDC(dc, saved);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    const BACK: u32 = 0xffffff;
    const FILL: u32 = 0x204060;
    const HOVER: u32 = 0x40a040;
    const PRESS: u32 = 0xa04040;
    const EDGE: u32 = 0x00c0ff;
    const MARK: u32 = 0xc000c0;

    #[derive(Default)]
    struct Data {
        open: Cell<bool>,
        plain: Cell<bool>,
        width: Cell<i32>,
        text: RefCell<String>,
    }
    struct Model(Rc<Data>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Looks"
        }
        fn size(&self) -> (i32, i32) {
            (800 + self.0.width.get(), 600)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, text: String) {
            *self.0.text.borrow_mut() = text;
        }
        fn dispatch(&mut self, action: &Action) {
            if action.key() == "p:toggle" {
                self.0.open.set(!self.0.open.get());
            }
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.panel([0, 0, 900, 600], Fill::Rgb(BACK), 0);
            let look = Look::new()
                .fill(Fill::Rgb(FILL))
                .ink(Style::Color(0xffffff))
                .hovered(Shade::new().fill(Fill::Rgb(HOVER)))
                .pressed(Shade::new().fill(Fill::Rgb(PRESS)))
                .focused(Shade::new().border(Fill::Rgb(EDGE)))
                .radius(10)
                .accent(Fill::Rgb(MARK), Fill::Rgb(BACK));
            let content = |ui: &mut Ui| {
                let id = Action::none().id("card");
                ui.button([20, 20, 200, 60], "", id, Button::Plain);
                let id = Action::none().id("inner");
                ui.button([180, 30, 30, 30], "", id, Button::Plain);
                ui.field([240, 20, 160, 40], "", "f", false);
                ui.placeholder("HHHHH", |ui| ui.text_area([420, 20, 160, 80], "Notes", "n"));
                ui.switch([600, 20, 60, 30], "S", Action::none().id("s"), true);
            };
            if self.0.plain.get() {
                content(&mut ui);
            } else {
                ui.look(look.padding(36, 14), |ui| {
                    ui.field([240, 120, 160, 40], "", "q", false);
                });
                ui.panel([252, 132, 16, 16], Fill::Rgb(MARK), 0);
                ui.look(look, content);
            }
            let shadow = Shadow {
                blur: 20,
                offset: [0, 0],
                opacity: 1.,
                color: 0,
            };
            ui.shadow(shadow, |ui| {
                ui.panel([620, 200, 100, 100], Fill::Rgb(FILL), 0)
            });
            let area = [20, 200, 400, 120];
            ui.scroll_area(area, "page", ScrollAxes::Vertical, [0, 900], |ui, _| {
                let items: Vec<_> = (0..40)
                    .map(|n| (n.to_string(), format!("Item {n}")))
                    .collect();
                let items: Vec<_> = items.iter().map(|(a, b)| (&**a, &**b)).collect();
                let look = PickerLook {
                    list: Look::new().fill(Fill::Rgb(FILL)),
                    shadow: Some(Shadow::default()),
                    max_height: Some(200),
                    ..PickerLook::default()
                };
                ui.picker_look(look, |ui| {
                    ui.select(
                        [40, 220, 200, 32],
                        "Item 30",
                        self.0.open.get(),
                        "p",
                        &items,
                    )
                });
            });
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

    /// The colors at window points of what `draw` puts on a sheet of the
    /// window's size.
    unsafe fn sheet(points: &[[i32; 2]], draw: impl FnOnce(HDC)) -> Vec<u32> {
        let scale = host(|h| h.scale);
        let px = |n: i32| (f64::from(n) * scale).round() as i32;
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, px(800), px(600));
        let previous = SelectObject(dc, bitmap);
        draw(dc);
        let found = points
            .iter()
            .map(|&[x, y]| rgb(GetPixel(dc, px(x), px(y))))
            .collect();
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        found
    }

    unsafe fn button(action: &str, state: u32, points: &[[i32; 2]]) -> Vec<u32> {
        let hwnd = child(action);
        sheet(points, |dc| {
            host(|h| {
                let index = h.children.iter().find(|c| c.hwnd == hwnd).unwrap().index;
                let [_, _, w, height] = h.ui.items[index].rect;
                assert!(h.draw_button(&DRAWITEMSTRUCT {
                    CtlType: ODT_BUTTON,
                    CtlID: index as u32 + 100,
                    itemState: state,
                    hwndItem: hwnd,
                    hDC: dc,
                    rcItem: RECT {
                        left: 0,
                        top: 0,
                        right: h.px(w),
                        bottom: h.px(height),
                    },
                    ..Default::default()
                }));
            });
        })
    }

    unsafe fn print(action: &str, points: &[[i32; 2]]) -> Vec<u32> {
        let hwnd = child(action);
        let all = PRF_CLIENT | PRF_NONCLIENT | PRF_ERASEBKGND;
        sheet(points, |dc| {
            SendMessageW(hwnd, WM_PRINT, dc as usize, all as isize);
        })
    }

    fn run(test: impl FnOnce(HWND, &Data)) {
        let data = Rc::new(Data::default());
        with_window(Model(data.clone()), false, |hwnd| test(hwnd, &data));
    }

    #[test]
    fn a_button_shows_each_state() {
        run(|_, _| unsafe {
            let points = [[40, 20], [0, 0], [175, 25]];
            assert_eq!(button("card", 0, &points), [FILL, BACK, FILL]);
            // Over the small button the card keeps the state.
            host(|h| h.hover(Some((190, 40))));
            assert_eq!(button("card", 0, &points), [HOVER, BACK, HOVER]);
            assert_eq!(button("inner", 0, &[[15, 15], [0, 0]]), [HOVER, HOVER]);
            host(|h| h.hover(Some((60, 40))));
            assert_eq!(button("card", ODS_SELECTED, &points), [PRESS, BACK, PRESS]);
            // Around its corners the small button shows the card.
            assert_eq!(button("inner", 0, &[[15, 15], [0, 0]]), [FILL, HOVER]);
            host(|h| h.hover(None));
            assert_eq!(button("inner", 0, &[[0, 0]]), [FILL]);
            assert_eq!(button("card", 0, &points), [FILL, BACK, FILL]);
            let focused = button("card", ODS_FOCUS, &[[60, 0], [40, 30]]);
            assert_eq!(focused, [EDGE, FILL]);
            // The corner has pixels between both colors.
            let near: Vec<_> = (0..100).map(|n| [n % 10, n / 10]).collect();
            let near = button("card", 0, &near);
            assert!(near.iter().any(|&c| c != FILL && c != BACK), "{near:x?}");
        });
    }

    #[test]
    fn rounded_edits_expose_the_background_and_release_the_clip_when_plain() {
        run(|hwnd, data| unsafe {
            let clipped = |id| {
                let window = child(id);
                host(|h| {
                    let control = h.children.iter().find(|c| c.hwnd == window).unwrap();
                    control
                        .region
                        .first()
                        .is_some_and(|(_, diameter)| *diameter == 2 * h.px(10))
                })
            };
            assert!(clipped("f") && clipped("n"));
            data.plain.set(true);
            host(|h| h.render(hwnd));
            assert!(!clipped("f") && !clipped("n"));
        });
    }

    #[test]
    fn fields_take_the_look_and_give_it_back() {
        run(|hwnd, data| unsafe {
            for action in ["f", "n"] {
                let seen = print(action, &[[80, 36], [80, 4], [0, 0]]);
                assert_eq!(seen, [FILL, FILL, BACK], "{action}");
            }
            let row: Vec<_> = (8..60).map(|x| [x, 14]).collect();
            assert!(print("n", &row).iter().any(|&c| c != FILL), "the hint");
            SetWindowTextW(child("n"), wide("i").as_ptr());
            let far: Vec<_> = (20..60).map(|x| [x, 14]).collect();
            assert!(print("n", &far).iter().all(|&c| c == FILL), "no hint");
            SetFocus(child("f"));
            assert_eq!(print("f", &[[80, 0], [80, 36]]), [EDGE, FILL]);
            SetFocus(hwnd);
            let native = child("f");
            data.plain.set(true);
            host(|h| h.render(hwnd));
            assert!(!dressed(native) && !dressed(child("n")));
            assert_ne!(print("f", &[[80, 36]]), [FILL]);
        });
    }

    #[test]
    fn the_icon_of_a_field_lies_on_its_padding() {
        run(|_, _| unsafe {
            let points = [[20, 20], [6, 20], [80, 36], [0, 0], [159, 39]];
            assert_eq!(print("q", &points), [MARK, FILL, FILL, BACK, BACK]);
            SetFocus(child("q"));
            assert_eq!(print("q", &[[20, 20], [80, 0]]), [MARK, EDGE]);
        });
    }

    #[test]
    fn a_shadow_fades_out_around_its_box() {
        run(|_, _| unsafe {
            let points = [[621, 250], [618, 250], [608, 250], [595, 250]];
            let seen = sheet(&points, |dc| {
                host(|h| h.paint_items(dc, 0..h.ui.items.len(), [0, 0]));
            });
            let [inside, near, far, out] = seen[..] else {
                unreachable!()
            };
            assert_eq!((inside, out), (FILL, BACK));
            assert!(
                near & 255 < 180 && far & 255 > near & 255,
                "{near:x} {far:x}"
            );
        });
    }

    #[test]
    fn a_list_of_an_area_lies_over_it_and_closes_with_it() {
        run(|hwnd, data| unsafe {
            let open = || {
                data.open.set(true);
                host(|h| {
                    h.render(hwnd);
                    assert_eq!(h.ui.scrolls[1].key, "p:list");
                    let current = |item: &Item| item.action == "p:pick:30";
                    let current = h.ui.items.iter().position(current).unwrap();
                    assert!(h.ui.visible_rect(current).is_some());
                    let area = h.areas[1].hwnd;
                    let child = h.children.iter().find(|c| c.index == current).unwrap();
                    assert_eq!(GetParent(child.hwnd), area);
                    let mut native = RECT::default();
                    GetWindowRect(child.hwnd, &mut native);
                    MapWindowPoints(null_mut(), hwnd, (&raw mut native).cast(), 2);
                    assert_eq!([native.left, native.top], h.corner(current));
                    // The page is cut open below the list.
                    assert!(!h.areas[0].region.is_empty());
                    child.hwnd
                })
            };
            SetFocus(open());
            assert!(scroll::scroll(hwnd, |_| Some((0, [0., 10.]))));
            assert!(!data.open.get());
            assert_eq!(GetFocus(), child("p:toggle"));
            host(|h| assert!(h.ui.popups.is_empty()));

            scroll::scroll(hwnd, |_| Some((0, [0., 0.])));
            open();
            // The list itself scrolls.
            assert!(scroll::scroll(hwnd, |_| Some((1, [0., 40.]))));
            assert!(data.open.get());
            data.width.set(20);
            host(|h| h.render(hwnd));
            assert!(!data.open.get());
        });
    }

    #[test]
    fn a_view_without_looks_keeps_nothing() {
        run(|hwnd, data| unsafe {
            host(|h| h.hover(Some((60, 40))));
            assert_eq!(host(|h| h.hovered.len()), 1);
            data.plain.set(true);
            host(|h| h.render(hwnd));
            host(|h| h.hover(Some((60, 40))));
            assert_eq!(host(|h| h.hovered.len()), 0);
            assert!(STATES.with_borrow(|states| states.is_empty()));
        });
    }
}
