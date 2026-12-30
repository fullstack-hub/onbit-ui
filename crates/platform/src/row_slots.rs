//! Complete rows leaving a native scroll area can supply the next rows.
use onbit_core::{Button, Gesture, Kind, ScrollArea, Ui};

// Recycle a whole off-screen row only after exact and keyed matches have
// claimed their views. A regular row has an empty button and a fixed number
// of native labels or stock symbols. Mixed rows keep the normal diff.
pub(crate) fn template<'a>(ui: &'a Ui, area: &ScrollArea) -> Option<(&'a [String], usize)> {
    let keys = ui.gestures[area.gestures.clone()]
        .iter()
        .find_map(|g| match g {
            Gesture::Rows { key, rows, .. } if key == &area.key => Some(rows.as_slice()),
            _ => None,
        })?;
    if keys.is_empty() || !area.items.len().is_multiple_of(keys.len()) {
        return None;
    }
    let width = area.items.len() / keys.len();
    if width == 0 {
        return None;
    }
    for (n, i) in area.items.clone().enumerate() {
        let item = &ui.items[i];
        if ui.looks.contains_key(&i)
            || ui.shadows.contains_key(&i)
            || ui.blockers.contains(&i)
            || ui.item_opacity(i) != 1.
        {
            return None;
        }
        if n.is_multiple_of(width) {
            if !matches!(item.kind, Kind::Btn(Button::Row | Button::ActiveRow))
                || item.action != keys[n / width]
                || !item.text.is_empty()
                || !ui.is_enabled(i)
                || ui.is_segment(i)
                || ui.picker_part(i).is_some()
            {
                return None;
            }
        } else if !item.action.is_empty()
            || !match &item.kind {
                Kind::Text(s) => {
                    item.syntax.is_none()
                        && s.custom_font().is_none()
                        && !item.text.contains(['\r', '\n'])
                }
                Kind::Icon(name, _) => ui.vector_icon(name).is_none(),
                _ => false,
            }
        {
            return None;
        }
    }
    Some((keys, width))
}

// Only group self-contained rows. A decoration that extends past its
// button must keep its original stacking order across neighboring rows.
fn group_width(ui: &Ui, area: &ScrollArea) -> Option<usize> {
    if !ui.slides.is_empty() {
        return None;
    }
    let (_, width) = template(ui, area)?;
    if width < 3 {
        return None;
    }
    for row in ui.items[area.items.clone()].chunks_exact(width) {
        let [x, y, w, h] = row[0].rect;
        if w <= 0
            || h <= 0
            || w > area.rect[2]
            || h > area.rect[3]
            || !row[1..].iter().all(|item| {
                let [a, b, c, d] = item.rect;
                a >= x
                    && b >= y
                    && a.saturating_add(c) <= x.saturating_add(w)
                    && b.saturating_add(d) <= y.saturating_add(h)
            })
        {
            return None;
        }
    }
    Some(width)
}

// The button, labels and icons all use local coordinates. Only the
// row's backing view moves when a complete row is recycled.
pub(crate) struct Layout<'a> {
    pub(crate) ui: &'a Ui,
    pub(crate) widths: Vec<Option<usize>>,
}

impl<'a> Layout<'a> {
    pub(crate) fn new(ui: &'a Ui) -> Self {
        Self {
            ui,
            widths: ui
                .scrolls
                .iter()
                .map(|area| group_width(ui, area))
                .collect(),
        }
    }

