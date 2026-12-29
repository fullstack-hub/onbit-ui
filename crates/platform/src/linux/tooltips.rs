//! GTK 3 ignores the tooltip timeout setting. Use a non-modal popover
//! anchored in content coordinates, with the same hit test for every widget.
use super::*;

#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_window_set_pass_through(window: Ptr, enabled: i32);
}

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_widget_set_tooltip_text(widget: Ptr, text: Str);
    fn gtk_widget_set_has_tooltip(widget: Ptr, value: i32);
    fn gtk_popover_new(relative_to: Ptr) -> Ptr;
    fn gtk_popover_set_modal(popover: Ptr, modal: i32);
    fn gtk_popover_set_pointing_to(popover: Ptr, rect: *const [i32; 4]);
    fn gtk_label_set_line_wrap(label: Ptr, wrap: i32);
    fn gtk_label_set_max_width_chars(label: Ptr, width: i32);
}

#[derive(Default)]
pub(super) struct Tip(Option<(Ptr, String)>);

impl Tip {
    pub(super) fn visible(&self) -> bool {
        self.0.is_some()
    }

    pub(super) unsafe fn hide(&mut self) {
        if let Some((popup, _)) = self.0.take() {
            gtk_widget_destroy(popup);
        }
    }

    pub(super) unsafe fn update(&mut self, overlay: Ptr, ui: &Ui, point: Option<(i32, i32)>) {
        let Some((x, y, text)) = point.and_then(|(x, y)| Some((x, y, ui.tooltip_at(x, y)?))) else {
            self.hide();
            return;
        };
        if self.0.as_ref().is_some_and(|(_, shown)| shown == text) {
            return;
        }
        self.hide();
        // The overlay owns the popover. Leave a gap around the pointer.
        let popup = gtk_popover_new(overlay);
        gtk_popover_set_modal(popup, 0);
        gtk_popover_set_pointing_to(popup, &[x - 4, y - 6, 8, 12]);
        gtk_style_context_add_class(gtk_widget_get_style_context(popup), c"tooltip".as_ptr());
        let label = gtk_label_new(c(text).as_ptr());
        gtk_label_set_line_wrap(label, 1);
        gtk_label_set_max_width_chars(label, 48);
        gtk_container_add(popup, label);
        self.0 = Some((popup, text.into()));
        gtk_widget_show_all(popup);
        let window = pointer::gtk_widget_get_window(popup);
        if !window.is_null() && window != pointer::gtk_widget_get_window(overlay) {
            gdk_window_set_pass_through(window, 1);
        }
    }
}

pub(super) unsafe fn sync(ui: &Ui, old: &Ui, widgets: &[Ptr]) {
    if ui.tooltips.is_empty() && old.tooltips.is_empty() {
        return;
    }
    for (index, (item, &widget)) in ui.items.iter().zip(widgets).enumerate() {
        let text = if item.action.is_empty() {
            ui.item_tooltip(index)
        } else {
            ui.control_tooltip(index)
        };
        // Keep native text metadata without a second, delayed popup.
        let value = text.filter(|_| !ui.is_covered(index)).map(c);
        let value = value
            .as_ref()
            .map_or(std::ptr::null(), |text| text.as_ptr());
        gtk_widget_set_tooltip_text(widget, value);
        gtk_widget_set_has_tooltip(widget, 0);
        // Pickers describe their role there.
        if !item.action.is_empty() && ui.picker_part(index).is_none() {
            // GTK would repeat a tooltip that only names the control.
            let help = text.filter(|&text| text != ui.accessible_name(index));
            let accessible = gtk_widget_get_accessible(widget);
            atk_object_set_description(accessible, c(help.unwrap_or("")).as_ptr());
        }
    }
}
