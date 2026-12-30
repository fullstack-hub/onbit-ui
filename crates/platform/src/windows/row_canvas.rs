//! During a wheel update the row buttons remain real hit targets with
//! native focus, names and notifications. Commit their pixels together.
//! Normal exposure, keyboard and button painting still use WM_DRAWITEM.
use super::*;
use std::{cell::Cell, ops::Range};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetCapture;

// Private to a scroll area. No window DC is held across messages.
pub(super) struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    size: [i32; 2],
    origin: i32,
    extra: i32,
    position: Option<[i32; 2]>,
    scale: f64,
    // Background-only columns across the retained viewport.
    blank: Range<i32>,
    // Intersection for just the strips drawn since gap_top.
    gap_top: i32,
    strip_gap: Range<i32>,
    presented: Cell<bool>,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

// A plain list can have a large, empty band between its text columns.
// Accumulate actual GDI output, including overhangs and ellipses. If a
// column crosses the middle, or its bounds are unknown, copy everything.
unsafe fn include_ink(dc: HDC, middle: i32, gap: &mut Range<i32>) {
    if gap.start >= gap.end {
        return;
    }
    let mut bounds = RECT::default();
    const DCB_SET: u32 = DCB_ACCUMULATE | DCB_RESET;
    if GetBoundsRect(dc, &mut bounds, DCB_RESET) != DCB_SET {
        *gap = 0..0;
    } else if bounds.right <= middle {
        gap.start = gap.start.max(bounds.right);
    } else if bounds.left >= middle {
        gap.end = gap.end.min(bounds.left);
    } else {
        *gap = 0..0;
    }
}

impl Canvas {
    // A new page can reuse the allocation even when none of its pixels
    // survive. Repaint both the buffer and the destination in full.
    pub(super) fn invalidate(&mut self) {
        self.position = None;
        self.repainted();
    }

    #[cfg(test)]
    pub(super) unsafe fn sample(&self, x: i32, y: i32) -> (HBITMAP, u32) {
        (self.bitmap, GetPixel(self.dc, x, self.origin + y))
    }

    pub(super) fn repainted(&self) {
        self.presented.set(false);
    }

    fn strip_bounds(&self, kept: bool) -> Range<i32> {
        if kept {
            self.strip_gap.clone()
        } else {
            0..self.size[0]
        }
    }

    // An earlier selection or long label can fill the entire row. Drop
    // its bounds only after all pixels in that viewport have scrolled out.
    // A direction change can bring retained pixels back towards the centre.
    fn visible_gap(&mut self, top: i32, kept: bool, strips: Range<i32>) -> Range<i32> {
        let [w, h] = self.size;
        if !kept || self.gap_top.abs_diff(top) >= h as u32 {
            self.gap_top = top;
            self.strip_gap = 0..w;
            strips
        } else {
            self.strip_gap = strips.clone();
            self.blank.start.max(strips.start)..self.blank.end.min(strips.end)
        }
    }

    unsafe fn transfer(&mut self, dc: HDC, blank: Range<i32>, damaged: bool) -> bool {
        let [w, h] = self.size;
        // A partially clipped transfer cannot establish the background of
        // the entire viewport. Nor can a previous, independent WM_PAINT.
        let mut clip = RECT::default();
        let full = GetClipBox(dc, &mut clip) == SIMPLEREGION
            && clip.left == 0
            && clip.top == 0
            && clip.right == w
            && clip.bottom == h;
        let left = self.blank.start.max(blank.start);
        let right = self.blank.end.min(blank.end);
        if full && self.presented.get() && right - left > w / 4 && !damaged {
            // Keep one blit for the whole strip. The cached window DC is
            // released immediately afterwards, taking this clip with it.
            ExcludeClipRect(dc, left, 0, right, h);
        }
        self.blank = blank;
        self.presented.set(full);
        BitBlt(dc, 0, 0, w, h, self.dc, 0, self.origin, SRCCOPY) != 0
    }