    /// A continuous shift can reuse entire rows without hashing each child.
    /// Only accept a complete permutation. Let the normal planner handle
    /// insertions, focus changes, different parent lists and mixed layouts.
    pub(crate) fn shifted(
        &self,
        old: &Layout<'_>,
        pinned: impl Fn(usize) -> bool,
    ) -> Option<Vec<Option<usize>>> {
        let ([area], [prior]) = (&self.ui.scrolls[..], &old.ui.scrolls[..]) else {
            return None;
        };
        let width = self.widths[0]?;
        let (ui, was) = (self.ui, old.ui);
        if old.widths[0] != Some(width)
            || area.key != prior.key
            || area.rect != prior.rect
            || area.items != prior.items
            || ui.items.len() != was.items.len()
        {
            return None;
        }
        let rows = area.items.clone();
        let a = &ui.items[rows.clone()];
        let b = &was.items[rows.clone()];
        let n = a.len() / width;
        let down = a[0].rect[1] > b[0].rect[1];
        let (ahead, behind) = if down { (a, b) } else { (b, a) };
        let count = behind
            .chunks_exact(width)
            .position(|r| r[0].rect == ahead[0].rect)?;
        if count == 0 {
            return None;
        }
        // Surrounding controls may stay where they are, but none may have
        // changed its native class, action, geometry or accessible identity.
        if !ui.placeholders.is_empty()
            || !was.placeholders.is_empty()
            || ui.segments != was.segments
            || !ui.looks.keys().eq(was.looks.keys())
            || !(0..rows.start).chain(rows.end..ui.items.len()).all(|i| {
                ui.items[i] == was.items[i]
                    && (!matches!(ui.items[i].kind, Kind::Btn(_))
                        || ui.accessible_name(i) == was.accessible_name(i))
            })
        {
            return None;
        }
        // Strictly ordered, disjoint rows mean no partial decoration can
        // match a neighbor at the same content position.
        for list in [a, b] {
            let mut bottom = i32::MIN;
            for row in list.chunks_exact(width) {
                let [_, y, _, h] = row[0].rect;
                if y < bottom {
                    return None;
                }
                bottom = y.checked_add(h)?;
            }
        }
        let left = if down { count } else { n - count };
        for r in 0..n {
            let i = rows.start + r * width;
            let j = rows.start + ((r + left) % n) * width;
            let current = &ui.items[i..i + width];
            let previous = &was.items[j..j + width];
            if (down && r < n - count) || (!down && r >= count) {
                if current != previous || ui.accessible_name(i) != was.accessible_name(j) {
                    return None;
                }
            } else if a
                .chunks_exact(width)
                .any(|row| row[0].action == previous[0].action)
                || b.chunks_exact(width)
                    .any(|row| row[0].action == current[0].action)
                || !compatible(current, previous)
                || pinned(j)
            {
                return None;
            }
        }
        let mut slots: Vec<_> = (0..ui.items.len()).map(Some).collect();
        slots[rows].rotate_left(left * width);
        Some(slots)
    }

    pub(crate) fn place(&self, i: usize) -> (Option<&'a str>, [i32; 4]) {
        let [x, y, w, h] = self.ui.items[i].rect;
        let Some(index) = self.ui.scroll_of(i) else {
            return (None, [x, y, w, h]);
        };
        let area = &self.ui.scrolls[index];
        if let Some(width) = self.widths[index] {
            let offset = (i - area.items.start) % width;
            let origin = self.ui.items[i - offset].rect;
            return (
                Some(&area.key),
                [
                    x.saturating_sub(origin[0]),
                    y.saturating_sub(origin[1]),
                    w,
                    h,
                ],
            );
        }
        (Some(&area.key), area.relative([x, y, w, h]))
    }
}

fn compatible(a: &[onbit_core::Item], b: &[onbit_core::Item]) -> bool {
    a[1..]
        .iter()
        .zip(&b[1..])
        .all(|(a, b)| a.kind == b.kind && a.centered == b.centered && a.rect[2..] == b.rect[2..])
}

