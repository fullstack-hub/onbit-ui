use crate::Demo;
use naru_ui::{State, Ui};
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
        .p(16)
        .gap(if s.on("alternate") { 4 } else { 12 })
        .children(|col| {
            col.heading("Profile");
            col.body("Enter your name and save the changes.");
            col.field("Name", "layout.name");
            col.button("Save", "show:Saved").primary();
        });
}
fn row(ui: &mut Ui, s: &State) {
    ui.flow()
        .row()
        .w(540)
        .h(155)
        .center()
        .p(16)
        .gap(if s.on("alternate") { 4 } else { 12 })
        .children(|row| {
            row.button("One", "show:One");
            row.button("Two", "show:Two");
            row.button("Three", "show:Three").primary();
            row.button("Four", "show:Four");
        });
}
