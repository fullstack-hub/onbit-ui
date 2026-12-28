//! A sibling insertion can move a label to a different slot without changing
//! its native parent or frame. Reuse only unclaimed, passive single-line labels.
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

pub(super) unsafe fn highlight(view: Id, item: &Item, style: Style, theme: Theme) {
    if item.syntax.is_none() {
        return;
    }
    let original: Id = msg_send![view, attributedStringValue];
    let copy: Id = msg_send![original, mutableCopy];
    let Some(copy) = Retained::from_raw(copy) else {
        return;
    };
    let mut offset = 0;
    item.styled_parts(theme,style,|text,ink|{
        let length=text.encode_utf16().count();
        let range=objc2_foundation::NSRange::new(offset,length);
        let _:()=msg_send![&*copy,addAttribute:NSForegroundColorAttributeName,value:color(ink),range:range];
        offset+=length;
    });
    let _: () = msg_send![view,setAttributedStringValue:&*copy];
}
