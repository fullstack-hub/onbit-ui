//! Leaves of the window and of the widgets in it.
use super::*;
use std::{cell::Cell, rc::Rc};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_new(kind: i32) -> Ptr;
    fn gdk_event_free(event: Ptr);
}

struct Model(Rc<Cell<u32>>);
impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        if let WindowEvent::Pointer {
            kind: PointerKind::Leave,
            ..
        } = event
        {
            self.0.set(self.0.get() + 1);
        }
        false
    }
    fn title(&self) -> &str {
        "Leave"
    }
    fn size(&self) -> (i32, i32) {
        (320, 200)
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        Ui::default()
    }
}

#[test]
fn entering_a_widget_does_not_leave_the_window() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
        let leaves = Rc::new(Cell::new(0));
        let window = insert_window(Box::new(Model(leaves.clone())), false);
        gtk_widget_show_all(window);
        let id = WINDOWS
            .with(|windows| windows.id_for_native(window as usize))
            .expect("window");
        let send = |detail: i32| {
            leaves.set(0);
            in_window(id, || {
                let event = gdk_event_new(11);
                let crossing = &mut *event.cast::<Crossing>();
                crossing.window = g_object_ref(gtk_widget_get_window(window));
                crossing.detail = detail;
                route(event);
                gdk_event_free(event);
            })
            .expect("scope");
            leaves.get()
        };
        // GdkNotifyType: ancestor, virtual, nonlinear and nonlinear virtual go
        // out of the window. Inferior goes to a widget in it.
        assert_eq!([0, 1, 3, 4].map(send), [1; 4]);
        assert_eq!(send(2), 0);
        gtk_widget_destroy(window);
    });
}
