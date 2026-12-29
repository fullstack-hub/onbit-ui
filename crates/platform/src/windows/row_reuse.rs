//! Rebind leftover native row buttons only after preserving every keyed match.
use onbit_core::{Button, Gesture, Kind, Ui};
use std::collections::HashMap;

fn list(ui: &Ui, i: usize) -> Option<&str> {
    let item = &ui.items[i];
    if !matches!(item.kind, Kind::Btn(Button::Row | Button::ActiveRow)) {
        return None;
    }
    let area = &ui.scrolls[ui.scroll_of(i)?];
    ui.gestures[area.gestures.clone()]
        .iter()
        .find_map(|g| match g {
            Gesture::Rows { key, rows, .. } if key == &area.key && rows.contains(&item.action) => {
                Some(key.as_str())
            }
            _ => None,
        })
}

/// Only plain, non-overlapping rows can share the area canvas. An editor,
/// another interactive child or a custom appearance keeps normal painting.
pub(crate) fn plain(ui: &Ui, index: usize) -> bool {
    let area = &ui.scrolls[index];
    // RowList emits its action keys in button order. Confirm membership
    // in one pass, keeping the general check for mixed or reordered lists.
    let mut keys = ui.gestures[area.gestures.clone()]
        .iter()
        .find_map(|g| match g {
            Gesture::Rows { key, rows, .. } if key == &area.key => Some(rows.iter()),
            _ => None,
        });
    let mut row = None;
    for i in area.items.clone() {
        let item = &ui.items[i];
        if ui.shadows.contains_key(&i) || ui.item_opacity(i) != 1. {
            return false;
        }
        match item.kind {
            Kind::Btn(Button::Row | Button::ActiveRow)
                if item.text.is_empty()
                    && (keys.as_mut().and_then(|keys| keys.next()) == Some(&item.action)
                        || list(ui, i).is_some())
                    && ui.painted(i).is_none()
                    && ui.is_enabled(i) =>
            {
                if row.is_some_and(|[_, y, _, h]: [i32; 4]| y + h >= item.rect[1]) {
                    return false;
                }
                row = Some(item.rect);
            }
            Kind::Text(_) | Kind::Icon(..) | Kind::Box(_, 0) => {
                let Some([x, y, w, h]) = row else {
                    return false;
                };
                let [a, b, c, d] = item.rect;
                if a < x || b < y || a + c > x + w || b + d > y + h {
                    return false;
                }
            }
            _ => return false,
        }
    }
    row.is_some()
}

pub(crate) fn pixels(delta: f64, remainder: &mut f64) -> f64 {
    let exact = delta + *remainder;
    let whole = exact.round();
    *remainder = exact - whole;
    whole
}

pub(crate) fn rebind(
    old: &Ui,
    next: &Ui,
    candidates: impl Iterator<Item = usize>,
    taken: &mut [bool],
    reuse: &mut [Option<usize>],
) {
    let mut pools = HashMap::<_, Vec<usize>>::new();
    for i in candidates {
        if !taken[i]
            && let Some(key) = list(old, i)
        {
            pools.entry(key).or_default().push(i);
        }
    }
    if pools.is_empty() {
        return;
    }
    for (i, slot) in reuse.iter_mut().enumerate() {
        if slot.is_none()
            && let Some(key) = list(next, i)
            && let Some(previous) = pools.get_mut(key).and_then(Vec::pop)
        {
            taken[previous] = true;
            *slot = Some(previous);
        }
    }
}

