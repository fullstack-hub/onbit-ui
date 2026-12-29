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
