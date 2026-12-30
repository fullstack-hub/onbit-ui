use crate::Demo;
use onbit_ui::*;
const SOURCE: &str = include_str!("rows.rs");
pub const DEMOS: &[Demo] = &[demo!(
    "ui.rows",
    "Row List",
    "Select, move through and drag 10,000 rows of any height.",
    row_list
)];

fn row_list(ui: &mut Ui, s: &State) {
    // The application keeps the list between renders. A new one shows the start.
    let list = configured(file_rows(), s);
    draw_rows(ui, &list, s);
}

/// Every third row has two lines. Keep the data across settings changes.
pub(super) fn file_rows() -> collections::RowList {
    let mut list = collections::RowList::new("files")
        .label("Files")
        .draggable(true);
    list.set_rows((0..10_000).map(|i| (i.to_string(), if i % 3 == 0 { 52 } else { 34 })));
    list
}

pub(super) fn configured(rows: collections::RowList, s: &State) -> collections::RowList {
    let mode = if s.on("setting.1") {
        DropMode::Onto
    } else {
        DropMode::Between
    };
    let mut list = rows.multiple(!s.on("setting.0")).drop_mode(mode);
    list.select(["1", "2"]);
    list
}

/// Call this from `Application::render`.
pub(super) fn draw_rows(ui: &mut Ui, list: &collections::RowList, s: &State) {
    let folders = s.on("setting.1");
    let width = if s.on("alternate") { 332 } else { 460 };
    ui.flow().w(width).h(224).center().children(|col| {
        col.slot(width, 200, |ui, rect| {
            list.show(ui, rect, |ui, [x, y, w, h], row| {
                let kind = if folders { "Folder" } else { "File" };
                let name = format!("{kind} {}", row.index + 1);
                ui.text([x + 12, y + 6, w - 24, 20], &name, Style::Body);
                if h > 40 {
                    ui.text([x + 12, y + 28, w - 24, 18], "Changed today", Style::Muted);
                }
                name
            });
        });
    });
}

/// Call this from `Application::dispatch`. Also forward `scrolled`,
/// `take_scroll_request`, `wants_animation_frames` and `animation_frame` to the
/// list.
pub(super) fn rows_action(
    list: &mut collections::RowList,
    state: &mut State,
    action: &Action,
) -> bool {
    let response = list.dispatch(action);
    report_rows(list, state, response.event);
    response.handled
}

/// Call this from `Application::window_event`, with `observes_window_events`
/// true, and render when it returns true.
pub(super) fn rows_key(
    list: &mut collections::RowList,
    state: &mut State,
    event: &WindowEvent,
) -> bool {
    let response = list.window_event(event);
    report_rows(list, state, response.event);
    response.handled
}

fn report_rows(list: &collections::RowList, state: &mut State, event: Option<RowEvent>) {
    let Some(event) = event else {
        return;
    };
    state.status = match event {
        RowEvent::Selection => format!("{} selected", list.selection().len()),
        RowEvent::Activate(row) => format!("Opened row {row}"),
        RowEvent::Drag { keys, .. } => format!("Dragging {} rows", keys.len()),
        RowEvent::Drop { target, .. } => match target {
            Some(DropTarget::On(row)) => format!("Dropped onto row {row}"),
            Some(DropTarget::Before(Some(row))) => format!("Dropped before row {row}"),
            Some(DropTarget::Before(None)) => "Dropped at the end".into(),
            None => "Nothing to drop onto".into(),
        },
        RowEvent::DragCancelled => "Drag cancelled".into(),
    };
}

pub(super) fn settings(id: &str) -> &'static [&'static str] {
    match id {
        "ui.rows" => &["Single selection", "Drop onto rows"],
        _ => &[],
    }
}