    // The caller saves and restores the DC around a single paint.
    unsafe fn scroll(&mut self, shift: i32) -> bool {
        let [w, h] = self.size;
        let buffer = self.dc;
        let proposed = self.origin - shift;
        let mut keep = shift != 0 && shift.abs() < h;
        if keep && (0..=self.extra).contains(&proposed) {
            self.origin = proposed;
        } else if keep {
            let origin = if shift < 0 { 0 } else { self.extra };
            keep = BitBlt(
                buffer,
                0,
                origin + shift.max(0),
                w,
                h - shift.abs(),
                buffer,
                0,
                self.origin + (-shift).max(0),
                SRCCOPY,
            ) != 0;
            self.origin = origin;
        }
        SetViewportOrgEx(buffer, 0, self.origin, null_mut());
        if keep {
            let (start, end) = if shift < 0 {
                (h + shift, h)
            } else {
                (0, shift)
            };
            IntersectClipRect(buffer, 0, start, w, end);
        }
        keep
    }

    unsafe fn new(dc: HDC, size: [i32; 2], scale: f64) -> Option<Self> {
        let buffer = CreateCompatibleDC(dc);
        if buffer.is_null() {
            return None;
        }
        // Slide the viewport over retained pixels. Bound extra storage
        // independently of the number of rows and the monitor resolution.
        let extra = size[1].min(1_048_576 / size[0]);
        let bitmap = CreateCompatibleBitmap(dc, size[0], size[1] + extra);
        if bitmap.is_null() {
            DeleteDC(buffer);
            return None;
        }
        let old = SelectObject(buffer, bitmap);
        if old.is_null() {
            DeleteObject(bitmap);
            DeleteDC(buffer);
            return None;
        }
        Some(Self {
            dc: buffer,
            bitmap,
            old,
            size,
            origin: 0,
            extra,
            position: None,
            scale,
            blank: 0..0,
            gap_top: 0,
            strip_gap: 0..size[0],
            presented: Cell::new(false),
        })
    }
}

impl Host {
    // The same physical button slots may now have different contents.
    // Reuse only pixels whose items are identical in document coordinates.
    pub(super) fn same_overlap(&self, index: usize, next: &Ui) -> bool {
        let native = &self.areas[index];
        let Some(canvas) = &native.canvas else {
            return false;
        };
        let a = &self.ui.scrolls[index];
        let b = &next.scrolls[index];
        if a.items.start != 0
            || b.items.start != 0
            || self.ui.theme != next.theme
            || self.ui.dark != next.dark
            || canvas.position != Some(native.position)
            || canvas.scale != self.scale
        {
            return false;
        }
        let y = self.px(a.rect[1]);
        let old = native.position[1];
        let new = self.native_offset(a)[1];
        let top = y + old.max(new);
        let bottom = y + old.min(new) + canvas.size[1];
        let intersects = |item: &&Item| {
            self.px(item.rect[1] + item.rect[3]) + 1 >= top && self.px(item.rect[1]) - 1 < bottom
        };
        top < bottom
            && self.ui.items[a.items.clone()]
                .iter()
                .filter(intersects)
                .eq(next.items[b.items.clone()].iter().filter(intersects))
    }

    // Only the data changes. Other controls, layers, custom shapes and
    // group semantics still require the general reconciliation path.
    pub(super) fn isolated_rows(&self, index: usize, next: &Ui) -> bool {
        let simple = |ui: &Ui| {
            ui.scrolls.len() == 1
                && ui.scrolls[0].items == (0..ui.items.len())
                && ui.descriptions.is_empty()
                && ui.tooltips.is_empty()
                && ui.looks.is_empty()
                && ui.vectors.is_empty()
                && ui.popups.is_empty()
                && ui.disabled.is_empty()
                && ui.blockers.is_empty()
                && ui.shadows.is_empty()
                && ui.segments.is_empty()
                && ui.opacities.is_empty()
        };
        index == 0
            && simple(&self.ui)
            && simple(next)
            && self.ui.theme == next.theme
            && self.ui.dark == next.dark
            && self.ui.scrolls[0].axes == next.scrolls[0].axes
    }

