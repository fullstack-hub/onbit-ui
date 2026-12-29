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

struct Files(Rc<Cell<u8>>);
impl Application for Files {
    fn title(&self) -> &str {
        "Files"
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
        use onbit_core::data::{Tree, TreeNode};
        let n = self.0.get();
        let mut ui = Ui::default();
        let expanded = if n == 2 {
            ["root".to_owned()].into()
        } else {
            Default::default()
        };
        ui.tree(
            [8, 8, if n == 0 { 340 } else { 260 }, 220],
            "Files",
            Tree {
                roots: vec![TreeNode {
                    key: "root".into(),
                    label: "Files".into(),
                    children: vec![TreeNode {
                        key: "item".into(),
                        label: if n == 4 { "Changed" } else { "Item" }.into(),
                        children: vec![],
                    }],
                }],
                expanded,
            },
            Action::message(()).id(if n == 5 { "reset" } else { "tree" }),
        );
        ui
    }
}

#[test]
fn tree_reuses_native_rows_for_resizing_and_expansion_only() {
    let page = Rc::new(Cell::new(0));
    scroll::tests::with_app(Box::new(Files(page.clone())), |run| {
        run(&mut |host| unsafe {
            let initial = host.created;
            let view = host.views[0];
            let outline: Id = msg_send![view, documentView];
            let entry: Id = msg_send![outline,itemAtRow:0_isize];
            // User changes to expansion survive an unrelated resize.
            let _: () = msg_send![outline,expandItem:entry];
            for (n, rows) in [(1, 2_isize), (2, 2), (3, 1), (2, 2), (3, 1)] {
                page.set(n);
                host.render();
                assert_eq!(host.created, initial);
                assert_eq!(host.views[0], view);
                let actual: Id = msg_send![view, documentView];
                assert_eq!(outline, actual);
                let current: Id = msg_send![outline,itemAtRow:0_isize];
                assert_eq!(entry, current);
                let count: isize = msg_send![outline, numberOfRows];
                assert_eq!(count, rows);
                let f: NSRect = msg_send![view, frame];
                assert_eq!(f.size.width, 260.);
                let clip: Id = msg_send![view, contentView];
                let bounds: NSRect = msg_send![clip, bounds];
                let row: NSRect = msg_send![outline, rectOfColumn:0_isize];
                assert_eq!(row.size.width, bounds.size.width);
            }
            for n in [4, 3, 5] {
                let before = host.created;
                page.set(n);
                host.render();
                assert_eq!(host.created, before + 1);
            }
        });
    });
}
