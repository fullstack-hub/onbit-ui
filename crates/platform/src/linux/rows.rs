//! Accessibility roles of a row list. The names of its rows say their place,
//! the count and the selection.
use super::*;
use onbit_core::Gesture;

#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_role_for_name(name: Str) -> i32;
    fn atk_object_set_role(object: Ptr, role: i32);
    fn atk_object_set_name(object: Ptr, name: Str);
}

unsafe fn set_role(widget: Ptr, role: &std::ffi::CStr) -> Ptr {
    let accessible = gtk_widget_get_accessible(widget);
    atk_object_set_role(accessible, atk_role_for_name(role.as_ptr()));
    accessible
}

/// `widgets` are those of the items of `ui`, in order.
pub(super) unsafe fn announce(ui: &Ui, areas: &[scroll::Area], widgets: &[Ptr]) {
    for (area, native) in ui.scrolls.iter().zip(areas) {
        for gesture in &ui.gestures[area.gestures.clone()] {
            let Gesture::Rows { label, rows, .. } = gesture else {
                continue;
            };
            let list = set_role(native.overlay, c"list");
            atk_object_set_name(list, c(label).as_ptr());
            for item in area.items.clone() {
                if rows.contains(&ui.items[item].action) {
                    set_role(widgets[item], c"list item");
                }
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::surface_order::{open_offscreen, paint, with_host};
    use super::*;
    use onbit_core::{RowList, ScrollPosition, Style};

    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_get_role(object: Ptr) -> i32;
    }
    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_widget_translate_coordinates(
            from: Ptr,
            to: Ptr,
            x: i32,
            y: i32,
            left: *mut i32,
            top: *mut i32,
        ) -> i32;
    }

    struct Model(RowList);
    impl Application for Model {
        fn title(&self) -> &str {
            "Rows"
        }
        fn size(&self) -> (i32, i32) {
            super::surface_order::SIZE
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn scrolled(&mut self, area: &str, position: ScrollPosition) -> bool {
            self.0.scrolled(area, position)
        }
        fn render(&self) -> Ui {
            let mut ui = Ui::default();
            self.0.show(&mut ui, [20, 40, 200, 100], |ui, rect, row| {
                ui.text(rect, row.key, Style::Body);
                row.key.to_owned()
            });
            ui
        }
    }

    pub(in super::super) unsafe fn long_lists_mount_the_rows_in_view() {
        let mut list = RowList::new("files");
        list.set_rows((0..10_000).map(|i| (i.to_string(), 30)));
        let window = insert_window(Box::new(Model(list)), false);
        let offscreen = open_offscreen(window);
        let _ = paint(window, offscreen, "rows");
        // Four rows in view and four after them, each a button and a label.
        let area = with_host(window, |h| {
            assert_eq!(h.widgets.len(), 16);
            let list = gtk_widget_get_accessible(h.areas[0].overlay);
            assert_eq!(
                atk_object_get_role(list),
                atk_role_for_name(c"list".as_ptr())
            );
            h.areas[0]
        });
        area.move_to([0., 150_000.]);
        let _ = paint(window, offscreen, "rows far down");
        with_host(window, |h| {
            assert_eq!(h.widgets.len(), 24);
            assert_eq!(h.ui.scrolls[0].offset, [0., 150_000.]);
            let (mut x, mut y) = (0, 0);
            let row = h.widgets[8];
            gtk_widget_translate_coordinates(row, h.overlay, 0, 0, &mut x, &mut y);
            assert_eq!((x, y), (20, 42));
            let item = gtk_widget_get_accessible(row);
            assert_eq!(
                atk_object_get_role(item),
                atk_role_for_name(c"list item".as_ptr())
            );
        });
        gtk_widget_destroy(offscreen);
        gtk_widget_destroy(window);
    }
}