    pub(super) fn only_rows(&self, index: usize, next: &Ui) -> bool {
        self.isolated_rows(index, next)
            && self.children.len()
                == next
                    .items
                    .iter()
                    .filter(|i| matches!(i.kind, Kind::Btn(_)))
                    .count()
            && self
                .children
                .iter()
                .all(|c| native_group(&self.ui, c.index) == native_group(next, c.index))
    }

    // Keep the bar on the same schedule as the rows. The offset is
    // available immediately and the thumb moves after the pixel transfer.
    pub(super) unsafe fn prepare_row_area(&mut self, old: &Ui) {
        self.ui.keep_scroll(old);
        let position = self.native_offset(&self.ui.scrolls[0]);
        self.areas[0].position = position;
        self.areas[0].prepare_thumb(position);
    }

    pub(super) unsafe fn refresh_rows(&mut self, next: Ui) {
        let old = std::mem::replace(&mut self.ui, next);
        self.prepare_row_area(&old);
        let area = self.areas[0].hwnd;
        // Moving a complete virtual page changes which logical children
        // the container exposes. Report one reorder after all names are
        // current. An in-place rename still belongs to its own button.
        let replaced = self
            .children
            .iter()
            .all(|c| old.items[c.index].action != self.ui.items[c.index].action);
        let reorder = replaced
            && windows::Win32::UI::Accessibility::IsWinEventHookInstalled(EVENT_OBJECT_REORDER)
                .as_bool();
        let names = row_names::Batch::new(area, reorder);
        for slot in 0..self.children.len() {
            let (hwnd, i) = (self.children[slot].hwnd, self.children[slot].index);
            if old.items[i].action != self.ui.items[i].action
                && POSTED.with_borrow_mut(|set| set.remove(&(hwnd as usize)))
            {
                self.assign_child_token(hwnd);
            }
            #[cfg(feature = "diagnostics")]
            let _trace = list_measure::span(list_measure::Stage::Rebind);
            let label = control_label(&self.ui, i);
            if label != control_label(&old, i) {
                names.set(hwnd, label);
            }
        }
        if reorder {
            windows::Win32::UI::Accessibility::NotifyWinEvent(
                EVENT_OBJECT_REORDER,
                ComWindow(area),
                OBJID_CLIENT,
                0,
            );
        }
    }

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

    pub(super) fn same_row_area(&self, index: usize, next: &Ui) -> bool {
        let a = &self.ui.scrolls[index];
        next.scrolls.get(index).is_some_and(|b| {
            a.key == b.key
                && a.rect == b.rect
                && a.content == b.content
                && a.axes == b.axes
                && crate::row_reuse::plain(next, index)
        })
    }

    fn row_slot(&self, item: &Item, [dx, dy]: [i32; 2]) -> [i32; 4] {
        let [x, y, w, h] = item.rect.map(|n| self.px(n));
        [x - dx, y - dy, w, h]
    }

    // Overscan changes at a boundary or reversal. Keep each native button
    // whose physical slot still exists, then let rebind fill the new slots
    // from the remaining buttons. Both lists have already passed plain_rows
    // and same_row_area, so no focused or captured child can change action.
    pub(super) fn keep_row_slots(
        &self,
        area: usize,
        next: &Ui,
        taken: &mut [bool],
        reuse: &mut [Option<usize>],
    ) -> Vec<bool> {
        let mut slots = HashMap::with_capacity(self.children.len());
        let previous = self.areas[area].position;
        for child in &self.children {
            let i = child.index;
            taken[i] = false;
            slots.insert(self.row_slot(&self.ui.items[i], previous), i);
        }
        let offset = self.native_offset(&self.ui.scrolls[area]);
        let mut fixed = vec![false; next.items.len()];
        for (i, item) in next.items.iter().enumerate() {
            if matches!(item.kind, Kind::Btn(_)) {
                reuse[i] = slots.remove(&self.row_slot(item, offset));
                if let Some(old) = reuse[i] {
                    taken[old] = true;
                    fixed[i] = true;
                }
            }
        }
        fixed
    }

