//! Owner-drawn buttons. A button is a child window, which hides everything the
//! parent draws under it, so it draws that part of the view itself.
use super::*;

// Whether two rectangles share a pixel. A box is drawn one pixel past its edge.
pub(super) fn meets([x, y, w, h]: [i32; 4], [a, b, c, d]: [i32; 4]) -> bool {
    a <= x + w && b <= y + h && a + c >= x && b + d >= y
}

// Whether `inner` is a part of `outer`, such as a badge just past its edge.
pub(super) fn within([a, b, c, d]: [i32; 4], [x, y, w, h]: [i32; 4]) -> bool {
    a >= x && b >= y && a + c <= x + w + 2 && b + d <= y + h + 2
}

// Whether a box with round corners still paints every pixel of `rect`.
fn fills([a, b, c, d]: [i32; 4], radius: i32, [x, y, w, h]: [i32; 4]) -> bool {
    a <= x
        && b <= y
        && a + c >= x + w
        && b + d >= y + h
        && (radius <= 0
            || a + radius <= x && x + w <= a + c - radius
            || b + radius <= y && y + h <= b + d - radius)
}

// Keep one scratch surface per window. compose_button paints the entire
// background on each draw, so there is no retained button content.
pub(super) struct Scratch {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    size: [i32; 2],
}

impl Scratch {
    unsafe fn new(target: HDC, size: [i32; 2]) -> Option<Self> {
        let dc = CreateCompatibleDC(target);
        if dc.is_null() {
            return None;
        }
        let bitmap = CreateCompatibleBitmap(target, size[0], size[1]);
        if bitmap.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bitmap);
        if old.is_null() {
            DeleteObject(bitmap);
            DeleteDC(dc);
            return None;
        }
        Some(Self {
            dc,
            bitmap,
            old,
            size,
        })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

impl Host {
    pub(super) unsafe fn draw_button(&self, d: &DRAWITEMSTRUCT) -> bool {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Button);
        let Some(i) = (d.CtlID as usize).checked_sub(100) else {
            return false;
        };
        let Some(item) = self.ui.items.get(i) else {
            return false;
        };
        let Kind::Btn(style) = item.kind else {
            return false;
        };
        if let Some(index) = self.ui.scroll_of(i)
            && let Some(canvas) = self.areas.get(index).and_then(|area| area.canvas.as_ref())
        {
            canvas.repainted();
        }
        // Draw off the screen. The layers would flicker while the button repaints.
        let RECT {
            left,
            top,
            right,
            bottom,
        } = d.rcItem;
        let size = [right - left, bottom - top];
        let cache = self
            .button_buffer
            .take()
            .filter(|b| b.size == size)
            .or_else(|| Scratch::new(d.hDC, size));
        if let Some(buffer) = cache {
            let saved = SaveDC(buffer.dc);
            SetViewportOrgEx(buffer.dc, -left, -top, null_mut());
            self.compose_button(buffer.dc, d, i, style);
            let ok = BitBlt(
                d.hDC, left, top, size[0], size[1], buffer.dc, left, top, SRCCOPY,
            ) != 0;
            if saved != 0
                && RestoreDC(buffer.dc, saved) != 0
                && ok
                && size[0].saturating_mul(size[1]) <= 1_048_576
            {
                self.button_buffer.set(Some(buffer));
            }
            if ok {
                return true;
            }
        }
        let saved = SaveDC(d.hDC);
        self.compose_button(d.hDC, d, i, style);
        RestoreDC(d.hDC, saved);
        true
    }

