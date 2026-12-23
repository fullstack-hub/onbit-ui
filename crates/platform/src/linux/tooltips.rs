//! Native controls take their own tooltip. Drawn items and labels over a
//! control are found through the model when GTK asks the overlay under them.
use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_set_tooltip_text(widget: Ptr, text: Str);
    fn gtk_widget_set_has_tooltip(widget: Ptr, value: i32);
    fn gtk_tooltip_set_text(tooltip: Ptr, text: Str);
}

const WATCHED: &CStr = c"onbit-tooltips";

/// Set the tooltips of the mounted widgets.
pub(super) unsafe fn sync(ui: &Ui, old: &Ui, widgets: &[Ptr], overlays: &[Ptr]) {
    if ui.tooltips.is_empty() && old.tooltips.is_empty() {
        return;
    }
    for &overlay in overlays {
        if g_object_get_data(overlay, WATCHED.as_ptr()).is_null() {
            g_object_set_data(overlay, WATCHED.as_ptr(), overlay);
            let id = WINDOWS.with(Windows::current).0 as Ptr;
            g_signal_connect_data(
                overlay,
                c"query-tooltip".as_ptr(),
                query as *const c_void,
                id,
                null_mut(),
                0,
            );
        }
        gtk_widget_set_has_tooltip(overlay, i32::from(!ui.tooltips.is_empty()));
    }
    for (index, (item, &widget)) in ui.items.iter().zip(widgets).enumerate() {
        let text = if item.action.is_empty() {
            ui.item_tooltip(index)
        } else {
            ui.control_tooltip(index)
        };
        // Without the text, GTK closes a tooltip that is open.
        let value = text.filter(|_| !ui.is_covered(index)).map(c);
        let value = value
            .as_ref()
            .map_or(std::ptr::null(), |text| text.as_ptr());
        gtk_widget_set_tooltip_text(widget, value);
        // Pickers describe their role there.
        if !item.action.is_empty() && ui.picker_part(index).is_none() {
            // GTK would repeat a tooltip that only names the control.
            let help = text.filter(|&text| text != ui.accessible_name(index));
            let accessible = gtk_widget_get_accessible(widget);
            atk_object_set_description(accessible, c(help.unwrap_or("")).as_ptr());
        }
    }
}

unsafe extern "C" fn query(
    overlay: Ptr,
    x: i32,
    y: i32,
    keyboard: i32,
    tooltip: Ptr,
    data: Ptr,
) -> i32 {
    if keyboard != 0 {
        return 0;
    }
    in_window(WindowId(data as usize), || {
        HOST.with(|slot| {
            let slot = slot.try_borrow().ok()?;
            let host = slot.as_ref()?;
            // The content of a scroll area has its own overlay.
            let area = host.areas.iter().position(|area| area.overlay == overlay);
            let [left, top] = area.map_or([0, 0], |index| {
                let area = &host.ui.scrolls[index];
                [0, 1].map(|axis| area.rect[axis] - area.offset[axis].round() as i32)
            });
            let text = c(host.ui.tooltip_at(x + left, y + top)?);
            gtk_tooltip_set_text(tooltip, text.as_ptr());
            Some(1)
        })
    })
    .flatten()
    .unwrap_or(0)
}
