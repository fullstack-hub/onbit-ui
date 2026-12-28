//! Extended title bar frames of hidden windows.
use super::*;
use onbit_core::TitleBar;

struct Model;
impl Application for Model {
    fn observes_window_events(&self) -> bool {
        true
    }
    fn initially_visible(&self) -> bool {
        false
    }
    fn title_bar(&self) -> Option<TitleBar> {
        Some(TitleBar::new(40))
    }
    fn title(&self) -> &str {
        "Title bar"
    }
    fn size(&self) -> (i32, i32) {
        (480, 320)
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
fn a_new_window_has_no_system_caption() {
    with_window(Model, false, |hwnd| unsafe {
        let mut window = RECT::default();
        GetWindowRect(hwnd, &mut window);
        let mut client = POINT::default();
        ClientToScreen(hwnd, &mut client);
        assert_eq!(client.y - window.top, 0, "caption above the content");
        assert!(client.x > window.left, "resize borders remain");
    });
}