    // What the parent draws under the button, the button's own surface and
    // label, then what the view puts on it, all in the order of the items.
    pub(super) unsafe fn compose_button(
        &self,
        dc: HDC,
        d: &DRAWITEMSTRUCT,
        i: usize,
        style: Button,
    ) {
        let item = &self.ui.items[i];
        // Rectangles are comparable only within one scroll area.
        let scroll = self.ui.scroll_of(i);
        let (first, last) = scroll.map_or((0, self.ui.items.len()), |area| {
            let items = &self.ui.scrolls[area].items;
            (items.start, items.end)
        });
        let direct = |j: &usize| self.ui.scroll_of(*j) == scroll;
        let near = |j: &usize| meets(item.rect, looks::extent(&self.ui, *j)) && direct(j);
        let [x, y, ..] = item.rect;
        let origin = [self.px(x), self.px(y)];
        // Nothing shows through the topmost opaque box that fills the button.
        let cover = (first..i).rev().filter(near).find(|&j| {
            let layer = &self.ui.items[j];
            matches!(layer.kind, Kind::Box(fill, radius)
                if opaque(fill) && fills(layer.rect, radius, item.rect))
                && self.ui.item_opacity(j) >= 1.
        });
        SetBkMode(dc, TRANSPARENT as i32);
        if cover.is_none() {
            FillRect(dc, &d.rcItem, self.base_brush());
            // The window behind a scroll area does not move with the button.
            if scroll.is_some() {
                let behind = (0..first).filter(|&j| self.ui.scroll_of(j).is_none());
                self.paint_items(dc, behind, self.corner(i));
            }
        }
        let from = cover.unwrap_or(first);
        self.paint_below(dc, (from..i).filter(near), origin);

        let active = matches!(style, Button::ActiveRow | Button::Selected)
            || d.itemState & ODS_SELECTED != 0;
        let filled = matches!(
            style,
            Button::Normal
                | Button::Primary
                | Button::Danger
                | Button::Selected
                | Button::ActiveRow
        );
        let [x, y, w, h] = item.rect;
        let bg = if active {
            Fill::Rgb(self.ui.theme.fill(Fill::Selected))
        } else {
            match style {
                Button::Normal => Fill::Rgb(self.ui.theme.fill(Fill::Sidebar)),
                Button::Primary => Fill::Rgb(self.ui.theme.fill(Fill::Blue)),
                Button::Danger => Fill::Rgb(self.ui.theme.fill(Fill::Error)),
                _ => button_background(&self.ui, i),
            }
        };
        let custom_colors = self.ui.theme.button_colors(style);
        let bg = custom_colors.map_or(bg, |(background, _)| Fill::Rgb(background));
        // A clear button follows the corners of the panel that it lies on.
        let panel = (from..i).rev().filter(near).find_map(|j| {
            let layer = &self.ui.items[j];
            match layer.kind {
                Kind::Box(_, radius @ 1..) if layer.rect == item.rect => Some(radius),
                _ => None,
            }
        });
        let mut corner = panel.filter(|_| !filled).unwrap_or(7);
        // A highlight over pictures or text must leave them readable.
        let holds = (from..i).filter(near).any(|j| {
            let rect = self.ui.items[j].rect;
            rect != item.rect && within(rect, item.rect)
        });
        // A disabled button is drawn faded, with everything inside it, unless
        // the model fades it already.
        let disabled = d.itemState & ODS_DISABLED != 0;
        let dim = if disabled && self.ui.item_opacity(i) >= 1. {
            0.4
        } else {
            1.
        };
        let look = self.ui.painted(i);
        let focused = d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0;
        items::blended(dc, d.rcItem, self.ui.item_opacity(i) * dim, |dc| {
            if let Some(look) = &look {
                let held = Held {
                    hovered: !disabled && self.hovered.contains(&d.hwndItem),
                    pressed: d.itemState & ODS_SELECTED != 0,
                    focused,
                };
                self.draw_look(dc, d.rcItem, &item.text, style, look, held);
                return;
            }
            if filled {
                // Match a paired Win32 EDIT without clipping its native focus border.
                let paired = style == Button::Normal
                    && [-1isize, 1].into_iter().any(|step| {
                        let Some(peer) = i
                            .checked_add_signed(2 * step)
                            .and_then(|k| self.ui.items.get(k))
                        else {
                            return false;
                        };
                        matches!(peer.kind, Kind::Btn(Button::Normal))
                            && peer.rect[1..] == item.rect[1..]
                            && i.checked_add_signed(step)
                                .and_then(|j| self.ui.items.get(j))
                                .is_some_and(|other| {
                                    let [a, b, c, d] = other.rect;
                                    matches!(other.kind, Kind::Field(_))
                                        && y == b
                                        && h == d
                                        && ((0..=8).contains(&(a - x - w))
                                            || (0..=8).contains(&(x - a - c)))
                                })
                    });
                if paired {
                    corner = 2;
                }
                appearance::rounded(dc, d.rcItem, self.px(corner), self.brush(bg));
            } else if active && holds {
                items::blended(dc, d.rcItem, 0.4, |dc| {
                    self.fill_box(dc, d.rcItem, bg, panel.unwrap_or(0));
                });
            } else if active {
                FillRect(dc, &d.rcItem, self.brush(bg));
            }
            SetBkMode(dc, TRANSPARENT as i32);
            if !item.text.trim().is_empty() {
                let mut r = d.rcItem;
                let align = if matches!(style, Button::ActiveRow | Button::Row) {
                    r.left += self.px(if item.text.starts_with("     ") {
                        33
                    } else {
                        9
                    });
                    DT_LEFT
                } else {
                    DT_CENTER
                };
                SelectObject(dc, self.font(Style::Body));
                SetTextColor(
                    dc,
                    rgb(custom_colors.map_or_else(
                        || {
                            self.ui.theme.ink(if active {
                                Style::OnSelected
                            } else {
                                Style::Body
                            })
                        },
                        |(_, foreground)| foreground,
                    )),
                );
                let caption = wide(&crate::fonts::drawable(item.text.trim()));
                if align != DT_CENTER || !fast_text::draw(dc, &caption, &r, true) {
                    DrawTextW(
                        dc,
                        caption.as_ptr(),
                        -1,
                        &mut r,
                        align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }
            }
        });
        // Later buttons draw what lies on them. Their windows are above this one.
        let mut theirs: Vec<[i32; 4]> = Vec::new();
        let mut above = Vec::new();
        for j in (i + 1..last).filter(near) {
            let layer = &self.ui.items[j];
            if matches!(layer.kind, Kind::Btn(_)) {
                theirs.push(layer.rect);
            } else if !theirs.iter().any(|&other| within(layer.rect, other)) {
                above.push(j);
            }
        }
        if dim < 1. {
            for j in above {
                let inside = within(self.ui.items[j].rect, item.rect);
                items::blended(dc, d.rcItem, if inside { dim } else { 1. }, |dc| {
                    self.paint_items(dc, std::iter::once(j), origin);
                });
            }
        } else {
            self.paint_items(dc, above.into_iter(), origin);
        }
        // The window's shades lie over its scroll areas, buttons included.
        if let Some(area) = scroll {
            self.paint_items(dc, looks::over_area(&self.ui, area), self.corner(i));
        }
        if let Some(look) = look {
            if focused && !look.own_ring {
                let color = self.ui.theme.ink(Style::Accent);
                let ring = Some((color, self.px(2)));
                looks::shape(dc, d.rcItem, self.px(look.radius), None, ring);
            }
        } else if focused {
            let trigger =
                self.ui.gestures.iter().any(
                    |g| matches!(g, Gesture::Choice { trigger, .. } if trigger == &item.action),
                );
            if !trigger {
                appearance::focus_ring(
                    dc,
                    d.rcItem,
                    self.px(2),
                    self.px(corner),
                    self.ui.theme.ink(Style::Accent),
                );
            }
        }
    }

    /// Boxes, text and pictures below a button, and the surfaces of the other
    /// buttons that it lies on. Those have windows of their own, which the
    /// button covers.
    unsafe fn paint_below(
        &self,
        dc: HDC,
        items: impl Iterator<Item = usize>,
        [left, top]: [i32; 2],
    ) {
        for index in items {
            let item = &self.ui.items[index];
            let look = match item.kind {
                Kind::Btn(_) => self.ui.painted(index),
                _ => None,
            };
            let Some(look) = look else {
                self.paint_items(dc, std::iter::once(index), [left, top]);
                continue;
            };
            let [x, y, w, h] = item.rect;
            let rect = RECT {
                left: self.px(x) - left,
                top: self.px(y) - top,
                right: self.px(x + w) - left,
                bottom: self.px(y + h) - top,
            };
            let child = self.children.iter().find(|child| child.index == index);
            let enabled = child.is_none_or(|child| IsWindowEnabled(child.hwnd) != 0);
            let held = Held {
                hovered: enabled && child.is_some_and(|child| self.hovered.contains(&child.hwnd)),
                ..Held::default()
            };
            let opacity = self.ui.item_opacity(index);
            let dim = if enabled || opacity < 1. { 1. } else { 0.4 };
            items::blended(dc, rect, opacity * dim, |dc| {
                self.draw_look(dc, rect, "", Button::Normal, &look, held);
            });
        }
    }

    pub(super) unsafe fn draw_look(
        &self,
        dc: HDC,
        rect: RECT,
        text: &str,
        style: Button,
        look: &Painted,
        held: Held,
    ) {
        let paint = look.at(held);
        let border = paint
            .border
            .map(|(color, width)| (color, self.px(width).max(1)));
        looks::shape(dc, rect, self.px(look.radius), paint.fill, border);
        if text.trim().is_empty() {
            return;
        }
        let [before, after] = look.padding.map(|n| self.px(n));
        let mut inner = rect;
        inner.left += before;
        inner.right -= after;
        let align = if matches!(style, Button::ActiveRow | Button::Row) {
            DT_LEFT
        } else {
            DT_CENTER
        };
        SetBkMode(dc, TRANSPARENT as i32);
        let previous = SelectObject(dc, self.text_font(look.font, text));
        SetTextColor(dc, rgb(paint.ink));
        DrawTextW(
            dc,
            wide(&crate::fonts::drawable(text.trim())).as_ptr(),
            -1,
            &mut inner,
            align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(dc, previous);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    const RED: u32 = 0xff0000;
    const GREEN: u32 = 0x00ff00;
    const BLUE: u32 = 0x0000ff;
    const MAGENTA: u32 = 0xff00ff;
    const WHITE: u32 = 0xffffff;

    struct Model(Rc<Cell<u32>>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Card button"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            const SQUARE: VectorIcon = VectorIcon {
                view_box: [0., 0., 24., 24.],
                paths: &[VectorPath::fill("M0 0h24v24H0z")],
            };
            let image = media::Raster::from_rgb(2, 2, vec![BLUE; 4]).unwrap();
            let ink = Style::Body.colored(MAGENTA);
            let mut ui = Ui::default();
            ui.panel([0, 0, 240, 200], Fill::Rgb(WHITE), 0);
            // A card with a border, drawn around and inside its button.
            ui.panel([10, 10, 200, 150], Fill::Rgb(RED), 0);
            ui.panel([11, 11, 198, 148], Fill::Rgb(WHITE), 0);
            ui.panel([20, 20, 20, 20], Fill::Rgb(GREEN), 0);
            ui.raster_image([50, 20, 20, 20], &image);
            ui.icon([80, 20, 24, 24], SQUARE, ink);
            let card = Action::none().id("card");
            ui.button([10, 10, 200, 150], "", card, Button::Plain);
            ui.panel([20, 60, 20, 20], Fill::Rgb(GREEN), 0);
            let small = Action::none().id("small");
            ui.button([150, 20, 40, 30], "", small, Button::Plain);
            ui.panel([155, 25, 10, 10], Fill::Rgb(BLUE), 0);
            ui.panel([20, 100, 20, 20], Fill::Rgb(self.0.get()), 0);
            ui.icon([50, 100, 24, 24], SQUARE, ink);
            ui.raster_image([80, 100, 20, 20], &image);
            ui.opacity(0.5, |ui| {
                ui.panel([110, 100, 20, 20], Fill::Rgb(RED), 0);
            });
            ui
        }
    }

    unsafe fn host<T>(f: impl FnOnce(&mut Host) -> T) -> T {
        HOST.with(|slot| f(slot.borrow_mut().as_mut().unwrap()))
    }

    /// The colors that a button paints at these window points.
    unsafe fn colors(action: &str, state: u32, points: &[[i32; 2]]) -> Vec<u32> {
        host(|h| {
            let index =
                h.ui.items
                    .iter()
                    .position(|it| it.action == action)
                    .unwrap();
            let child = h.children.iter().find(|c| c.index == index).unwrap();
            let [x, y, w, height] = h.ui.items[index].rect;
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, h.px(w), h.px(height));
            let previous = SelectObject(dc, bitmap);
            let drawn = DRAWITEMSTRUCT {
                CtlType: ODT_BUTTON,
                CtlID: index as u32 + 100,
                itemState: state,
                hwndItem: child.hwnd,
                hDC: dc,
                rcItem: RECT {
                    left: 0,
                    top: 0,
                    right: h.px(w),
                    bottom: h.px(height),
                },
                ..Default::default()
            };
            assert!(h.draw_button(&drawn));
            let found = points
                .iter()
                .map(|&[a, b]| rgb(GetPixel(dc, h.px(a) - h.px(x), h.px(b) - h.px(y))))
                .collect();
            SelectObject(dc, previous);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            found
        })
    }