    pub(super) fn same_row_slots(&self, index: usize, next: &Ui) -> bool {
        let a = &self.ui.scrolls[index];
        if a.items != next.scrolls[index].items {
            return false;
        }
        let offset = self.native_offset(a);
        let previous = self.areas[index].position;
        a.items.clone().all(|i| {
            let was = matches!(self.ui.items[i].kind, Kind::Btn(_));
            let now = matches!(next.items[i].kind, Kind::Btn(_));
            if !was || !now {
                return was == now;
            }
            self.row_slot(&self.ui.items[i], previous) == self.row_slot(&next.items[i], offset)
        })
    }

    // Only for a plain list on a rectangular canvas. The list has
    // non-overlapping rows. Keep the original drawing order inside each.
    pub(super) unsafe fn paint_columns(
        &self,
        dc: HDC,
        index: usize,
        [left, top]: [i32; 2],
        gap: &mut Range<i32>,
    ) -> bool {
        let mut clip = RECT::default();
        if self.scale < 1.0 || GetClipBox(dc, &mut clip) != SIMPLEREGION {
            return false;
        }
        let indices = self.ui.scrolls[index].items.clone();
        let items = &self.ui.items[indices.clone()];
        let Some((first, width)) = crate::row_reuse::text_columns(&self.ui, index) else {
            return false;
        };
        // Filled boxes extend one physical pixel past the logical edge.
        let above = items
            .chunks_exact(width)
            .take_while(|row| {
                let [_, y, _, h] = row[0].rect;
                self.px(y + h) - top < clip.top
            })
            .count();
        let below = items
            .rchunks_exact(width)
            .take_while(|row| self.px(row[0].rect[1]) - top >= clip.bottom)
            .count();
        let start = above * width;
        let end = items.len() - below * width;
        if start >= end {
            return true;
        }
        let visible = indices.start + start..indices.start + end;
        let middle = clip.right / 2;
        let record = gap.start < gap.end && SetBoundsRect(dc, null(), DCB_RESET | DCB_ENABLE) != 0;
        if !record {
            *gap = 0..0;
        }
        if !record && visible.len() / width < 3 {
            self.paint_items(dc, visible, [left, top]);
            return true;
        }
        if first > 1 {
            self.paint_items(
                dc,
                visible.filter(|&i| !matches!(self.ui.items[i].kind, Kind::Text(_))),
                [left, top],
            );
        }
        if first > 1 && record {
            include_ink(dc, middle, gap);
        }
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Items);
        let items = &items[start..end];
        // Text columns use one built-in face and color across all rows.
        // Complex scripts and truncation use the same fallback as usual.
        for col in first..width {
            let Kind::Text(style) = items[col].kind else {
                unreachable!()
            };
            let font = self.font(style);
            let old = SelectObject(dc, font);
            SetTextColor(dc, rgb(style.rgb()));
            for item in items[col..].iter().step_by(width) {
                let [x, y, w, h] = item.rect;
                let rect = RECT {
                    left: self.px(x) - left,
                    top: self.px(y) - top,
                    right: self.px(x + w) - left,
                    bottom: self.px(y + h) - top,
                };
                if rect.top < clip.bottom
                    && rect.bottom > clip.top
                    && rect.left < clip.right
                    && rect.right > clip.left
                {
                    #[cfg(feature = "diagnostics")]
                    let _label = list_measure::span(list_measure::Stage::Text);
                    self.draw_plain_text(dc, item, font, style, rect, true);
                }
            }
            SelectObject(dc, old);
            if record {
                include_ink(dc, middle, gap);
            }
        }
        if record {
            SetBoundsRect(dc, null(), DCB_DISABLE | DCB_RESET);
        }
        true
    }

    pub(super) unsafe fn blit_rows(&mut self, index: usize) -> bool {
        #[cfg(feature = "diagnostics")]
        let _trace = list_measure::span(list_measure::Stage::Canvas);
        #[cfg(feature = "diagnostics")]
        list_measure::mark("draw_start");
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
        let position = self.areas[index].position;
        let mut cached = self.areas[index].canvas.take().filter(|c| {
            c.size == [w, h]
                && c.scale == self.scale
                && c.position.is_none_or(|p| p[0] == position[0])
        });
        let shift = cached
            .as_ref()
            .and_then(|c| c.position)
            .map_or(0, |p| p[1] - position[1]);
        if cached.is_none() {
            cached = Canvas::new(dc, [w, h], self.scale);
        }
        let mut ok = false;
        if let Some(mut canvas) = cached {
            let buffer = canvas.dc;
            let saved_dc = SaveDC(buffer);
            if saved_dc != 0 {
                #[cfg(feature = "diagnostics")]
                let moving = list_measure::span(list_measure::Stage::ScrollBuffer);
                let kept = canvas.scroll(shift);
                #[cfg(feature = "diagnostics")]
                drop(moving);
                let area = &self.ui.scrolls[index];
                let mut blank = if area.items.start != 0 {
                    0..0
                } else {
                    canvas.strip_bounds(kept)
                };
                self.draw_region(buffer, index, rect, Some(&mut blank));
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
                    if !covered
                        && PtVisible(dc, (x + c / 2).clamp(0, w - 1), (y + d / 2).clamp(0, h - 1))
                            != 0
                    {
                        covered = true;
                    }
                    // Plain unpressed rows have no fill. The selected row
                    // needs the normal themed background and its decorations.
                    if let Kind::Btn(Button::ActiveRow) = self.ui.items[i].kind {
                        blank = 0..0;
                        let saved = SaveDC(buffer);
                        SetViewportOrgEx(buffer, x, y + canvas.origin, null_mut());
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
                if RestoreDC(buffer, saved_dc) != 0 {
                    #[cfg(feature = "diagnostics")]
                    list_measure::mark("blit_start");
                    #[cfg(feature = "diagnostics")]
                    let _commit = list_measure::span(list_measure::Stage::Commit);
                    let damaged = GetUpdateRect(hwnd, null_mut(), 0) != 0;
                    let blank = canvas.visible_gap(position[1], kept, blank);
                    ok = covered && canvas.transfer(dc, blank, damaged);
                    if ok {
                        canvas.position = Some(position);
                        self.areas[index].canvas = Some(canvas);
                    }
                }
            }
        }
        ReleaseDC(hwnd, dc);
        #[cfg(feature = "diagnostics")]
        if ok {
            list_measure::mark("paint_return");
        }
        ok && RedrawWindow(
            hwnd,
            null(),
            null_mut(),
            RDW_VALIDATE | RDW_NOERASE | RDW_ALLCHILDREN,
        ) != 0
    }
}

