//! Stack the controls of one Win32 parent from top to bottom.
use super::*;

unsafe fn active(mut child: HWND) -> HWND {
    // A hidden scene can remain attached with its event tokens cleared.
    while !child.is_null() && GetWindowLongPtrW(child, GWLP_USERDATA) == 0 {
        child = GetWindow(child, GW_HWNDNEXT);
    }
    child
}

// The stable path walks the siblings without allocating. On insertion the
// first out-of-place child can be the only one that needs to move.
pub(super) unsafe fn order_windows(parent: HWND, mut windows: impl Iterator<Item = HWND>) {
    let mut expected = active(GetTopWindow(parent));
    let mut after = HWND_TOP;
    while let Some(window) = windows.next() {
        if window != expected {
            let rest: Vec<_> = std::iter::once(window).chain(windows).collect();
            let keep = stationary_siblings(expected, &rest);
            for (i, &child) in rest.iter().enumerate() {
                let stays = match &keep {
                    Some(fixed) => fixed[i],
                    None if child == expected => {
                        expected = active(GetWindow(expected, GW_HWNDNEXT));
                        true
                    }
                    None => false,
                };
                if !stays {
                    SetWindowPos(
                        child,
                        after,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                after = child;
            }
            return;
        }
        after = window;
        expected = active(GetWindow(expected, GW_HWNDNEXT));
    }
}

// Never include extra native windows, hidden scenes or overlays in a
// permutation. Keep the original top-down placement in that case.
unsafe fn stationary_siblings(mut next: HWND, wanted: &[HWND]) -> Option<Vec<bool>> {
    if wanted.len() < 3 {
        return None;
    }
    let mut order = HashMap::with_capacity(wanted.len());
    for rank in 0..wanted.len() {
        if next.is_null() || GetWindowLongPtrW(next, GWLP_USERDATA) == 0 {
            return None;
        }
        order.insert(next, rank);
        next = GetWindow(next, GW_HWNDNEXT);
    }
    let ranks = wanted
        .iter()
        .map(|w| order.remove(w))
        .collect::<Option<Vec<_>>>()?;
    Some(ordered_subset(&ranks))
}

// Preserve a longest increasing subsequence of native positions. Each
// remaining child can then be placed once behind its final predecessor.
fn ordered_subset(ranks: &[usize]) -> Vec<bool> {
    let mut tails = Vec::with_capacity(ranks.len());
    let mut previous = vec![None; ranks.len()];
    for (i, &rank) in ranks.iter().enumerate() {
        let n = tails.partition_point(|&j| ranks[j] < rank);
        if n > 0 {
            previous[i] = Some(tails[n - 1]);
        }
        if n == tails.len() {
            tails.push(i);
        } else {
            tails[n] = i;
        }
    }
    let mut keep = vec![false; ranks.len()];
    let mut current = tails.last().copied();
    while let Some(i) = current {
        keep[i] = true;
        current = previous[i];
    }
    keep
}

#[test]
fn moving_only_the_other_children_reaches_every_order_with_the_fewest_moves() {
    fn check(ranks: &mut [usize], start: usize) {
        if start < ranks.len() {
            for i in start..ranks.len() {
                ranks.swap(start, i);
                check(ranks, start + 1);
                ranks.swap(start, i);
            }
            return;
        }
        let keep = ordered_subset(ranks);
        let mut current = (0..ranks.len()).collect::<Vec<_>>();
        for (i, &id) in ranks.iter().enumerate() {
            if !keep[i] {
                current.retain(|&child| child != id);
                let at = if i == 0 {
                    0
                } else {
                    current
                        .iter()
                        .position(|&child| child == ranks[i - 1])
                        .unwrap()
                        + 1
                };
                current.insert(at, id);
            }
        }
        assert_eq!(current, ranks);
        // An unmoved subset must have kept its original relative order.
        let best = (0..1usize << ranks.len())
            .filter(|mask| {
                ranks
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &v)| (mask & (1 << i) != 0).then_some(v))
                    .is_sorted()
            })
            .map(usize::count_ones)
            .max()
            .unwrap();
        assert_eq!(keep.iter().filter(|&&fixed| fixed).count(), best as usize);
    }
    check(&mut [0, 1, 2, 3, 4, 5], 0);
}
