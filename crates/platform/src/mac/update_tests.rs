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

#[test]
fn shifted_passive_controls_reuse_their_views_and_show_the_new_content() {
    let scene = |next: bool| {
        let mut ui = Ui::default();
        ui.field([0, 0, 160, 32], "Edit", "edit", false);
        if next {
            ui.text([20, 114, 164, 24], "이름", Style::Body);
            ui.panel([17, 72, 138, 32], Fill::Rgb(0x649184), 6);
            ui.icon([10, 150, 24, 24], "folder", Style::Accent);
        } else {
            ui.panel([6, 44, 142, 29], Fill::Rgb(0x236144), 3);
            ui.icon([12, 90, 20, 20], "doc", Style::Body);
            ui.text([48, 91, 120, 22], "Title", Style::Body);
        }
        ui
    };
    scroll::tests::with_app(Box::new(Group(Rc::new(Cell::new(0)))), |run| {
        run(&mut |host| unsafe {
            host.mount(scene(false), false, false, false);
            let orig = host.views.clone();
            let created = host.created;
            let _: bool = msg_send![host.window,makeFirstResponder:orig[0]];
            for next in [true, false, true, false] {
                host.mount(scene(next), false, false, false);
                let (box_view, icon, label) = if next { (2, 3, 1) } else { (1, 2, 3) };
                assert_eq!(host.created, created);
                assert_eq!(host.views[box_view], orig[1]);
                assert_eq!(host.views[icon], orig[2]);
                assert_eq!(host.views[label], orig[3]);
                let field: Id = msg_send![host.window, firstResponder];
                assert_eq!(field, orig[0]);
                let list: Id = msg_send![host.root, subviews];
                for (i, &view) in host.views.iter().enumerate() {
                    let child: Id = msg_send![list,objectAtIndex:i];
                    assert_eq!(child, view);
                    if i == 0 {
                        continue;
                    }
                    let mut rect = appkit_frame(host.ui.items[i].rect, 300);
                    if i == label {
                        fit_label(&mut rect, &host.ui.items[i].text, Style::Body);
                    }
                    let actual: NSRect = msg_send![view, frame];
                    assert_eq!(actual, rect);
                }
                let value: *const NSString = msg_send![orig[3], accessibilityValue];
                assert_eq!((*value).to_string(), if next { "이름" } else { "Title" });
                let layer: Id = msg_send![orig[1], layer];
                let background: *const std::ffi::c_void = msg_send![layer, backgroundColor];
                let ink: Id = msg_send![class!(NSColor),colorWithCGColor:background];
                let expected = color(if next { 0x649184 } else { 0x236144 });
                let same: bool = msg_send![ink,isEqual:expected];
                assert!(same);
                let radius: f64 = msg_send![layer, cornerRadius];
                assert_eq!(radius, if next { 6. } else { 3. });
                let image: Id = msg_send![orig[2], image];
                let expected = items::symbol_image(if next { "folder" } else { "doc" }).unwrap();
                let same: bool = msg_send![image,isEqual:&*expected];
                assert!(same);
                let tint: Id = msg_send![orig[2], contentTintColor];
                let color = color(if next { Style::Accent } else { Style::Body }.rgb());
                let same: bool = msg_send![tint,isEqual:color];
                assert!(same);
            }
        });
    });
}

#[cfg(feature = "diagnostics")]
#[test]
fn fresh_label_measurement_skips_only_the_detached_label_pool() {
    scroll::tests::with_app(Box::new(Group(Rc::new(Cell::new(0)))), |run| {
        run(&mut |host| unsafe {
            host.detached = Default::default();
            host.detached.fresh_labels = true;
            let page = || {
                let mut ui = Ui::default();
                for i in 0..4 {
                    ui.text([0, i * 22, 110, 22], "한글", Style::Body);
                }
                ui
            };
            host.mount(page(), false, false, false);
            let initial = host.created;
            host.mount(page(), false, false, false);
            assert_eq!(host.created, initial);
            host.mount(Ui::default(), false, false, false);
            let created = host.created;
            host.mount(page(), false, false, false);
            assert_eq!(host.created - created, 4);
        });
    });
}

#[test]
fn transient_labels_keep_their_font_and_return_with_new_accessible_text() {
    let scene = |text: &str, style: Style, x: i32| {
        let mut ui = Ui::default();
        for y in [10, 42, 74] {
            ui.text([x, y, 160, 24], text, style);
        }
        ui
    };
    scroll::tests::with_app(Box::new(Group(Rc::new(Cell::new(0)))), |run| {
        run(&mut |host| unsafe {
            host.mount(scene("이전", Style::Body, 10), false, false, false);
            let before = host.views.clone();
            let _: bool = msg_send![host.window,makeFirstResponder:before[0]];
            host.mount(Ui::default(), false, false, false);
            for &label in &before[1..] {
                let string: *const NSString = msg_send![label, stringValue];
                assert!((*string).is_empty());
                let parent: Id = msg_send![label, superview];
                assert!(parent.is_null());
            }
            let created = host.created;
            let tint = Style::Body.colored(0x28518e);
            host.mount(scene("Next", tint, 16), false, false, false);
            assert_eq!(host.created - created, 1);
            assert!(!host.views.contains(&before[0]));
            for (i, &label) in host.views.iter().enumerate() {
                let name: *const NSString = msg_send![label, accessibilityValue];
                assert_eq!((*name).to_string(), "Next");
                let cell: Id = msg_send![label, cell];
                let ink: Id = msg_send![cell, textColor];
                let matches: bool = msg_send![ink,isEqual:color(tint.rgb())];
                assert!(matches);
                let layer: bool = msg_send![label, wantsLayer];
                assert!(layer);
                let bounds: NSRect = msg_send![label, frame];
                assert_eq!(bounds.origin.x, 16.);
                assert!(!host.views[..i].contains(&label));
            }
            host.mount(Ui::default(), false, false, false);
            let created = host.created;
            host.mount(scene("Title", Style::Title, 22), false, false, false);
            assert_eq!(host.created - created, 3);
        });
    });
}

