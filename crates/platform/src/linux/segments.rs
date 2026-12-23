//! Radio buttons whose whole area takes a look, see `Ui::segments`. GTK keeps
//! them radio buttons, with their keys and their role, and draws no indicator.
use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_toggle_button_set_mode(button: Ptr, draw_indicator: i32);
    fn gtk_label_set_xalign(label: Ptr, xalign: f32);
    fn gtk_widget_set_margin_end(widget: Ptr, margin: i32);
}

/// GTK renames the style node of a radio button that draws no indicator.
const NODE: &str = "button";

impl Host {
    /// The mark of a radio button, or the whole of a segment.
    pub(super) unsafe fn style_radio(&mut self, widget: Ptr, ui: &Ui, index: usize) {
        let painted = ui.is_segment(index).then(|| ui.painted(index)).flatten();
        let Some(painted) = painted else {
            return self.look_mark(widget, ui, index);
        };
        gtk_toggle_button_set_mode(widget, 0);
        self.look_node(widget, NODE, &painted);
        let label = gtk_bin_get_child(widget);
        gtk_label_set_xalign(label, 0.5);
        let [before, after] = painted.padding.map(|space| (space - 1).max(0));
        gtk_widget_set_margin_start(label, before);
        gtk_widget_set_margin_end(label, after);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
        fn gtk_toggle_button_get_mode(button: Ptr) -> i32;
        fn gtk_widget_get_accessible(widget: Ptr) -> Ptr;
        fn gtk_style_context_get_color(context: Ptr, state: u32, color: *mut [f64; 4]);
        fn gtk_style_context_get_state(context: Ptr) -> u32;
    }
    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_get_role(accessible: Ptr) -> i32;
        fn atk_role_get_name(role: i32) -> *const std::ffi::c_char;
    }

    #[test]
    fn a_segment_is_a_radio_button_without_its_indicator() {
        gtk_test(|| unsafe {
            assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
            let widget = choices::radio(c"A".as_ptr());
            gtk_toggle_button_set_mode(widget, 0);
            assert_eq!(gtk_toggle_button_get_mode(widget), 0);
            let role = atk_object_get_role(gtk_widget_get_accessible(widget));
            let name = std::ffi::CStr::from_ptr(atk_role_get_name(role));
            assert_eq!(name, c"radio button");
            let context = gtk_widget_get_style_context(widget);
            let provider = css_provider(&format!("{NODE} {{color:#ff0000;}}"));
            gtk_style_context_add_provider(context, provider, 800);
            let mut color = [0.; 4];
            let state = gtk_style_context_get_state(context);
            gtk_style_context_get_color(context, state, &mut color);
            assert_eq!(color, [1., 0., 0., 1.], "the look reaches the segment");
        });
        let mut ui = Ui::default();
        ui.segments(SegmentLook::default(), |ui| {
            ui.radio_group([0, 0, 240, 32], &[("a", "A"), ("b", "B")], "theme", "b");
        });
        assert!((0..ui.items.len()).all(|index| ui.is_segment(index)));
    }
}
