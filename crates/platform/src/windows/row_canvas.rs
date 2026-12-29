//! During a wheel update the row buttons remain real hit targets with
//! native focus, names and notifications. Commit their pixels together.
//! Normal exposure, keyboard and button painting still use WM_DRAWITEM.
use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture;

impl Host {
    pub(super) unsafe fn plain_rows(&self, index: usize) -> bool {
        let area = &self.ui.scrolls[index];
        let native = &self.areas[index];
        let focus = GetFocus();
        GetCapture().is_null()
            && native.region.is_empty()
            && (focus.is_null() || GetParent(focus) != native.hwnd)
            && crate::row_reuse::plain(&self.ui, index)
            && crate::scroll::flat_backdrop(&self.ui, index)
            && looks::over_area(&self.ui, index).next().is_none()
            && self
                .children
                .iter()
                .filter(|c| area.items.contains(&c.index))
                .all(|c| c.region.is_empty())
    }

    pub(super) fn aligned_rows(&self, index: usize) -> bool {
        let area = &self.ui.scrolls[index];
        let [dx, dy] = self.native_offset(area);
        let [x, y] = self.areas[index].position;
        let mut tops = area
            .items
            .clone()
            .filter(|&i| matches!(self.ui.items[i].kind, Kind::Btn(_)))
            .map(|i| self.px(self.ui.items[i].rect[1]));
        let Some((first, second)) = tops.next().zip(tops.next()) else {
            return false;
        };
        let stride = second - first;
        x == dx && dy != y && stride > 0 && (dy - y) % stride == 0
    }

    pub(super) fn same_row_slots(&self, index: usize, next: &Ui) -> bool {
        let a = &self.ui.scrolls[index];
        let Some(b) = next.scrolls.get(index) else {
            return false;
        };
        if a.key != b.key
            || a.rect != b.rect
            || a.content != b.content
            || a.items != b.items
            || !crate::row_reuse::plain(next, index)
        {
            return false;
        }
        let [dx, dy] = self.native_offset(a);
        let [ox, oy] = self.areas[index].position;
        a.items.clone().all(|i| {
            let was = matches!(self.ui.items[i].kind, Kind::Btn(_));
            let now = matches!(next.items[i].kind, Kind::Btn(_));
            if !was || !now {
                return was == now;
            }
            let [x, y, w, h] = self.ui.items[i].rect.map(|n| self.px(n));
            let [u, v, r, s] = next.items[i].rect.map(|n| self.px(n));
            [x - ox, y - oy, w, h] == [u - dx, v - dy, r, s]
        })
    }

    pub(super) unsafe fn blit_rows(&self, index: usize) -> bool {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Canvas);
        let hwnd = self.areas[index].hwnd;
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 {
            return false;
        }
        // The area normally clips its child windows. Request a temporary
        // client DC without that clip, still respecting siblings and ancestors.
        let dc = GetDCEx(hwnd, null_mut(), DCX_CACHE | DCX_CLIPSIBLINGS);
        if dc.is_null() {
            return false;
        }
        let (w, h) = (rect.right, rect.bottom);
        let buffer = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, w, h);
        let mut ok = false;
        if !bitmap.is_null() && !buffer.is_null() {
            let old = SelectObject(buffer, bitmap);
            if !old.is_null() {
                self.draw_area(buffer, index, rect);
                let area = &self.ui.scrolls[index];
                let mut covered = false;
                for child in &self.children {
                    let i = child.index;
                    if !area.items.contains(&i) {
                        continue;
                    }
                    let [x, y, c, d] = self.placed(&self.ui, i);
                    if y >= h || y + d <= 0 {
                        continue;
                    }
                    if PtVisible(dc, (x + c / 2).clamp(0, w - 1), (y + d / 2).clamp(0, h - 1)) != 0
                    {
                        covered = true;
                    }
                    // Plain unpressed rows have no fill. The selected row
                    // needs the normal themed background and its decorations.
                    if let Kind::Btn(Button::ActiveRow) = self.ui.items[i].kind {
                        let saved = SaveDC(buffer);
                        SetViewportOrgEx(buffer, x, y, null_mut());
                        IntersectClipRect(buffer, 0, 0, c, d);
                        let draw = DRAWITEMSTRUCT {
                            hwndItem: child.hwnd,
                            rcItem: RECT {
                                left: 0,
                                top: 0,
                                right: c,
                                bottom: d,
                            },
                            ..Default::default()
                        };
                        self.compose_button(buffer, &draw, i, Button::ActiveRow);
                        RestoreDC(buffer, saved);
                    }
                }
                ok = covered && BitBlt(dc, 0, 0, w, h, buffer, 0, 0, SRCCOPY) != 0;
                SelectObject(buffer, old);
            }
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !buffer.is_null() {
            DeleteDC(buffer);
        }
        ReleaseDC(hwnd, dc);
        ok && RedrawWindow(
            hwnd,
            null(),
            null_mut(),
            RDW_VALIDATE | RDW_NOERASE | RDW_ALLCHILDREN,
        ) != 0
    }
}