#[test]
fn scroll_strip_preserves_every_pixel_across_wrap_and_reversal() {
    unsafe {
        let screen = GetDC(null_mut());
        let mut canvas = Canvas::new(screen, [3, 12], 1.).unwrap();
        ReleaseDC(null_mut(), screen);
        let mut top = 100;
        for step in [0, 1, 1, 6, 6, 6, 2, -6, -6, -1, -6, 12, 100, -1, -11, 1] {
            top += step;
            let old = SaveDC(canvas.dc);
            canvas.scroll(-step);
            for y in 0..12 {
                if PtVisible(canvas.dc, 1, y) != 0 {
                    SetPixelV(canvas.dc, 1, y, (top + y) as u32);
                }
            }
            RestoreDC(canvas.dc, old);
            for y in 0..12 {
                assert_eq!(GetPixel(canvas.dc, 1, canvas.origin + y), (top + y) as u32);
            }
        }
    }
}

#[test]
fn retained_ink_expires_only_after_a_full_viewport_of_displacement() {
    unsafe {
        let screen = GetDC(null_mut());
        let mut src = Canvas::new(screen, [40, 8], 1.).unwrap();
        let dst = Canvas::new(screen, [40, 8], 1.).unwrap();
        ReleaseDC(null_mut(), screen);
        let dc = dst.dc;
        IntersectClipRect(dc, 0, 0, 40, 8);
        let mut last = 10;
        // A selected row at 14 must survive a reversal. Row 25 has
        // a wide label. A jump to a new page must forget both.
        for top in [
            10, 13, 11, 14, 12, 15, 17, 18, 19, 24, 26, 27, 34, 35, 11, 3, 2,
        ] {
            let saved = SaveDC(src.dc);
            let kept = src.scroll(last - top);
            let mut gap = src.strip_bounds(kept);
            for y in 0..8 {
                if PtVisible(src.dc, 0, y) != 0 {
                    let width = match top + y {
                        14 => 40,
                        25 => 19,
                        _ => 5,
                    };
                    PatBlt(src.dc, 0, y, 40, 1, WHITENESS);
                    PatBlt(src.dc, 0, y, width, 1, BLACKNESS);
                    gap.start = gap.start.max(width);
                }
            }
            RestoreDC(src.dc, saved);
            let gap = src.visible_gap(top, kept, gap);
            if (top..top + 8).contains(&14) {
                assert!(gap.is_empty());
            }
            let saved = SaveDC(dc);
            assert!(src.transfer(dc, gap, false));
            if top == 19 || top == 35 || top == 2 {
                assert_eq!(
                    PtVisible(dc, if top == 19 { 28 } else { 8 }, 0),
                    0,
                    "top {top}"
                );
            }
            RestoreDC(dc, saved);
            for y in 0..8 {
                for x in 0..40 {
                    assert_eq!(
                        GetPixel(dc, x, y),
                        GetPixel(src.dc, x, src.origin + y),
                        "top {top}, ({x},{y})"
                    );
                }
            }
            last = top;
        }
    }
}