    fn run(test: impl FnOnce(HWND, &Cell<u32>)) {
        let color = Rc::new(Cell::new(GREEN));
        super::super::with_window(Model(color.clone()), false, |hwnd| test(hwnd, &color));
    }

    // Border, box, image and vector before the button; a box before and after
    // another button, a vector and an image; the blank card.
    const INSIDE: [[i32; 2]; 9] = [
        [10, 50],
        [30, 30],
        [60, 30],
        [92, 32],
        [30, 70],
        [30, 110],
        [62, 112],
        [90, 110],
        [40, 140],
    ];

    #[test]
    fn a_card_button_shows_what_is_around_and_on_it_at_every_scale() {
        run(|_, _| unsafe {
            for scale in [1., 1.5, 2.] {
                host(|h| h.scale = scale);
                assert_eq!(
                    colors("card", 0, &INSIDE),
                    [
                        RED, GREEN, BLUE, MAGENTA, GREEN, GREEN, MAGENTA, BLUE, WHITE
                    ],
                    "{scale}"
                );
                let faded = colors("card", 0, &[[120, 110]])[0];
                assert_eq!(faded >> 16, 0xff, "{scale}");
                assert!((126..=129).contains(&(faded & 0xff)), "{scale} {faded:x}");
                // What the other button draws is left to it.
                assert_eq!(colors("card", 0, &[[160, 30]]), [WHITE], "{scale}");
                assert_eq!(
                    colors("small", 0, &[[160, 30], [152, 22]]),
                    [BLUE, WHITE],
                    "{scale}"
                );
            }
        });
    }

