//! Insertions before a control do not change the identity of its action.
//! Match only unclaimed controls of the same family in the same native parent.
use super::*;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Check,
    Row,
    Plain,
}

fn family(ui: &Ui, i: usize) -> Option<Family> {
    let item = &ui.items[i];
    if item.action.is_empty()
        || ui.looks.contains_key(&i)
        || ui.is_segment(i)
        || ui.picker_part(i).is_some()
        || ui.blockers.contains(&i)
    {
        return None;
    }
    match item.kind {
        Kind::Check(_) => Some(Family::Check),
        Kind::Btn(Button::Row | Button::ActiveRow) => Some(Family::Row),
        Kind::Btn(Button::Plain | Button::Selected) => Some(Family::Plain),
        _ => None,
    }
}

pub(super) fn match_slots(ui: &Ui, old: &Ui, slots: &mut [Option<usize>]) {
    if !slots
        .iter()
        .enumerate()
        .any(|(i, j)| j.is_none() && family(ui, i).is_some())
    {
        return;
    }
    let mut used = vec![false; old.items.len()];
    for &j in slots.iter().flatten() {
        used[j] = true;
    }
    let mut free = HashMap::new();
    for (j, item) in old.items.iter().enumerate() {
        if !used[j] && !item.action.is_empty() {
            free.insert(item.action.as_str(), j);
        }
    }
    for (i, slot) in slots.iter_mut().enumerate() {
        if slot.is_some() {
            continue;
        }
        let item = &ui.items[i];
        let Some(&j) = free.get(item.action.as_str()) else {
            continue;
        };
        let Some(kind) = family(ui, i) else { continue };
        let was = &old.items[j];
        if family(old, j) != Some(kind)
            || item.handler != was.handler
            || ui.place(i).0 != old.place(j).0
        {
            continue;
        }
        if kind != Family::Check
            && (item.text != was.text || ui.accessible_name(i) != old.accessible_name(j))
        {
            continue;
        }
        free.remove(item.action.as_str());
        *slot = Some(j);
    }
}

// Borderless rows and tabs already have their own layer background. Use the
// cell's text-only drawing path, retaining native press feedback and focus.
pub(super) extern "C" fn borderless_cell(_: &AnyClass, _: Sel) -> &'static AnyClass {
    extern "C" fn draw(cell: Id, _: Sel, rect: NSRect, view: Id) {
        unsafe {
            let pressed: bool = msg_send![cell, isHighlighted];
            if pressed {
                let _: () =
                    msg_send![super(cell,class!(NSButtonCell)),drawWithFrame:rect,inView:view];
            } else {
                let _: () = msg_send![super(cell,class!(NSButtonCell)),drawInteriorWithFrame:rect,inView:view];
            }
        }
    }
    static CELL: OnceLock<&AnyClass> = OnceLock::new();
    CELL.get_or_init(|| unsafe {
        let mut cls = ClassBuilder::new(c"OnbitBorderlessCell", class!(NSButtonCell)).unwrap();
        cls.add_method(
            sel!(drawWithFrame:inView:),
            draw as extern "C" fn(Id, Sel, NSRect, Id),
        );
        cls.register()
    })
}

#[test]
fn shifted_controls_follow_their_action_once_in_the_same_parent() {
    let page = |extra: bool, key: &str| {
        let mut ui = Ui::default();
        if extra {
            ui.panel([0, 0, 80, 20], Fill::Card, 4);
        }
        ui.scroll_area(
            [0, 0, 240, 160],
            key,
            ScrollAxes::Vertical,
            [0, 300],
            |ui, _| {
                ui.check(
                    [if extra { 20 } else { 60 }, 10, 150, 32],
                    if extra { "Compact" } else { "Expanded" },
                    Action::message(extra).id("setting"),
                    extra,
                );
                ui.button(
                    [10, 45, 200, 32],
                    "Examples",
                    Action::message(extra).id("row"),
                    if extra {
                        Button::ActiveRow
                    } else {
                        Button::Row
                    },
                );
            },
        );
        ui
    };
    let old = page(false, "list");
    for key in ["list", "other"] {
        let ui = page(true, key);
        let mut slots = ui.reuse_from(&old);
        assert_eq!(slots, [None; 3]);
        match_slots(&ui, &old, &mut slots);
        if key == "list" {
            assert_eq!(slots, [None, Some(0), Some(1)]);
            assert_eq!(ui.items[1].handler.get::<bool>(), Some(&true));
            assert_eq!(ui.items[1].text, "Compact");
        } else {
            assert_eq!(slots, [None; 3]);
        }
    }
}

/// Extra decorations between unchanged controls do not change tab order.
type FocusStop<'a> = (Id, (Option<&'a str>, [i32; 4]), bool);
pub(super) fn same_focus_order(old: &Ui, prev: &[Id], ui: &Ui, views: &[Id]) -> bool {
    fn order<'a>(ui: &'a Ui, views: &'a [Id]) -> impl Iterator<Item = FocusStop<'a>> + 'a {
        ui.items
            .iter()
            .zip(views)
            .enumerate()
            .filter_map(|(i, (item, &v))| {
                if item.action.is_empty()
                    && matches!(item.kind, Kind::Text(_) | Kind::Box(..) | Kind::Icon(..))
                {
                    None
                } else {
                    Some((v, ui.place(i), ui.disables(i)))
                }
            })
    }
    old.scrolls.len() == ui.scrolls.len()
        && old
            .scrolls
            .iter()
            .zip(&ui.scrolls)
            .all(|(a, b)| a.key == b.key && a.rect == b.rect)
        && order(old, prev).eq(order(ui, views))
}

#[test]
fn decorations_leave_the_focus_order_intact_but_a_new_control_does_not() {
    let mut old = Ui::default();
    old.button(
        [0, 0, 100, 30],
        "Show",
        Action::none().id("go"),
        Button::Row,
    );
    let mut ui = old.clone();
    ui.text([0, 35, 100, 30], "Extra", Style::Body);
    let view = std::ptr::dangling_mut::<Obj>();
    assert!(same_focus_order(&old, &[view], &ui, &[view, null_mut()]));
    ui.field([0, 70, 100, 30], "Edit", "field", false);
    assert!(!same_focus_order(
        &old,
        &[view],
        &ui,
        &[view, null_mut(), null_mut()]
    ));
}