#[test]
fn transfers_only_skip_background_present_before_and_after_the_scroll() {
    unsafe {
        let screen = GetDC(null_mut());
        let mut src = Canvas::new(screen, [40, 8], 1.).unwrap();
        let dest = Canvas::new(screen, [40, 8], 1.).unwrap();
        ReleaseDC(null_mut(), screen);
        let dc = dest.dc;
        // A canvas also reserves storage below the client viewport.
        IntersectClipRect(dc, 0, 0, 40, 8);
        let copy = |src: &mut Canvas, blank: Range<i32>, damaged: bool, excluded: Range<i32>| {
            let saved = SaveDC(dc);
            assert!(src.transfer(dc, blank, damaged));
            for x in 0..40 {
                assert_eq!(PtVisible(dc, x, 2) == 0, excluded.contains(&x), "x={x}");
            }
            RestoreDC(dc, saved);
        };
        PatBlt(src.dc, 0, 0, 40, 8, WHITENESS);
        PatBlt(src.dc, 0, 0, 6, 8, BLACKNESS);
        copy(&mut src, 6..34, false, 0..0);
        // The old text shrinks and the new text on the right grows.
        PatBlt(src.dc, 0, 0, 40, 8, WHITENESS);
        PatBlt(src.dc, 28, 0, 12, 8, BLACKNESS);
        copy(&mut src, 0..28, false, 6..28);
        for x in 0..40 {
            assert_eq!(GetPixel(dc, x, 2), GetPixel(src.dc, x, 2));
        }
        src.repainted();
        copy(&mut src, 0..28, false, 0..0);
        copy(&mut src, 0..28, true, 0..0);
        // A selection fills the entire row.
        PatBlt(src.dc, 0, 2, 40, 1, BLACKNESS);
        copy(&mut src, 0..0, false, 0..0);
        assert_eq!(GetPixel(dc, 10, 2), 0);
        PatBlt(src.dc, 0, 0, 40, 8, WHITENESS);
        copy(&mut src, 0..28, false, 0..0);
        assert_eq!(GetPixel(dc, 10, 2), 0xffffff);
        // A clip that uncovers new pixels must not reuse a partial copy.
        let saved = SaveDC(dc);
        IntersectClipRect(dc, 0, 0, 14, 8);
        assert!(src.transfer(dc, 0..28, false));
        RestoreDC(dc, saved);
        copy(&mut src, 0..28, false, 0..0);
    }
}
