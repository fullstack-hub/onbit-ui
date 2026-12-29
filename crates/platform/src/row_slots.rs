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
            let Some(p) = spare.iter().rposition(|&j| {
                (1..width).all(|k| {
                    let a = &ui.items[i + k];
                    let b = &old.items[j + k];
                    a.kind == b.kind && a.centered == b.centered && a.rect[2..] == b.rect[2..]
                })
            }) else {
                continue;
            };
            let j = spare.swap_remove(p);
            for (k, slot) in row.iter_mut().enumerate() {
                *slot = Some(j + k);
            }
        }
    }
}
