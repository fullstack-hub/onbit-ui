//! Keep the native order of overlapping rows while scrolling.
//! Only the rows leaving the viewport need new content and spoken names.
use onbit_core::{Button, Gesture, Kind, Ui};

pub(crate) fn rotate(
    next: &Ui,
    old: &Ui,
    slots: &mut [Option<usize>],
    pinned: impl Fn(usize) -> bool,
    rotated: impl Fn(std::ops::Range<usize>, usize),
) {
    // A RowList recycles whole rows including all their decorations.
    // When the mapping is an exact rotation we can move the few departing
    // children to the end instead of moving every survivor to the front.
    for area in &next.scrolls {
        if !next.gestures[area.gestures.clone()]
            .iter()
            .any(|g| matches!(g, Gesture::Rows { key, .. } if key == &area.key))
        {
            continue;
        }
        let Some(previous) = old.scrolls.iter().find(|a| a.key == area.key) else {
            continue;
        };
        if let Some(left) = rotation(&slots[area.items.clone()], previous.items.clone()) {
            rotated(previous.items.clone(), left);
        }
    }
    for ((rows, first), (previous, before)) in next.data_rows.iter().zip(&old.data_rows) {
        let distance = first.abs_diff(*before);
        if distance == 0
            || distance >= rows.len()
            || rows != previous
            || rows.end > slots.len()
            || rows.end > old.items.len()
        {
            continue;
        }
        let parent = next.place(rows.start).0;
        let plain = |ui: &Ui, i: usize| {
            let item = &ui.items[i];
            matches!(item.kind, Kind::Btn(Button::Row | Button::ActiveRow))
                && !item.action.is_empty()
                && !item.text.is_empty()
                && ui.accessible_name(i) == item.text
                && !ui.looks.contains_key(&i)
                && ui.picker_part(i).is_none()
                && !ui.is_segment(i)
                && !ui.blockers.contains(&i)
        };
        // Never steal a view from another control or move it across parents.
        if !rows.clone().all(|i| {
            slots[i].is_none_or(|j| j == i)
                && plain(next, i)
                && plain(old, i)
                && next.place(i).0 == parent
                && old.place(i) == next.place(i)
        }) || slots
            .iter()
            .enumerate()
            .any(|(i, j)| !rows.contains(&i) && j.is_some_and(|j| rows.contains(&j)))
        {
            continue;
        }
        // Focus and press tracking stay attached to their original slots.
        // Rotate the unpinned runs on either side independently.
        let mut start = rows.start;
        for stop in rows.clone().filter(|&i| pinned(i)).chain([rows.end]) {
            let len = stop - start;
            if len > distance {
                let left = if first > before {
                    distance
                } else {
                    len - distance
                };
                let source = |i| start + (i - start + left) % len;
                let saved = (start..stop)
                    .filter(|&i| next.items[i].text == old.items[source(i)].text)
                    .count();
                let unchanged = (start..stop)
                    .filter(|&i| next.items[i].text == old.items[i].text)
                    .count();
                if saved > unchanged {
                    for i in start..stop {
                        slots[i] = Some(source(i));
                    }
                    rotated(start..stop, left);
                }
            }
            start = stop + 1;
        }
    }
}

fn rotation(mapping: &[Option<usize>], old: std::ops::Range<usize>) -> Option<usize> {
    let first = (*mapping.first()?)?;
    if first <= old.start || !old.contains(&first) || old.len() != mapping.len() {
        return None;
    }
    let order = (first..old.end).chain(old.start..first).map(Some);
    mapping
        .iter()
        .copied()
        .eq(order)
        .then_some(first - old.start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, data::Viewport};

    fn list(first: usize) -> Ui {
        let mut ui = Ui::default();
        ui.data_list([0, 0, 200, 120], 24, Viewport::new(100, first, 5), |i| {
            (format!("Item {i}"), Action::message(i), false)
        });
        ui
    }

    #[test]
    fn only_complete_rotations_can_reorder_prior_siblings() {
        assert_eq!(rotation(&[Some(5), Some(6), Some(4)], 4..7), Some(1));
        for mapping in [
            [Some(4), Some(5), Some(6)], // unchanged
            [Some(5), Some(4), Some(6)], // a different permutation
            [Some(5), None, Some(4)],    // a new or pinned widget
            [Some(5), Some(6), Some(7)], // different parent
        ] {
            assert_eq!(rotation(&mapping, 4..7), None);
        }
        assert_eq!(rotation(&[Some(5), Some(4)], 4..7), None);
        assert_eq!(rotation(&[], 4..4), None);
    }

    #[test]
    fn pinned_row_splits_the_rotation_without_losing_a_view() {
        let mut slots: Vec<_> = (0..5).map(Some).collect();
        rotate(&list(1), &list(0), &mut slots, |i| i == 2, |_, _| {});
        assert_eq!(slots, [Some(1), Some(0), Some(2), Some(4), Some(3)]);
    }

    #[test]
    fn a_new_scroll_parent_keeps_its_own_widgets() {
        let scene = |key: &str, first| {
            let mut ui = Ui::default();
            ui.scroll_area(
                [0, 0, 200, 120],
                key,
                onbit_core::ScrollAxes::Vertical,
                [0, 500],
                |ui, _| {
                    ui.data_list([0, 0, 200, 120], 24, Viewport::new(100, first, 5), |i| {
                        (format!("Item {i}"), Action::message(i), false)
                    });
                },
            );
            ui
        };
        let mut slots = vec![None; 5];
        rotate(
            &scene("right", 1),
            &scene("left", 0),
            &mut slots,
            |_| false,
            |_, _| panic!("crossed parents"),
        );
        assert_eq!(slots, [None; 5]);
    }

    #[test]
    fn unrelated_content_and_foreign_claims_keep_the_original_plan() {
        let old = list(0);
        let mut changed = list(1);
        for row in &mut changed.items {
            row.text.push('!');
        }
        let mut resized = list(1);
        resized.items[0].rect[2] += 1;
        let mut spoken = list(1);
        let key = spoken.items[2].action.clone();
        spoken.label_action(&key, "other");
        let mut foreign = list(1);
        foreign.button([0, 120, 200, 24], "Other", Action::message(9), Button::Row);
        for next in [list(5), changed, resized, spoken, foreign] {
            let mut slots: Vec<_> = (0..next.items.len())
                .map(|i| if i == 5 { Some(1) } else { None })
                .collect();
            let original = slots.clone();
            rotate(
                &next,
                &old,
                &mut slots,
                |_| false,
                |_, _| panic!("unexpected rotation"),
            );
            assert_eq!(slots, original);
        }
    }
}
