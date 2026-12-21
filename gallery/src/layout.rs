use crate::Demo;
use onbit_ui::{Action, State, Ui};
const SOURCE: &str = include_str!("layout.rs");
pub const DEMOS: &[Demo] = &[
    demo!(
        "ui.column",
        "Column Layout",
        "Stack controls vertically.",
        column
    ),
    demo!(
        "ui.row",
        "Row Layout",
        "Arrange controls in a wrapping row.",
        row
    ),
];
fn column(ui: &mut Ui, s: &State) {
    ui.flow()
        .col()
        .w(400)
        .h(232)
        .center()
        .py(16)
        .px(if s.on("setting.0") { 32 } else { 16 })
        .gap(if s.on("alternate") { 4 } else { 12 })
        .children(|col| {
            col.heading("Profile");
            col.body("Update your display name.");
            col.field("Display name", "layout.name")
                .on_submit(|s| s.status = "Input committed".into());
            col.button("Save").primary().action(Action::status("Saved"));
        });
}
fn row(ui: &mut Ui, s: &State) {
    ui.flow()
        .row()
        .w(540)
        .h(155)
        .center()
        .py(16)
        .px(if s.on("setting.0") { 32 } else { 16 })
        .gap(if s.on("alternate") { 4 } else { 12 })
        .children(|row| {
            row.button("Back").action(Action::status("One"));
            row.button("Save draft").action(Action::status("Two"));
            row.button("Continue")
                .primary()
                .action(Action::status("Three"));
            row.button("Cancel").action(Action::status("Four"));
        });
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.column" | "ui.row" => &["Wide padding"],
        _ => &[],
    }
}
