//! Match passive decorations after sibling insertions or layout changes.
//! Reuse each view only once and keep it in the same native parent.
use super::*;
use std::collections::HashMap;

fn label(item: &Item) -> Option<Style> {
    match item.kind {
        Kind::Text(style)
            if item.action.is_empty()
                && style.custom_font().is_none()
                && !item.text.contains(['\n', '\r']) =>
        {
            Some(style)
        }
        _ => None,
    }
}

pub(super) fn match_slots(ui: &Ui, old: &Ui, slots: &mut [Option<usize>]) {
    if !slots
        .iter()
        .enumerate()
        .any(|(i, slot)| slot.is_none() && label(&ui.items[i]).is_some())
    {
        return;
    }
    // A stable hierarchy with distinct label positions can reuse each label
    // in place without constructing the shifted-slot lookup table.
    if ui.items.len() == old.items.len()
        && slots
            .iter()
            .enumerate()
            .all(|(i, slot)| slot.is_none_or(|j| i == j))
        && ui
            .items
            .iter()
            .enumerate()
            .all(|(i, _)| ui.place(i) == old.place(i))
        && old
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| label(item).is_some())
            .map(|(i, _)| old.place(i))
            .try_fold(None, |last, place| {
                last.is_none_or(|prior| prior < place)
                    .then_some(Some(place))
            })
            .is_some()
    {
        let mut direct = true;
        for (i, slot) in slots.iter().enumerate() {
            if slot.is_none()
                && let Some(style) = label(&ui.items[i])
            {
                let previous = &old.items[i];
                direct &= label(previous).is_some()
                    && ui.items[i].centered == previous.centered
                    && matches!(previous.kind, Kind::Text(before) if crate::fonts::same_face(style, before));
            }
        }
        if direct {
            for (i, slot) in slots.iter_mut().enumerate() {
                if slot.is_none() && label(&ui.items[i]).is_some() {
                    *slot = Some(i);
                }
            }
            return;
        }
    }
    let mut used = vec![false; old.items.len()];
    for &j in slots.iter().flatten() {
        used[j] = true;
    }
    let mut available = HashMap::new();
    for (j, item) in old.items.iter().enumerate() {
        if !used[j] && label(item).is_some() {
            available.insert(old.place(j), j);
        }
    }
    for (i, slot) in slots.iter_mut().enumerate() {
        if slot.is_some() {
            continue;
        }
        let item = &ui.items[i];
        if let Some(style) = label(item)
            && let Some(j) = available.remove(&ui.place(i))
            && item.centered == old.items[j].centered
            && let Kind::Text(before) = old.items[j].kind
            && crate::fonts::same_face(style, before)
        {
            *slot = Some(j);
        }
    }
}

// The identity of a caption or a glyph survives a relayout. Match these
// last so exact matches and complete recycled rows always take precedence.
#[derive(Hash, Eq, PartialEq)]
enum Decoration<'a> {
    Text(&'a str, (i32, bool, bool), bool),
    Icon(&'a str, u32),
    Panel(u32, i32),
}

// Only passive controls with the same native setup can exchange content.
// In particular, the font and alignment of a label are fixed at creation.
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
enum Family {
    Text((i32, bool, bool), bool),
    Icon,
    Panel,
}

impl Decoration<'_> {
    fn family(&self) -> Family {
        match *self {
            Self::Text(_, font, centered) => Family::Text(font, centered),
            Self::Icon(..) => Family::Icon,
            Self::Panel(..) => Family::Panel,
        }
    }
}

fn decoration_key(ui: &Ui, index: usize) -> Option<(Option<&str>, Decoration<'_>)> {
    let item = &ui.items[index];
    if !item.action.is_empty()
        || ui.blockers.contains(&index)
        || ui.looks.contains_key(&index)
        || ui.shadows.contains_key(&index)
    {
        return None;
    }
    let value = match &item.kind {
        Kind::Text(_) if item.syntax.is_none() => {
            Decoration::Text(&item.text, label(item)?.font(), item.centered)
        }
        Kind::Icon(symbol, style)
            if ui.vector_icon(symbol).is_none()
                && (index == 0 || ui.picker_part(index - 1).is_none()) =>
        {
            Decoration::Icon(symbol, style.rgb())
        }
        Kind::Box(fill, radius) if !matches!(fill, Fill::Gradient(_)) => {
            Decoration::Panel(fill.rgb(), *radius)
        }
        _ => return None,
    };
    if let Some(a) = ui.scroll_of(index)
        && ui.gestures[ui.scrolls[a].gestures.clone()]
            .iter()
            .any(|g| matches!(g, onbit_core::Gesture::Rows { .. }))
    {
        return None;
    }
    Some((ui.place(index).0, value))
}

