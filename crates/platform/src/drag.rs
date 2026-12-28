//! The order and acceptance of file drag events, shared by the backends.
use crate::windows_state::Field;
use onbit_core::{Application, FileDragEvent};
use std::{cell::RefCell, path::PathBuf, sync::Arc};

#[derive(Default)]
pub(crate) struct Tracker {
    active: Option<Active>,
}

struct Active {
    paths: Arc<[PathBuf]>,
    at: (f64, f64),
    accepted: bool,
}

/// `delivered` asks the backend to render.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reply {
    pub accepted: bool,
    pub delivered: bool,
}

const DRAG: Field<RefCell<Tracker>> = Field::new(|state| &state.drag);

pub(crate) fn enter(model: &mut dyn Application, at: (f64, f64), paths: Vec<PathBuf>) -> Reply {
    DRAG.with(|drag| drag.borrow_mut().enter(model, at, paths))
}
pub(crate) fn motion(model: &mut dyn Application, at: (f64, f64)) -> Reply {
    DRAG.with(|drag| drag.borrow_mut().motion(model, at))
}
pub(crate) fn leave(model: &mut dyn Application) -> Reply {
    DRAG.with(|drag| drag.borrow_mut().leave(model))
}
pub(crate) fn drop(model: &mut dyn Application, at: (f64, f64)) -> Reply {
    DRAG.with(|drag| drag.borrow_mut().drop(model, at))
}

impl Tracker {
    fn enter(&mut self, model: &mut dyn Application, at: (f64, f64), paths: Vec<PathBuf>) -> Reply {
        let left = self.leave(model);
        // A drag of text or of a virtual file has no path to report.
        if paths.is_empty() {
            return left;
        }
        let paths: Arc<[PathBuf]> = paths.into();
        let accepted = model.file_drag(FileDragEvent::Enter {
            x: at.0,
            y: at.1,
            paths: paths.clone(),
        });
        self.active = Some(Active {
            paths,
            at,
            accepted,
        });
        Reply {
            accepted,
            delivered: true,
        }
    }

    fn motion(&mut self, model: &mut dyn Application, at: (f64, f64)) -> Reply {
        let Some(active) = &mut self.active else {
            return Reply::default();
        };
        // Some systems repeat the position while the pointer rests.
        let delivered = active.at != at;
        if delivered {
            active.at = at;
            active.accepted = model.file_drag(FileDragEvent::Move {
                x: at.0,
                y: at.1,
                paths: active.paths.clone(),
            });
        }
        Reply {
            accepted: active.accepted,
            delivered,
        }
    }

    fn leave(&mut self, model: &mut dyn Application) -> Reply {
        let delivered = self.active.take().is_some();
        if delivered {
            model.file_drag(FileDragEvent::Leave);
        }
        Reply {
            accepted: false,
            delivered,
        }
    }

    fn drop(&mut self, model: &mut dyn Application, at: (f64, f64)) -> Reply {
        if !self.active.as_ref().is_some_and(|active| active.accepted) {
            return self.leave(model);
        }
        let paths = self.active.take().expect("active drag").paths;
        let accepted = model.file_drag(FileDragEvent::Drop {
            x: at.0,
            y: at.1,
            paths,
        });
        Reply {
            accepted,
            delivered: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onbit_core::{Action, Ui};

    #[derive(Default)]
    struct Model(Vec<String>);
    impl Application for Model {
        fn file_drag(&mut self, event: FileDragEvent) -> bool {
            let (name, x) = match event {
                FileDragEvent::Enter { x, .. } => ("enter", x),
                FileDragEvent::Move { x, .. } => ("move", x),
                FileDragEvent::Leave => ("leave", 0.),
                FileDragEvent::Drop { x, paths, .. } => {
                    assert_eq!(paths.len(), 2);
                    ("drop", x)
                }
            };
            self.0.push(format!("{name} {x}"));
            x < 100.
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

    fn files() -> Vec<PathBuf> {
        vec!["/a".into(), "/b".into()]
    }

    #[test]
    fn only_an_accepted_position_receives_the_drop() {
        let mut model = Model::default();
        let mut drag = Tracker::default();
        assert!(drag.enter(&mut model, (1., 0.), files()).accepted);
        let rest = drag.motion(&mut model, (1., 0.));
        assert!(rest.accepted && !rest.delivered);
        assert!(!drag.motion(&mut model, (200., 0.)).accepted);
        assert!(!drag.drop(&mut model, (200., 0.)).accepted);
        drag.enter(&mut model, (2., 0.), files());
        assert!(drag.drop(&mut model, (3., 0.)).accepted);
        // Late notifications after the end are ignored.
        assert!(!drag.leave(&mut model).delivered);
        assert!(!drag.motion(&mut model, (4., 0.)).delivered);
        assert_eq!(
            model.0,
            ["enter 1", "move 200", "leave 0", "enter 2", "drop 3"]
        );
    }

    #[test]
    fn a_drag_without_paths_is_not_reported() {
        let mut model = Model::default();
        let mut drag = Tracker::default();
        assert_eq!(
            drag.enter(&mut model, (1., 1.), Vec::new()),
            Reply::default()
        );
        drag.drop(&mut model, (1., 1.));
        assert!(model.0.is_empty());
    }
}