pub(crate) fn recycle(
    ui: &Ui,
    old: &Ui,
    slots: &mut [Option<usize>],
    pinned: impl Fn(usize) -> bool,
) {
    for area in &ui.scrolls {
        if slots[area.items.clone()].iter().all(Option::is_some) {
            continue;
        }
        let Some((keys, width)) = template(ui, area) else {
            continue;
        };
        let Some(prior) = old.scrolls.iter().find(|a| a.key == area.key) else {
            continue;
        };
        let Some((previous, w)) = template(old, prior) else {
            continue;
        };
        if w != width {
            continue;
        }
        let mut taken = vec![false; prior.items.len()];
        for &j in slots.iter().flatten() {
            if prior.items.contains(&j) {
                taken[j - prior.items.start] = true;
            }
        }
        let mut spare = Vec::new();
        for (n, key) in previous.iter().enumerate() {
            let j = prior.items.start + n * width;
            if taken[n * width..(n + 1) * width].contains(&true) || keys.contains(key) {
                continue;
            }
            if !pinned(j) {
                spare.push(j);
            }
        }
        if spare.is_empty() {
            continue;
        }
        // The common uniform template takes rows in order in constant time.
        spare.reverse();
        for (n, key) in keys.iter().enumerate() {
            let i = area.items.start + n * width;
            let row = &mut slots[i..i + width];
            if row.iter().any(Option::is_some) || previous.contains(key) {
                continue;
            }
            let Some(p) = spare
                .iter()
                .rposition(|&j| compatible(&ui.items[i..i + width], &old.items[j..j + width]))
            else {
                continue;
            };
            let j = spare.swap_remove(p);
            for (k, slot) in row.iter_mut().enumerate() {
                *slot = Some(j + k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{RowList, ScrollPosition, Style};

    fn list(at: usize) -> Ui {
        let mut list = RowList::new("files");
        list.set_uniform_rows(10_000, 48);
        list.scrolled(
            "files",
            ScrollPosition {
                offset: [0., (at * 48) as f64],
                viewport: [640, 576],
                content: [640, 480000],
            },
        );
        let mut ui = Ui::default();
        ui.text([0, 0, 640, 28], "Header", Style::Heading);
        list.show(&mut ui, [0, 28, 640, 576], |ui, [x, y, _, _], row| {
            ui.text([x, y, 220, 22], row.key, Style::Body);
            ui.text([x, y + 22, 220, 20], "Document", Style::Muted);
            format!("File {}", row.key)
        });
        ui.button(
            [0, 608, 100, 28],
            "Open",
            onbit_core::Action::none().id("open"),
            Button::Normal,
        );
        ui
    }

    #[test]
    fn full_row_shift_matches_general_recycling_in_both_directions() {
        let old = list(200);
        let layout = Layout::new(&old);
        for delta in 1..old.scrolls[0].items.len() / 3 {
            for start in [200 - delta, 200 + delta] {
                let ui = list(start);
                let slots = Layout::new(&ui).shifted(&layout, |_| false).unwrap();
                let mut expected = ui.reuse_from(&old);
                recycle(&ui, &old, &mut expected, |_| false);
                assert_eq!(slots, expected);
                assert_eq!(slots[0], Some(0));
                assert_eq!(slots.last(), Some(&Some(old.items.len() - 1)));
            }
        }
    }

    #[test]
    fn guarded_rows_and_changed_neighbors_take_the_general_path() {
        let old = list(200);
        let layout = Layout::new(&old);
        let ui = list(206);
        let fails = |ui: &Ui| Layout::new(ui).shifted(&layout, |_| false).is_none();
        assert!(Layout::new(&ui).shifted(&layout, |i| i == 1).is_none());
        assert!(
            Layout::new(&ui)
                .shifted(&layout, |i| i == 1 + 3 * 8)
                .is_some()
        );
        assert!(fails(&old));
        assert!(fails(&list(300)));
        let mut changed = ui.clone();
        changed.items[0].text.push('!');
        assert!(fails(&changed));
        let mut changed = ui.clone();
        changed.scrolls[0].key.push('2');
        assert!(fails(&changed));
        let mut changed = ui.clone();
        changed.items[2].text.push('!');
        assert!(fails(&changed));
        let mut changed = ui.clone();
        changed.action_labels[0].1.push('!');
        assert!(fails(&changed));
        let mut changed = ui.clone();
        let last = changed.scrolls[0].items.end - 1;
        changed.items[last].kind = Kind::Text(Style::Title);
        assert!(fails(&changed));
    }
}