pub(super) fn match_moved(ui: &Ui, old: &Ui, slots: &mut [Option<usize>]) {
    if !slots.iter().enumerate().any(|(i, slot)| {
        slot.is_none()
            && matches!(
                ui.items[i].kind,
                Kind::Text(_) | Kind::Box(..) | Kind::Icon(..)
            )
            && old
                .items
                .get(i)
                .is_none_or(|prev| prev.rect != ui.items[i].rect)
    }) {
        return;
    }
    let mut used = vec![false; old.items.len()];
    for &j in slots.iter().flatten() {
        used[j] = true;
    }
    let mut available = HashMap::new();
    for (j, &taken) in used.iter().enumerate().rev() {
        if !taken && let Some(key) = decoration_key(old, j) {
            available.entry(key).or_insert_with(Vec::new).push(j);
        }
    }
    let mut missing = Vec::new();
    for (i, slot) in slots.iter_mut().enumerate() {
        if slot.is_none()
            && let Some(key) = decoration_key(ui, i)
        {
            if let Some(j) = available.get_mut(&key).and_then(Vec::pop) {
                *slot = Some(j);
                used[j] = true;
            } else {
                missing.push((i, (key.0, key.1.family())));
            }
        }
    }
    // Reserve every exact match first, then prefer the existing slot.
    // Moving a sibling need not displace an otherwise compatible view.
    let family = |j| decoration_key(old, j).map(|(parent, d)| (parent, d.family()));
    missing.retain(|&(i, key)| {
        if used.get(i) == Some(&false) && family(i) == Some(key) {
            slots[i] = Some(i);
            used[i] = true;
            return false;
        }
        true
    });
    if missing.is_empty() {
        return;
    }
    let mut spares = HashMap::new();
    for (j, taken) in used.into_iter().enumerate().rev() {
        if !taken && let Some(key) = family(j) {
            spares.entry(key).or_insert_with(Vec::new).push(j);
        }
    }
    for (i, key) in missing {
        slots[i] = spares.get_mut(&key).and_then(Vec::pop);
    }
}

#[test]
fn exact_captions_take_priority_over_recycling_in_the_same_slot() {
    let mut old = Ui::default();
    for i in 0..4 {
        old.text([0, i * 22, 100, 22], format!("Old {i}"), Style::Body);
    }
    let mut ui = Ui::default();
    for (i, text) in ["New", "Old 2", "Old 0", "Changed", "Extra"]
        .into_iter()
        .enumerate()
    {
        ui.text([12, i as i32 * 22, 120, 22], text, Style::Body);
    }
    let mut slots = vec![None; ui.items.len()];
    match_moved(&ui, &old, &mut slots);
    assert_eq!(slots, [Some(1), Some(2), Some(0), Some(3), None]);
}

#[test]
fn incompatible_decorations_never_supply_a_spare() {
    let mut old = Ui::default();
    old.text([12, 8, 100, 22], "old", Style::Body);
    old.panel([10, 30, 80, 20], Fill::Card, 0);
    old.icon([88, 32, 18, 18], "doc", Style::Body);
    let mut ui = Ui::default();
    ui.centered_text([2, 4, 90, 20], "new", Style::Body);
    ui.text([2, 26, 90, 20], "New title", Style::Title);
    ui.text([2, 48, 90, 20], "fn main", Style::Body);
    ui.items[2].syntax = Some(vec![(0..2, Style::Accent)].into());
    ui.text([2, 76, 90, 20], "Action", Style::Body);
    ui.items[3].action = "go".into();
    ui.blocking_panel([0, 84, 40, 20], Fill::Blue, 5);
    ui.panel([0, 110, 40, 20], Fill::Card, 4);
    ui.shadows.insert(5, Shadow::default());
    ui.scroll_area(
        [0, 140, 130, 54],
        "other",
        ScrollAxes::Vertical,
        [130, 300],
        |ui, _| {
            ui.icon([0, 140, 24, 24], "folder", Style::Accent);
            ui.text([28, 140, 80, 22], "child", Style::Body);
        },
    );
    let mut slots = vec![None; ui.items.len()];
    match_moved(&ui, &old, &mut slots);
    assert!(slots.iter().all(Option::is_none));
}

#[test]
fn moved_decorations_respect_their_parent_and_hit_testing() {
    let scene = |key: &str, y: i32| {
        let mut ui = Ui::default();
        ui.scroll_area(
            [0, 0, 200, 100],
            key,
            ScrollAxes::Vertical,
            [0, 600],
            |ui, _| {
                let rect = [0, y, 200, 24];
                if y == 0 {
                    ui.blocking_panel(rect, Fill::Card, 0);
                } else {
                    ui.panel(rect, Fill::Card, 0);
                }
                ui.icon(rect, "doc", Style::Body);
                ui.text(rect, "Name", Style::Body);
                if y > 0 {
                    ui.text([0, y + 40, 200, 24], "Name", Style::Body);
                }
            },
        );
        ui
    };
    let old = scene("files", 0);
    for key in ["files", "folders"] {
        let ui = scene(key, 40);
        let mut slots = ui.reuse_from(&old);
        match_moved(&ui, &old, &mut slots);
        if key == "files" {
            assert_eq!(slots, [None, Some(1), Some(2), None]);
        } else {
            assert_eq!(slots, [None; 4]);
        }
    }
}

