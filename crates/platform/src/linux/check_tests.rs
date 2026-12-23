//! A check box or radio button without a label fits a box of its mark's size.
use super::*;

#[link(name = "gtk-3")]
unsafe extern "C" {
    fn gtk_init_check(argc: Ptr, argv: Ptr) -> i32;
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_log_set_writer_func(
        writer: unsafe extern "C" fn(i32, Ptr, usize, Ptr) -> i32,
        data: Ptr,
        destroy: Option<unsafe extern "C" fn(Ptr)>,
    );
    fn g_log_writer_default(level: i32, fields: Ptr, count: usize, data: Ptr) -> i32;
}

static COMPLAINTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// GTK logs through the structured writer, which the log handlers do not see.
unsafe extern "C" fn count(level: i32, fields: Ptr, length: usize, data: Ptr) -> i32 {
    // G_LOG_LEVEL_CRITICAL.
    if level & 0b1000 != 0 {
        COMPLAINTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    g_log_writer_default(level, fields, length, data)
}

struct Model;
impl Application for Model {
    fn title(&self) -> &str {
        "Onbit check test"
    }
    fn size(&self) -> (i32, i32) {
        surface_order::SIZE
    }
    fn value(&self, _: &str) -> &str {
        ""
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn render(&self) -> Ui {
        let mut ui = Ui::default();
        for (row, on) in [false, true].into_iter().enumerate() {
            let y = row as i32 * 20;
            ui.check([0, y, 18, 18], "", Action::none().id(format!("c{row}")), on);
        }
        ui
    }
}

#[test]
fn a_bare_check_box_takes_a_small_box() {
    gtk_test(|| unsafe {
        assert_ne!(gtk_init_check(null_mut(), null_mut()), 0, "display");
        g_log_set_writer_func(count, null_mut(), None);
        let window = insert_window(Box::new(Model), false);
        let offscreen = surface_order::open_offscreen(window);
        let _pixels = surface_order::paint(window, offscreen, "checks");
        assert_eq!(COMPLAINTS.load(std::sync::atomic::Ordering::SeqCst), 0);
    });
}
