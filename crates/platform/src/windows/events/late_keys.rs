//! Keys of a window that starts to observe events after it opened. It has no
//! input state, so pointer, text and size events stay off.
use super::*;

pub(super) fn observes() -> bool {
    HOST.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return false;
        };
        slot.as_ref().is_some_and(|host| {
            host.app
                .try_borrow()
                .is_ok_and(|app| app.observes_window_events())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    struct Model {
        observes: Rc<Cell<bool>>,
        keys: Rc<Cell<u32>>,
    }
    impl Application for Model {
        fn observes_window_events(&self) -> bool {
            self.observes.get()
        }
        fn window_event(&mut self, event: WindowEvent) -> bool {
            if matches!(event, WindowEvent::Key { .. }) {
                self.keys.set(self.keys.get() + 1);
            }
            true
        }
        fn initially_visible(&self) -> bool {
            false
        }
        fn title(&self) -> &str {
            "Test"
        }
        fn size(&self) -> (i32, i32) {
            (240, 200)
        }
        fn value(&self, _: &str) -> &str {
            ""
        }
        fn edit(&mut self, _: &str, _: String) {}
        fn dispatch(&mut self, _: &Action) {}
        fn render(&self) -> Ui {
            Ui::default()
        }
    }

    #[test]
    fn keys_reach_a_window_that_starts_to_observe_after_it_opened() {
        let observes = Rc::new(Cell::new(false));
        let keys = Rc::new(Cell::new(0));
        let model = Model {
            observes: observes.clone(),
            keys: keys.clone(),
        };
        with_window(model, false, |hwnd| unsafe {
            let msg = MSG {
                hwnd,
                message: WM_KEYDOWN,
                wParam: usize::from(VK_DOWN),
                lParam: 0x0150_0001,
                ..Default::default()
            };
            assert!(!input(hwnd, &msg));
            observes.set(true);
            assert!(input(hwnd, &msg));
            assert_eq!(keys.get(), 1);
        });
    }
}