    #[test]
    fn a_pressed_or_disabled_card_button_keeps_its_content() {
        run(|_, _| unsafe {
            let pressed = colors("card", ODS_SELECTED, &INSIDE);
            let blank = pressed[8];
            assert_ne!(blank, WHITE);
            for (index, color) in pressed[1..8].iter().enumerate() {
                assert_ne!(*color, blank, "{index}");
            }
            let off = colors("card", ODS_DISABLED, &INSIDE);
            // What is below the button is not a part of it.
            assert_eq!(off[1..4], [GREEN, BLUE, MAGENTA]);
            for color in [off[4], off[5]] {
                assert!(color != GREEN && color != WHITE, "{color:x}");
            }
        });
    }

    #[test]
    fn a_change_under_a_button_repaints_it() {
        run(|hwnd, color| unsafe {
            // USER keeps update regions only for shown windows. A fully
            // transparent one does not appear on the screen.
            let extra = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize;
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | extra);
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, flags);
            let child = |action: &str| {
                host(|h| {
                    let named = |c: &&Child| h.ui.items[c.index].action == action;
                    h.children.iter().find(named).unwrap().hwnd
                })
            };
            let dirty = |hwnd: HWND| GetUpdateRect(hwnd, null_mut(), 0) != 0;
            let (card, small) = (child("card"), child("small"));
            ValidateRect(card, null());
            ValidateRect(small, null());
            host(|h| h.render(hwnd));
            assert!(!dirty(card) && !dirty(small), "nothing changed");
            color.set(RED);
            host(|h| h.render(hwnd));
            assert!(dirty(card));
            assert!(!dirty(small));
        });
    }
}

