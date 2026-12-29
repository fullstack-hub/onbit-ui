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

struct Group(Rc<Cell<usize>>);
impl Application for Group {
    fn title(&self) -> &str {
        "Group"
    }
    fn size(&self) -> (i32, i32) {
        (400, 300)
    }
    fn value(&self, _: &str) -> &str {
        "편집"
    }
    fn edit(&mut self, _: &str, _: String) {}
    fn dispatch(&mut self, _: &Action) {}
    fn system_window_appearance(&self) -> bool {
        true
    }
    fn render(&self) -> Ui {
        let n = self.0.get();
        let mut ui = Ui::default();
        ui.field([0, 0, 160, 30], "Edit", "edit", false);
        for i in 0..n {
            let label = format!("Choice {i}");
            ui.button(
                [0, 40 + 30 * i as i32, 180, 28],
                &label,
                Action::message(i).id(format!("{n}/{i}")),
                Button::Plain,
            );
        }
        ui.text([0, 270, 240, 25], "Status", Style::Body);
        ui.apply_theme(if n.is_multiple_of(2) {
            Theme::Light
        } else {
            Theme::Dark
        });
        ui
    }
}

#[test]
fn changing_sibling_groups_preserves_native_order_and_field_focus() {
    let size = Rc::new(Cell::new(2));
    scroll::tests::with_app(Box::new(Group(size.clone())), |run| {
        run(&mut |host| unsafe {
            let field = host.views[0];
            let _: bool = msg_send![host.window,makeFirstResponder:field];
            for n in [5, 3, 7, 0, 6, 1, 2] {
                size.set(n);
                host.render();
                let list: Id = msg_send![host.root, subviews];
                let count: usize = msg_send![list, count];
                assert_eq!(count, n + 2);
                for (i, &view) in host.views.iter().enumerate() {
                    let actual: Id = msg_send![list,objectAtIndex:i];
                    assert_eq!(view, actual);
                }
                let first: Id = msg_send![host.window, firstResponder];
                assert_eq!(first, field);
                assert_eq!(host.views[0], field);
                let value: *const NSString = msg_send![field, stringValue];
                assert_eq!((*value).to_string(), "편집");
                let pinned: Id = msg_send![host.root, appearance];
                let name: *const NSString = msg_send![pinned, name];
                assert_eq!(
                    (*name).to_string(),
                    if n.is_multiple_of(2) {
                        "NSAppearanceNameAqua"
                    } else {
                        "NSAppearanceNameDarkAqua"
                    }
                );
            }
        });
    });
}
