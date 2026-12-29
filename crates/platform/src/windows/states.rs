//! Disabled controls, progress names, control descriptions and the room that
//! an open picker list needs above other controls.
use super::*;
use windows::Win32::UI::Accessibility::{PROPID_ACC_DESCRIPTION, PROPID_ACC_NAME};
use windows_sys::Win32::Graphics::Gdi::{RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;

pub(super) const DESCRIPTION: windows::core::GUID = PROPID_ACC_DESCRIPTION;

pub(super) unsafe fn sync(host: &mut Host, hwnd: HWND, old: &Ui) {
    for child in &host.children {
        let index = child.index;
        let item = &host.ui.items[index];
        match item.kind {
            Kind::NativeSurface(_) => continue,
            Kind::Progress(_) | Kind::IndeterminateProgress => {
                if !item.text.is_empty() {
                    host.name_field(child.hwnd, &item.text);
                } else if old
                    .items
                    .iter()
                    .any(|item| !item.text.is_empty() && progress_item(item))
                {
                    forget(host, child.hwnd, PROPID_ACC_NAME);
                }
                continue;
            }
            _ => {}
        }
        name(host, child.hwnd, item, old);
        let wanted = !host.ui.disables(index);
        if (IsWindowEnabled(child.hwnd) != 0) != wanted {
            // Keys go nowhere while a disabled window keeps the focus.
            let focus = GetFocus();
            if !wanted
                && !focus.is_null()
                && (focus == child.hwnd || IsChild(child.hwnd, focus) != 0)
            {
                SetFocus(hwnd);
            }
            EnableWindow(child.hwnd, i32::from(wanted));
            // The frame of a field shows the state too.
            RedrawWindow(
                child.hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ERASE | RDW_FRAME,
            );
        }
        if (!host.ui.descriptions.is_empty() || !old.descriptions.is_empty())
            && host.ui.picker_part(index).is_none()
        {
            match host.ui.item_description(index) {
                Some(text) => host.describe(child.hwnd, text),
                None => forget(host, child.hwnd, PROPID_ACC_DESCRIPTION),
            }
        }
    }
    shape_below_popups(host, hwnd);
}

/// Report the name that the application set for the action of a control.
/// The window text of a button already is its name.
unsafe fn name(host: &Host, hwnd: HWND, item: &Item, old: &Ui) {
    if matches!(item.kind, Kind::Btn(_)) {
        return;
    }
    match host.ui.action_name(&item.action) {
        Some(name) => host.name_field(hwnd, name),
        // Without a name now, a reused control goes back to its own.
        None if old.action_name(&item.action).is_none() => {}
        None if matches!(item.kind, Kind::Check(_) | Kind::Radio { .. }) => {
            forget(host, hwnd, PROPID_ACC_NAME);
        }
        None => host.name_field(hwnd, &item.text),
    }
}

fn progress_item(item: &Item) -> bool {
    matches!(item.kind, Kind::Progress(_) | Kind::IndeterminateProgress)
}

/// A window handle can be used again, so its annotations are removed.
pub(super) unsafe fn forget(host: &Host, hwnd: HWND, property: windows::core::GUID) {
    if let Some(names) = &host.names {
        let _ = names.ClearHwndProps(ComWindow(hwnd), OBJID_CLIENT as u32, 0, &[property]);
    }
}

/// A picker list is painted by its parent, which draws below every child
/// window. Cut the list out of the earlier controls that it covers.
unsafe fn shape_below_popups(host: &mut Host, hwnd: HWND) {
    for slot in 0..host.children.len() {
        let index = host.children[slot].index;
        if surface::name(&host.ui.items[index]).is_some() {
            continue;
        }
        let item = &host.ui.items[index];
        let rect = item.rect;
        let cutouts = popup_cutouts(&host.ui, index);
        // A native edit paints a rectangular non-client frame. Expose the parent
        // at the corners so images and gradients show through. Use the same
        // region as popup cutouts, or one would undo the other.
        let diameter = match item.kind {
            Kind::Field(_) | Kind::TextArea => host
                .ui
                .painted(index)
                .map_or(0, |look| 2 * host.px(look.radius)),
            _ => 0,
        };
        if diameter == 0 && cutouts.is_empty() && host.children[slot].region.is_empty() {
            continue;
        }
        let mut shapes = host.cut_shapes(rect, cutouts);
        if diameter > 0 {
            let w = host.px(rect[2]);
            let h = host.px(rect[3]);
            // The lower and right edges of a round Windows region are exclusive.
            let outer = ([0, 0, w + 1, h + 1], diameter.min(w).min(h));
            if shapes.is_empty() {
                shapes.push(outer);
            } else {
                shapes[0] = outer;
            }
        }
        let child = &mut host.children[slot];
        if child.region != shapes {
            set_region(child.hwnd, &shapes);
            child.region = shapes;
            InvalidateRect(hwnd, null(), 0);
        }
    }
}

/// The lists that were declared to lie above an item and overlap it.
fn popup_cutouts(ui: &Ui, index: usize) -> Vec<([i32; 4], Option<i32>)> {
    let [x, y, w, h] = ui.items[index].rect;
    ui.popups
        .iter()
        .filter(|list| index < list.start && ui.scroll_of(list.start) == ui.scroll_of(index))
        .filter_map(|list| {
            let outer = &ui.items[list.start];
            let [a, b, c, d] = outer.rect;
            let Kind::Box(_, radius) = outer.kind else {
                return None;
            };
            (a < x + w && b < y + h && a + c > x && b + d > y).then_some((outer.rect, Some(radius)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    static OFF: AtomicBool = AtomicBool::new(false);

    struct Model;
    impl Application for Model {
        fn title(&self) -> &str {
            "Test"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            ui.select([0, 0, 180, 32], "Daily", true, "p", &[("d", "Daily")]);
            ui.enabled(!OFF.load(Ordering::Relaxed), |ui| {
                ui.field([0, 50, 180, 32], "Name", "name", false);
            });
            ui
        }
    }

    #[test]
    fn a_disabled_field_gives_up_the_focus_and_a_list_covers_it() {
        with_window(Model, false, |hwnd| unsafe {
            let field = HOST.with(|slot| {
                let slot = slot.borrow();
                let host = slot.as_ref().unwrap();
                let child = host
                    .children
                    .iter()
                    .find(|child| matches!(host.ui.items[child.index].kind, Kind::Field(_)));
                let child = child.unwrap();
                assert!(!child.region.is_empty());
                child.hwnd
            });
            SetFocus(field);
            assert_eq!(GetFocus(), field);
            OFF.store(true, Ordering::Relaxed);
            HOST.with(|slot| slot.borrow_mut().as_mut().unwrap().render(hwnd));
            assert_eq!(IsWindowEnabled(field), 0);
            assert_eq!(GetFocus(), hwnd);
        });
    }

    #[test]
    fn a_list_is_cut_out_of_the_controls_below_it() {
        let mut ui = Ui::default();
        let r = [0, 50, 180, 32];
        ui.select([0, 0, 180, 32], "Daily", true, "p", &[("d", "Daily")]);
        ui.button(r, "Next", Action::none().id("next"), Button::Normal);
        ui.button(
            [400, 50, 80, 32],
            "Far",
            Action::none().id("far"),
            Button::Normal,
        );
        ui.raise_popups();
        let at = |id: &str| ui.items.iter().position(|item| item.action == id).unwrap();
        assert_eq!(popup_cutouts(&ui, at("next")).len(), 1);
        assert!(popup_cutouts(&ui, at("far")).is_empty());
        assert!(popup_cutouts(&ui, at("p:pick:d")).is_empty());
    }
}
