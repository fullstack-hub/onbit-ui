//! ATK attributes of surfaces, and spoken live regions.
//!
//! The drawing area has no ATK text or value interface, so the value is its
//! description. Live regions use the `notification` signal of ATK 2.50, or the
//! `announcement` signal of ATK 2.46, which has no politeness. Older ATK has
//! neither, and nothing is spoken.
use super::*;
use std::ffi::c_char;

#[link(name = "atk-1.0")]
unsafe extern "C" {
    fn atk_object_get_type() -> usize;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_signal_lookup(name: *const c_char, object_type: usize) -> u32;
    fn g_signal_emit_by_name(object: Ptr, detailed_signal: *const c_char, ...);
}

pub(super) unsafe fn sync(window: Ptr, ui: &Ui) {
    let (surfaces, regions) = crate::accessibility::plan(ui);
    for surface in surfaces {
        let NativeHandle::Gtk(area) = surface.handle else {
            continue;
        };
        let accessible = gtk_widget_get_accessible(area.as_ptr().cast());
        if accessible.is_null() {
            continue;
        }
        let description = surface.description.as_ref();
        let role = match description.map(|d| d.role) {
            Some(SurfaceRole::Image) => c"image",
            Some(SurfaceRole::Group) => c"grouping",
            Some(SurfaceRole::TextArea) => c"text",
            None => c"drawing area",
        };
        atk_object_set_role(accessible, atk_role_for_name(role.as_ptr()));
        atk_object_set_name(accessible, c(description.map_or("", |d| &d.label)).as_ptr());
        let value = c(description.map_or("", |d| &d.value));
        atk_object_set_description(accessible, value.as_ptr());
    }
    for live in regions.current.iter().filter(|live| live.speak) {
        let accessible = gtk_widget_get_accessible(window);
        if accessible.is_null() {
            return;
        }
        let text = c(&live.region.text);
        // Signals exist once the class of an object is initialized.
        if g_signal_lookup(c"notification".as_ptr(), atk_object_get_type()) != 0 {
            // ATK_LIVE_POLITE and ATK_LIVE_ASSERTIVE.
            let politeness: i32 = match live.region.politeness {
                Politeness::Polite => 1,
                Politeness::Assertive => 2,
            };
            g_signal_emit_by_name(
                accessible,
                c"notification".as_ptr(),
                text.as_ptr(),
                politeness,
            );
        } else if g_signal_lookup(c"announcement".as_ptr(), atk_object_get_type()) != 0 {
            g_signal_emit_by_name(accessible, c"announcement".as_ptr(), text.as_ptr());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    #[link(name = "gtk-3")]
    unsafe extern "C" {
        fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
    }
    #[link(name = "atk-1.0")]
    unsafe extern "C" {
        fn atk_object_get_name(object: Ptr) -> *const c_char;
        fn atk_object_get_description(object: Ptr) -> *const c_char;
        fn atk_object_get_role(object: Ptr) -> i32;
        fn atk_role_get_name(role: i32) -> *const c_char;
    }

    type Screen = Rc<RefCell<(String, String, Politeness)>>;

    struct Model(Screen, Rc<Cell<Ptr>>);
    impl Application for Model {
        fn native_surface(&mut self, _: &str, handle: NativeHandle, _: SurfaceEvent) {
            if let NativeHandle::Gtk(area) = handle {
                self.1.set(area.as_ptr().cast());
            }
        }
        fn title(&self) -> &str {
            "Accessibility"
        }
        fn size(&self) -> (i32, i32) {
            (400, 300)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            let (value, status, politeness) = &*self.0.borrow();
            let mut ui = Ui::default();
            ui.native_surface([0, 0, 200, 100], "grid");
            ui.surface_accessibility("grid", SurfaceRole::TextArea, "Screen", value);
            ui.live_region("status", status, *politeness);
            ui
        }
    }

    thread_local! {
        static HEARD: RefCell<Vec<(String, i32)>> = const { RefCell::new(Vec::new()) };
    }

    unsafe fn text(value: *const c_char) -> String {
        if value.is_null() {
            return String::new();
        }
        CStr::from_ptr(value).to_string_lossy().into_owned()
    }

    unsafe extern "C" fn notification(_: Ptr, message: *const c_char, politeness: i32, _: Ptr) {
        HEARD.with_borrow_mut(|heard| heard.push((text(message), politeness)));
    }

    unsafe extern "C" fn announcement(_: Ptr, message: *const c_char, _: Ptr) {
        HEARD.with_borrow_mut(|heard| heard.push((text(message), 0)));
    }

    unsafe fn read(widget: Ptr) -> [String; 3] {
        let object = gtk_widget_get_accessible(widget);
        [
            text(atk_role_get_name(atk_object_get_role(object))),
            text(atk_object_get_name(object)),
            text(atk_object_get_description(object)),
        ]
    }

    #[test]
    fn a_surface_is_read_and_a_live_region_speaks_once() {
        gtk_test(|| {
            unsafe {
                assert_ne!(
                    gtk_init_check(null_mut(), null_mut()),
                    0,
                    "no display: run this test inside a desktop session"
                );
                let screen: Screen = Rc::new(RefCell::new((
                    "$ ls".into(),
                    "Connected".into(),
                    Politeness::Polite,
                )));
                let area = Rc::new(Cell::new(null_mut()));
                let window = insert_window(Box::new(Model(screen.clone(), area.clone())), false);
                let render = || {
                    let id = WINDOWS.with(|windows| windows.id_for_native(window as usize));
                    in_window(id.expect("window"), || {
                        HOST.with(|slot| slot.borrow_mut().as_mut().expect("host").render())
                    })
                    .expect("window scope");
                };
                assert_eq!(read(area.get()), ["text", "Screen", "$ ls"]);

                // Listen from the second view on. The first one has spoken already.
                let top = gtk_widget_get_accessible(window);
                let politeness =
                    g_signal_lookup(c"notification".as_ptr(), atk_object_get_type()) != 0;
                let listens = politeness
                    || g_signal_lookup(c"announcement".as_ptr(), atk_object_get_type()) != 0;
                if politeness {
                    let callback = notification as *const c_void;
                    g_signal_connect_data(
                        top,
                        c"notification".as_ptr(),
                        callback,
                        null_mut(),
                        null_mut(),
                        0,
                    );
                } else if listens {
                    let callback = announcement as *const c_void;
                    g_signal_connect_data(
                        top,
                        c"announcement".as_ptr(),
                        callback,
                        null_mut(),
                        null_mut(),
                        0,
                    );
                }
                render();
                assert!(HEARD.take().is_empty());
                *screen.borrow_mut() = ("$ pwd".into(), "Lost".into(), Politeness::Assertive);
                render();
                render();
                assert_eq!(read(area.get()), ["text", "Screen", "$ pwd"]);
                let heard = HEARD.take();
                if listens {
                    let level = if politeness { 2 } else { 0 };
                    assert_eq!(heard, [("Lost".to_owned(), level)]);
                } else {
                    assert!(heard.is_empty());
                }
                gtk_widget_destroy(window);
            }
        });
    }
}