#[cfg(test)]
mod veil_tests {
    use super::super::bars;
    use super::*;
    use std::{cell::Cell, rc::Rc};

    struct Model(Rc<Cell<bool>>);
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Dialog"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.panel([0, 0, 240, 200], Fill::Rgb(0xffffff), 0);
            ui.scroll_area(
                [0, 0, 100, 200],
                "list",
                ScrollAxes::Vertical,
                [100, 600],
                |ui, _| {
                    ui.panel([0, 0, 100, 600], Fill::Rgb(0xff0000), 0);
                    ui.button(
                        [10, 10, 80, 30],
                        "",
                        Action::none().id("row"),
                        Button::Plain,
                    );
                },
            );
            if self.0.get() {
                ui.opacity(0.5, |ui| {
                    ui.panel([0, 0, 240, 200], Fill::Rgb(0x000000), 0);
                });
                ui.panel([60, 60, 120, 80], Fill::Rgb(0x0000ff), 0);
            }
            ui
        }
    }

    unsafe fn host<T>(f: impl FnOnce(&mut Host) -> T) -> T {
        HOST.with(|slot| f(slot.borrow_mut().as_mut().unwrap()))
    }

    // The area's background, the row button's surface, and the area's region.
    unsafe fn seen() -> (u32, u32, bool) {
        host(|h| {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, h.px(100), h.px(200));
            let previous = SelectObject(dc, bitmap);
            let part = RECT {
                left: 0,
                top: 0,
                right: h.px(100),
                bottom: h.px(200),
            };
            h.draw_area(dc, 0, part);
            let area = rgb(GetPixel(dc, h.px(20), h.px(180)));
            let row = h.ui.items.iter().position(|it| it.action == "row").unwrap();
            let child = h.children.iter().find(|c| c.index == row).unwrap();
            let drawn = DRAWITEMSTRUCT {
                CtlType: ODT_BUTTON,
                CtlID: row as u32 + 100,
                hwndItem: child.hwnd,
                hDC: dc,
                rcItem: RECT {
                    left: 0,
                    top: 0,
                    right: h.px(80),
                    bottom: h.px(30),
                },
                ..Default::default()
            };
            assert!(h.draw_button(&drawn));
            let button = rgb(GetPixel(dc, h.px(5), h.px(5)));
            SelectObject(dc, previous);
            DeleteObject(bitmap);
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
            (area, button, !h.areas[0].region.is_empty())
        })
    }

    #[test]
    fn a_dialog_shade_dims_a_scroll_area_instead_of_removing_it() {
        let open = Rc::new(Cell::new(false));
        super::super::with_window(Model(open.clone()), false, |hwnd| unsafe {
            assert_eq!(seen(), (0xff0000, 0xff0000, false));
            ShowWindow(hwnd, SW_SHOWNA);
            let area = host(|h| h.areas[0].hwnd);
            let scroll = |to: f64| {
                host(|h| {
                    h.ui.scrolls[0].offset = [0., to];
                    h.move_area(0);
                })
            };
            scroll(10.);
            assert!(bars::shown(area, 1).is_some());
            scroll(0.);
            open.set(true);
            host(|h| h.render(hwnd));
            // No thumb floats on the shade, also not after a scroll.
            assert_eq!(bars::shown(area, 1), None);
            let (area_color, button, cut) = seen();
            scroll(10.);
            assert_eq!(bars::shown(area, 1), None);
            scroll(0.);
            for color in [area_color, button] {
                assert!((126..=129).contains(&(color >> 16)), "{color:x}");
                assert_eq!(color & 0xffff, 0, "{color:x}");
            }
            // Only the dialog box is cut out of the area.
            assert!(cut);
            host(|h| {
                let region = &h.areas[0].region;
                assert_eq!(region.len(), 2);
                assert_eq!(region[1].0[0], h.px(60));
            });
            open.set(false);
            host(|h| h.render(hwnd));
            assert_eq!(seen(), (0xff0000, 0xff0000, false));
            scroll(10.);
            assert!(bars::shown(area, 1).is_some());
        });
    }
}
