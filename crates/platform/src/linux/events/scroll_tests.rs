//! Scroll events of a stepped wheel, a smooth wheel and a touchpad.
use super::*;
use std::{cell::RefCell, rc::Rc};

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
}
#[link(name = "gdk-3")]
unsafe extern "C" {
    fn gdk_event_new(kind: i32) -> Ptr;
    fn gdk_event_free(event: Ptr);
}

/// `GdkEventScroll`.
#[repr(C)]
struct Scroll {
    kind: i32,
    window: Ptr,
    send_event: i8,
    time: u32,
    x: f64,
    y: f64,
    state: u32,
    direction: i32,
    device: Ptr,
    x_root: f64,
    y_root: f64,
    delta_x: f64,
    delta_y: f64,
    is_stop: u32,
}

/// GDK_SCROLL_SMOOTH
const SMOOTH: i32 = 4;

type Seen = Rc<RefCell<Vec<(f64, f64, bool)>>>;

struct Model(Seen);
impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        if let WindowEvent::Pointer {
            kind: PointerKind::Scroll { dx, dy, lines },
            ..
        } = event
        {
            self.0.borrow_mut().push((dx, dy, lines));
        }
        false
    }
    fn title(&self) -> &str {
        "Wheel"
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
fn every_wheel_reports_its_direction_and_amount() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "no display");
        let seen = Seen::default();
        let window = insert_window(Box::new(Model(seen.clone())), false);
        gtk_widget_show_all(window);
        let id = WINDOWS
            .with(|windows| windows.id_for_native(window as usize))
            .expect("window");
        // The direction, or the deltas of a smooth event.
        let send = |direction: i32, delta_x: f64, delta_y: f64| {
            seen.borrow_mut().clear();
            in_window(id, || {
                let event = gdk_event_new(31);
                let scroll = &mut *event.cast::<Scroll>();
                scroll.window = g_object_ref(gtk_widget_get_window(window));
                (scroll.direction, scroll.delta_x, scroll.delta_y) = (direction, delta_x, delta_y);
                route(event);
                let steps = scroll_steps(event);
                gdk_event_free(event);
                steps
            })
            .expect("scope")
        };
        for (event, steps) in [
            // A stepped wheel.
            ((0, 0., 0.), (0., -1.)),
            ((1, 0., 0.), (0., 1.)),
            ((2, 0., 0.), (-1., 0.)),
            ((3, 0., 0.), (1., 0.)),
            // A smooth wheel or a touchpad.
            ((SMOOTH, 0., 1.), (0., 1.)),
            ((SMOOTH, 0., -0.25), (0., -0.25)),
            ((SMOOTH, 1.5, 0.), (1.5, 0.)),
        ] {
            let (direction, dx, dy) = event;
            assert_eq!(send(direction, dx, dy), Some(steps), "{event:?}");
            assert_eq!(*seen.borrow(), [(steps.0, steps.1, true)], "{event:?}");
        }
        // The end of a touchpad gesture moves nothing.
        assert_eq!(send(SMOOTH, 0., 0.), None);
        assert_eq!(*seen.borrow(), []);
        gtk_widget_destroy(window);
    });
}