#[test]
fn shifted_labels_never_claim_a_sibling_or_cross_scroll_areas() {
    let scene = |key: &str, prefix: bool| {
        let mut ui = Ui::default();
        if prefix {
            ui.panel([0, 0, 120, 24], Fill::Card, 0);
        }
        ui.scroll_area(
            [0, 0, 120, 24],
            key,
            ScrollAxes::Vertical,
            [0, 100],
            |ui, _| {
                ui.text([0, 0, 120, 24], "fixed", Style::Body);
                ui.text(
                    [0, 24, 120, 24],
                    if prefix { "next" } else { "old" },
                    Style::Body,
                );
                if prefix {
                    ui.text([0, 24, 120, 24], "duplicate", Style::Body);
                }
            },
        );
        ui
    };
    let old = scene("source", false);
    for key in ["source", "other"] {
        let ui = scene(key, true);
        let mut slots = ui.reuse_from(&old);
        match_slots(&ui, &old, &mut slots);
        if key == "source" {
            assert_eq!(slots, [None, Some(0), Some(1), None]);
        } else {
            assert_eq!(slots, [None; 4]);
        }
    }
}

#[test]
fn changed_labels_reuse_stable_slots_without_claiming_overlaps() {
    let scene = |changed: bool, overlap: bool| {
        let mut ui = Ui::default();
        for i in 0..3 {
            ui.text(
                [0, if overlap { 0 } else { i * 24 }, 120, 24],
                if changed { "new" } else { "old" },
                Style::Body,
            );
        }
        ui
    };
    for overlap in [false, true] {
        let old = scene(false, overlap);
        let ui = scene(true, overlap);
        let mut slots = ui.reuse_from(&old);
        match_slots(&ui, &old, &mut slots);
        if overlap {
            assert_eq!(slots, [Some(2), None, None]);
        } else {
            assert_eq!(slots, [Some(0), Some(1), Some(2)]);
        }
    }
}

/// Updating the string can clear its attributes. Set the base ink once,
/// after changing the string and before applying the new syntax colors.
pub(super) unsafe fn update(
    view: Id,
    prev: &Item,
    item: &Item,
    style: Style,
    old_theme: Theme,
    theme: Theme,
) {
    let changed = prev.text != item.text;
    // A recycled single-line code cell already has the right typeface and
    // paragraph style. Replace the characters and their colors together so
    // AppKit never has to lay out a temporary, unstyled string.
    if changed
        && item.syntax.is_some()
        && !item.text.is_empty()
        && item.kind == prev.kind
        && label(item).is_some()
        && !prev.text.is_empty()
        && let Some(copy) = attributed_copy(view)
    {
        let length: usize = msg_send![&*copy, length];
        let range = objc2_foundation::NSRange::new(0, length);
        let _: () = msg_send![&*copy, beginEditing];
        let _: () = msg_send![&*copy,replaceCharactersInRange:range,withString:&*ns(&item.text)];
        apply_ink(&copy, item, style, theme);
        let _: () = msg_send![&*copy, endEditing];
        let _: () = msg_send![view,setAttributedStringValue:&*copy];
        rows::values::invalidate(view);
        return;
    }
    // A field cell keeps per-range ink if the characters stay the same.
    // Reset the attributed value when switching back to plain text.
    if changed && item.kind == prev.kind && prev.syntax.is_none() && item.syntax.is_none() {
        static_text::changing(view);
    }
    if changed || (prev.syntax.is_some() && item.syntax.is_none()) {
        let _: () = msg_send![view,setStringValue:&*ns(&item.text)];
    }
    let syntax = (prev.syntax.is_some() || item.syntax.is_some())
        && (changed || prev.kind != item.kind || prev.syntax != item.syntax || old_theme != theme);
    if prev.kind != item.kind || syntax {
        let _: () = msg_send![view,setTextColor:color(style.rgb())];
    }
    if syntax {
        highlight(view, item, style, theme);
    }
    if changed || prev.kind != item.kind || syntax {
        rows::values::invalidate(view);
    }
}

pub(super) unsafe fn highlight(view: Id, item: &Item, style: Style, theme: Theme) {
    if item.syntax.is_none() {
        return;
    }
    if let Some(copy) = attributed_copy(view) {
        apply_ink(&copy, item, style, theme);
        let _: () = msg_send![view,setAttributedStringValue:&*copy];
    }
}

unsafe fn attributed_copy(view: Id) -> Option<Retained<Obj>> {
    static_text::forget(view);
    let original: Id = msg_send![view, attributedStringValue];
    Retained::from_raw(msg_send![original, mutableCopy])
}

unsafe fn apply_ink(copy: &Obj, item: &Item, style: Style, theme: Theme) {
    let mut offset = 0;
    item.styled_parts(theme,style,|text,ink|{
        let length=text.encode_utf16().count();
        let range=objc2_foundation::NSRange::new(offset,length);
        let _:()=msg_send![copy,addAttribute:NSForegroundColorAttributeName,value:color(ink),range:range];
        offset+=length;
    });
}
