use crate::Demo;
use onbit_ui::*;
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
    demo!(
        "ui.scroll",
        "Scroll Area",
        "Clip controls and scroll them with the platform's own bars.",
        scroll
    ),
];
fn column(ui: &mut Ui, s: &State) {
    onbit_ui::forms::Flow::new(400, 232)
        .centered(true)
        .padding_y(16)
        .padding_x(if s.on("setting.0") { 32 } else { 16 })
        .gap(if s.on("alternate") { 4 } else { 12 })
        .show(ui, |col| {
            col.heading("Profile");
            col.body("Update your display name.");
            col.field("Display name", "layout.name")
                .on_submit(|s| s.status = "Input committed".into());
            col.button("Save").primary().action(Action::status("Saved"));
        });
}
fn row(ui: &mut Ui, s: &State) {
    onbit_ui::forms::Flow::new(540, 155)
        .horizontal(true)
        .centered(true)
        .padding_y(16)
        .padding_x(if s.on("setting.0") { 32 } else { 16 })
        .gap(if s.on("alternate") { 4 } else { 12 })
        .show(ui, |row| {
            row.button("Back").action(Action::status("One"));
            row.button("Save draft").action(Action::status("Two"));
            row.button("Continue")
                .primary()
                .action(Action::status("Three"));
            row.button("Cancel").action(Action::status("Four"));
        });
}
fn task_viewport(s: &State) -> [i32; 2] {
    [480, if s.on("setting.0") { 144 } else { 184 }]
}

// Reset may keep the same viewport and receive no scroll notification.
fn first_tasks(s: &State) -> String {
    let [w, h] = task_viewport(s);
    let (length, step) = if s.on("alternate") { (w, 192) } else { (h, 48) };
    format!("Tasks 1 to {} of 12", (length + step - 1) / step)
}

fn scroll(ui: &mut Ui, s: &State) {
    let across = s.on("alternate");
    let [width, height] = task_viewport(s);
    ui.flow().w(width).h(height + 44).center().children(|col| {
        col.slot(width, height + 44, |ui, [x, y, w, _]| {
            let shown = match s.get("scroll.visible") {
                "" => first_tasks(s),
                range => range.to_owned(),
            };
            ui.text([x, y, 200, 32], shown, Style::Body);
            let tips = s.on("setting.2");
            let tip = |text: &'static str| if tips { text } else { "" };
            // requested_focus returns this to the application.
            let name = FocusRequest::new("scroll.task.12").select_all();
            let edit = Action::message(name).id("focus-last");
            ui.tooltip(tip("Scroll to the last name and select it"), |ui| {
                ui.button([x + w - 244, y, 80, 32], "Focus 12", edit, Button::Normal);
            });
            let first = Action::message(ScrollRequest::to("tasks", 0., 0.)).id("show-first");
            ui.tooltip(tip("Scroll to the first task"), |ui| {
                ui.button([x + w - 160, y, 76, 32], "First", first, Button::Normal);
            });
            let last = Action::message(ScrollRequest::item("tasks", "done-12")).id("show-last");
            ui.tooltip(tip("Scroll to the last task"), |ui| {
                ui.button([x + w - 76, y, 76, 32], "Last", last, Button::Normal);
            });
            let (axes, content) = if across {
                (ScrollAxes::Horizontal, [12 * 192 - 8, 0])
            } else {
                (ScrollAxes::Vertical, [0, 12 * 48 - 8])
            };
            controls::ScrollArea::new()
                .axes(axes)
                .gutter(if s.on("setting.1") { 32 } else { 18 })
                .show(
                    ui,
                    [x, y + 44, w, height],
                    "tasks",
                    content,
                    |ui, [x, y, w, h]| {
                        for i in 0..12 {
                            task(
                                ui,
                                if across {
                                    [x + i * 192, y, 184, h]
                                } else {
                                    [x, y + i * 48, w, 40]
                                },
                                across,
                                i + 1,
                                tips,
                            );
                        }
                    },
                );
        });
    });
}

fn task(ui: &mut Ui, [x, y, w, h]: [i32; 4], card: bool, number: i32, tips: bool) {
    ui.panel([x, y, w, h], Fill::Card, 8);
    let note = if tips {
        format!("Note for task {number}")
    } else {
        String::new()
    };
    ui.tooltip(note, |ui| {
        ui.icon([x + 12, y + 12, 16, 16], Icon::Document, Style::Accent);
    });
    ui.text(
        [x + 36, y + 8, 60, 24],
        format!("Task {number}"),
        Style::Body,
    );
    let (field, button) = if card {
        ([x + 12, y + 40, w - 24, 32], [x + 12, y + 80, 72, 32])
    } else {
        ([x + 100, y + 4, w - 188, 32], [x + w - 80, y + 4, 72, 32])
    };
    ui.field(field, "Name", &format!("scroll.task.{number}"), false);
    let done = Action::status(format!("Task {number} done")).id(format!("done-{number}"));
    ui.button(button, "Done", done, Button::Normal);
}

pub(super) fn requested_scroll(event: &Action) -> Option<ScrollRequest> {
    // In Application::dispatch, keep the request and return it once from
    // Application::take_scroll_request.
    event.get::<ScrollRequest>().cloned()
}

pub(super) fn requested_focus(event: &Action) -> Option<FocusRequest> {
    // In Application::dispatch, keep the request and return it once from
    // Application::take_focus_request.
    event.get::<FocusRequest>().cloned()
}

pub(super) fn visible_tasks(s: &mut State, position: ScrollPosition) -> bool {
    // Return this from Application::scrolled. Only another range needs a render.
    let [x, y, w, h] = position.visible();
    let (start, length, step) = if position.content[0] > position.content[1] {
        (x, w, 192)
    } else {
        (y, h, 48)
    };
    let first = start / step + 1;
    let last = ((start + length - 1) / step + 1).min(12);
    let range = format!("Tasks {first} to {last} of 12");
    let previous = s.get("scroll.visible");
    if previous == range {
        return false;
    }
    // The initial range is already on screen. Remember the native report
    // so a later resize can still change it.
    let changed = !previous.is_empty() || first_tasks(s) != range;
    s.set("scroll.visible", range);
    changed
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.column" | "ui.row" => &["Wide padding"],
        "ui.scroll" => &["Small area", "Wide bars", "Tooltips"],
        _ => &[],
    }
}