#[test]
fn transient_labels_are_bounded_and_never_replace_rich_or_scrolled_text() {
    let page = |count| {
        let mut ui = Ui::default();
        for i in 0..count {
            ui.text([0, i * 24, 100, 24], format!("Row {i}"), Style::Body);
        }
        ui
    };
    scroll::tests::with_app(Box::new(Group(Rc::new(Cell::new(0)))), |run| {
        run(&mut |host| unsafe {
            host.mount(Ui::default(), false, false, false);
            host.detached = Default::default();
            host.mount(page(40), false, false, false);
            host.mount(Ui::default(), false, false, false);
            let created = host.created;
            host.mount(page(40), false, false, false);
            assert_eq!(host.created - created, 8);
            host.mount(Ui::default(), false, false, false);
            let created = host.created;
            let mut ui = page(3);
            ui.items[0].syntax = Some(vec![(0..3, Style::Muted)].into());
            ui.items[1].centered = true;
            ui.items[2].text = "First\nsecond".into();
            ui.scroll_area(
                [0, 80, 200, 100],
                "entries",
                ScrollAxes::Vertical,
                [200, 240],
                |ui, _| {
                    ui.text([0, 0, 140, 24], "Inside", Style::Body);
                },
            );
            host.mount(ui, false, false, false);
            assert_eq!(host.created - created, 4);
        });
    });
}

// A code block can shrink and grow without changing its scroll parent.
// Compare the new native values with freshly constructed controls.
#[test]
fn scrolled_captions_clear_old_text_and_rebuild_syntax_in_the_same_area() {
    let page = |area: &str, n: i32, next: bool| {
        let mut ui = Ui::default();
        ui.scroll_area(
            [30, 40, 300, 125],
            area,
            ScrollAxes::Vertical,
            [300, 600],
            |ui, [x, y, ..]| {
                for i in 0..n {
                    let top = y + i * 24;
                    let number = if next { i + 42 } else { i };
                    ui.text([x + 4, top, 24, 20], number.to_string(), Style::Muted);
                    let text = if next {
                        format!("let 한글 = {number};")
                    } else {
                        format!("fn 이전{number}()")
                    };
                    ui.text([x + 36, top, 210, 20], text, Style::Code);
                    if !next || i % 2 == 0 {
                        let token = if next {
                            (0..3, Style::Accent)
                        } else {
                            (0..2, Style::Muted)
                        };
                        ui.items.last_mut().unwrap().syntax = Some(vec![token].into());
                    }
                }
            },
        );
        ui
    };
    scroll::tests::with_app(Box::new(Group(Rc::new(Cell::new(0)))), |run| {
        run(&mut |host| unsafe {
            host.mount(page("code", 6, false), false, false, false);
            host.detached = Default::default();
            let old: Vec<_> = host
                .views
                .iter()
                .map(|&v| Retained::retain(v).unwrap())
                .collect();
            host.mount(page("code", 2, false), false, false, false);
            let count = host.created;
            for view in &old[4..] {
                let parent: Id = msg_send![&**view, superview];
                let text: *const NSString = msg_send![&**view, stringValue];
                assert!(parent.is_null() && (*text).is_empty());
            }
            host.mount(page("code", 6, true), false, false, false);
            assert_eq!(host.created, count);
            for (i, &view) in host.views.iter().enumerate() {
                assert!(!host.views[..i].contains(&view));
                let item = &host.ui.items[i];
                let Kind::Text(style) = item.kind else {
                    unreachable!()
                };
                let (rect, h) = scroll::placement(host.ui.place(i), host.app.size().1);
                let new =
                    static_text::create(item, style, host.ui.theme, appkit_frame(rect, h), false);
                let actual: NSRect = msg_send![view, frame];
                let expected: NSRect = msg_send![new, frame];
                assert_eq!(actual, expected);
                let name: *const NSString = msg_send![view, accessibilityValue];
                assert_eq!((*name).to_string(), item.text);
                let value: Id = msg_send![view, attributedStringValue];
                let expected: Id = msg_send![new, attributedStringValue];
                let same: bool = msg_send![value,isEqualToAttributedString:expected];
                assert!(same, "stale attributes for item {i}");
            }
            host.mount(page("code", 2, true), false, false, false);
            host.mount(page("other", 6, false), false, false, false);
            assert!(
                host.views
                    .iter()
                    .all(|&v| !old.iter().any(|o| Retained::as_ptr(o).cast_mut() == v))
            );
        });
    });
}