// A plain row contains its decorations. Different rows are disjoint, so
// we can finish a whole column before starting the next one. Keep the order
// within each row, including any overlap among its labels.
pub(crate) fn text_columns(ui: &Ui, index: usize) -> Option<(usize, usize)> {
    let items = &ui.items[ui.scrolls[index].items.clone()];
    if !matches!(items.first()?.kind, Kind::Btn(_)) {
        return None;
    }
    let width = items
        .iter()
        .skip(1)
        .position(|it| matches!(it.kind, Kind::Btn(_)))?
        + 1;
    let first = items[..width]
        .iter()
        .position(|it| matches!(it.kind, Kind::Text(_)))?;
    if !items.len().is_multiple_of(width) {
        return None;
    }
    for row in items.chunks_exact(width) {
        if !matches!(row[0].kind, Kind::Btn(_))
            || !row[1..first]
                .iter()
                .all(|it| matches!(it.kind, Kind::Box(..) | Kind::Icon(..)))
            || !row[first..]
                .iter()
                .zip(&items[first..width])
                .all(|(it, sample)| {
                    matches!(it.kind,Kind::Text(style) if style.custom_font().is_none())
                        && it.syntax.is_none()
                        && it.kind == sample.kind
                })
        {
            return None;
        }
    }
    Some((first, width))
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::RowList;

    fn rows(key: &str, start: usize) -> Ui {
        let mut list = RowList::new(key);
        list.set_rows((start..start + 10).map(|i| (i.to_string(), 48)));
        list.select([start.to_string().as_str()]);
        let mut ui = Ui::default();
        list.show(&mut ui, [0, 0, 400, 480], |_, _, row| row.key.to_owned());
        ui
    }

    #[test]
    fn text_columns_require_matching_trailing_labels() {
        use onbit_core::{Font, Icon, Style};
        let mut list = RowList::new("files");
        list.set_uniform_rows(16, 48);
        let mut ui = Ui::default();
        list.show(&mut ui, [0, 0, 400, 192], |ui, [x, y, ..], row| {
            ui.icon([x + 4, y + 8, 16, 16], Icon::Folder, Style::Accent);
            ui.text(
                [x + 24, y + 2, 190, 22],
                format!("File {}", row.index),
                Style::Body,
            );
            ui.text([x + 24, y + 24, 190, 18], "설명", Style::Muted);
            row.key.to_owned()
        });
        assert!(plain(&ui, 0));
        assert_eq!(text_columns(&ui, 0), Some((2, 4)));
        let mut different = ui.clone();
        different.items[6].kind = Kind::Text(Style::Accent);
        assert_eq!(text_columns(&different, 0), None);
        let mut custom = ui.clone();
        for label in custom.items[2..].iter_mut().step_by(4) {
            label.kind = Kind::Text(Style::Custom(Font::new(13.)));
        }
        assert_eq!(text_columns(&custom, 0), None);
        for row in ui.items.as_chunks_mut::<4>().0 {
            row.swap(1, 2);
        }
        assert_eq!(text_columns(&ui, 0), None);
        assert_eq!(text_columns(&rows("plain", 0), 0), None);
    }

    #[test]
    fn plain_rows_exclude_embedded_fields_and_custom_buttons() {
        let mut ui = rows("files", 0);
        assert!(plain(&ui, 0));
        ui.items[4].kind = Kind::Field(false);
        assert!(!plain(&ui, 0));
        ui.items[4].kind = Kind::Btn(Button::Normal);
        assert!(!plain(&ui, 0));
    }

    #[test]
    fn an_unlisted_button_is_not_a_row_even_in_the_expected_slot() {
        let mut ui = rows("files", 0);
        ui.items[4].action = "other".into();
        assert!(!plain(&ui, 0));
    }

    #[test]
    fn wheel_fraction_survives_both_directions() {
        let mut rem = 0.;
        for sign in [1., -1.] {
            for units in [58, 57, 58, 57, 58] {
                let delta = sign * f64::from(units) * 100. / 120.;
                assert_eq!(pixels(delta, &mut rem), sign * 48.);
            }
        }
        assert!(rem.abs() < 1e-10);
        assert_eq!(pixels(0.4, &mut rem), 0.);
        assert_eq!(pixels(0.4, &mut rem), 1.);
    }

    #[test]
    fn recycles_only_retired_rows_of_the_same_list() {
        let old = rows("files", 0);
        let next = rows("files", 6);
        let mut taken = vec![false; 10];
        let mut reuse = vec![None; 10];
        for i in 0..4 {
            taken[i + 6] = true;
            reuse[i] = Some(i + 6);
        }
        // The first two handles are reserved for keyboard focus and capture.
        rebind(&old, &next, 2..10, &mut taken, &mut reuse);
        assert_eq!(&reuse[..4], &[Some(6), Some(7), Some(8), Some(9)]);
        assert_eq!(reuse.iter().flatten().count(), 8);
        assert_eq!(
            taken,
            [false, false, true, true, true, true, true, true, true, true]
        );
        let mut other = vec![None; 10];
        rebind(&old, &rows("devices", 10), 0..10, &mut taken, &mut other);
        assert!(other.iter().all(Option::is_none));
    }

    #[test]
    fn a_full_window_can_change_without_new_buttons() {
        let mut old = rows("files", 0);
        for start in [10, 20, 50, 0] {
            let next = rows("files", start);
            let mut taken = vec![false; 10];
            let mut reuse = vec![None; 10];
            rebind(&old, &next, 0..10, &mut taken, &mut reuse);
            assert!(reuse.iter().all(Option::is_some));
            assert!(taken.into_iter().all(|v| v));
            old = next;
        }
    }
}
