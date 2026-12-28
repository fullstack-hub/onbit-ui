use super::*;
use std::{cell::Cell, rc::Rc};

struct Controls(Rc<Cell<i32>>);
impl Application for Controls {
    fn title(&self) -> &str {
        "Updates"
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
        let n = self.0.get();
        let mut ui = Ui::default();
        for (i, style) in [
            Button::Normal,
            Button::Primary,
            Button::Row,
            Button::Plain,
            Button::Danger,
        ]
        .into_iter()
        .enumerate()
        {
            ui.button(
                [n, i as i32 * 34, 180, 32],
                format!("항목 {n}"),
                Action::message(n).id(format!("b{i}")),
                style,
            );
        }
        ui.text([n, 180, 160, 30], format!("Value {n}"), Style::Body);
        ui.panel([n, 220, 90 + n, 10], Fill::Blue, 2);
        ui.progress([n, 240, 100, 12], f64::from(n) / 100.);
        ui.field([200, 42, 180, 34], "Edit", "edit", false);
        for title in if n % 2 == 0 { ["A", "B"] } else { ["B", "A"] } {
            ui.text([220, 180, 120, 24], title, Style::Body);
        }
        ui
    }
}
#[test]
fn repeated_value_and_layout_updates_keep_controls() {
    let value = Rc::new(Cell::new(0));
    scroll::tests::with_app(Box::new(Controls(value.clone())), |run| {
        run(&mut |host| unsafe {
            let before = host.created;
            let views = host.views.clone();
            for n in 1..=20 {
                value.set(n);
                host.render();
                assert_eq!(host.created, before);
                assert_eq!(host.views[..9], views[..9]);
                assert_eq!(host.views[9], views[9 + n as usize % 2]);
                assert_eq!(host.views[10], views[10 - n as usize % 2]);
                for &view in &views[..5] {
                    let label: *const NSString = msg_send![view, accessibilityLabel];
                    assert_eq!((*label).to_string(), format!("항목 {n}"));
                    let title: *const NSString = msg_send![view, title];
                    assert_eq!((*title).to_string().trim(), format!("항목 {n}"));
                }
                assert_eq!(host.ui.items[0].handler.get::<i32>(), Some(&n));
                let rect: NSRect = msg_send![views[6], frame];
                assert_eq!(rect, appkit_frame([n, 220, 90 + n, 10], 300));
            }
        });
    });
}
