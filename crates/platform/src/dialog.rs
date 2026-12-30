//! One file dialog per window, from the request to its result.
use crate::windows_state::Field;
use onbit_core::{Application, FileDialog};
use std::{cell::RefCell, path::PathBuf};

pub(crate) type Outcome = Result<Option<Vec<PathBuf>>, String>;

#[derive(Default)]
pub(crate) struct Slot {
    open: Option<FileDialog>,
    closed: bool,
}

const DIALOG: Field<RefCell<Slot>> = Field::new(|state| &state.dialog);

fn valid_extensions(request: &FileDialog) -> bool {
    request.file_types().iter().all(|ext| {
        !ext.is_empty()
            && ext
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '+'))
    })
}

// Native pickers can accept typed paths that bypass the visible filter.
fn filtered(request: &FileDialog, outcome: Outcome) -> Outcome {
    let types = request.file_types();
    if !types.is_empty()
        && let Ok(Some(paths)) = &outcome
    {
        for path in paths {
            if request.kind.selects().1 && path.is_dir() {
                continue;
            }
            if !path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| types.iter().any(|t| ext.eq_ignore_ascii_case(t)))
            {
                return Err(format!(
                    "Expected a file with extension {}",
                    types.join(", ")
                ));
            }
        }
    }
    outcome
}

/// Take a new request after a render. True asks the backend to open [`open`]
/// after returning to the event loop.
pub(crate) fn take(model: &mut dyn Application) -> bool {
    if DIALOG.with(|slot| {
        let slot = slot.borrow();
        slot.closed || slot.open.is_some()
    }) {
        return false;
    }
    let Some(request) = model.take_file_dialog_request() else {
        return false;
    };
    if !valid_extensions(&request) {
        model.file_dialog_finished(&request, Err("Invalid file extension".into()));
        return false;
    }
    DIALOG.with(|slot| slot.borrow_mut().open = Some(request));
    true
}

/// The request waiting for its result.
pub(crate) fn open() -> Option<FileDialog> {
    DIALOG.with(|slot| slot.borrow().open.clone())
}

/// Deliver the result once. False after the window closed.
pub(crate) fn finish(model: &mut dyn Application, outcome: Outcome) -> bool {
    let Some(request) = DIALOG.with(|slot| slot.borrow_mut().open.take()) else {
        return false;
    };
    model.file_dialog_finished(&request, filtered(&request, outcome));
    true
}

/// The window is closing. Later results are discarded.
pub(crate) fn close() {
    DIALOG.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.closed = true;
        slot.open = None;
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::WINDOWS;
    use onbit_core::{Action, Ui};

    #[derive(Default)]
    struct Model {
        requests: Vec<FileDialog>,
        results: Vec<(FileDialog, Outcome)>,
    }
    impl Application for Model {
        fn take_file_dialog_request(&mut self) -> Option<FileDialog> {
            self.requests.pop()
        }
        fn file_dialog_finished(&mut self, dialog: &FileDialog, result: Outcome) {
            self.results.push((dialog.clone(), result));
        }
        fn title(&self) -> &str {
            ""
        }
        fn size(&self) -> (i32, i32) {
            (800, 600)
        }
        fn render(&self) -> Ui {
            Ui::default()
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
    }

    #[test]
    fn one_dialog_at_a_time_and_no_result_after_close() {
        WINDOWS.with(|windows| {
            let ids = [windows.insert(), windows.insert()];
            let mut model = Model {
                requests: vec![FileDialog::save(), FileDialog::folder()],
                ..Model::default()
            };
            windows.scope(ids[0], || {
                assert!(take(&mut model));
                assert!(!take(&mut model));
                assert_eq!(open(), Some(FileDialog::folder()));
            });
            // Another window has its own dialog.
            windows.scope(ids[1], || assert_eq!(open(), None));
            windows.scope(ids[0], || {
                assert!(finish(&mut model, Ok(None)));
                assert!(!finish(&mut model, Ok(None)));
                assert!(take(&mut model));
                close();
                assert!(!finish(&mut model, Ok(None)));
                model.requests.push(FileDialog::open_file());
                assert!(!take(&mut model));
            });
            assert_eq!(model.results, [(FileDialog::folder(), Ok(None))]);
            for id in ids {
                windows.remove(id);
            }
        });
    }
}

#[test]
fn file_filter_checks_all_results_and_preserves_cancellation() {
    let dialog = FileDialog::open_files().extensions(&["png"]);
    assert!(valid_extensions(&dialog));
    assert!(!valid_extensions(
        &FileDialog::open_file().extensions(&["png;*"])
    ));
    assert_eq!(filtered(&dialog, Ok(None)), Ok(None));
    assert!(filtered(&dialog, Ok(Some(vec!["a.PNG".into()]))).is_ok());
    assert!(filtered(&dialog, Ok(Some(vec!["a.png".into(), "b.png.exe".into()]))).is_err());
    assert!(filtered(&dialog, Ok(Some(vec!["a".into()]))).is_err());
}
