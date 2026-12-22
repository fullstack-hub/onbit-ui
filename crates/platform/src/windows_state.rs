//! Window identity survives native handle reuse. Callbacks select their window
//! before accessing UI state, including when a native API reenters the loop.
use crate::backend::WindowState;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct WindowId(pub(crate) usize);

#[derive(Default)]
pub(crate) struct Windows {
    entries: RefCell<BTreeMap<WindowId, Rc<WindowState>>>,
    root: Cell<Option<WindowId>>,
    current: RefCell<Option<(WindowId, Rc<WindowState>)>>,
    native: RefCell<HashMap<usize, WindowId>>,
    next: Cell<usize>,
}

impl Windows {
    pub(crate) fn insert(&self) -> WindowId {
        let next = self.next.get().checked_add(1).expect("window ID exhausted");
        self.next.set(next);
        let id = WindowId(next);
        self.entries.borrow_mut().insert(id, Rc::default());
        if self.root.get().is_none() {
            self.root.set(Some(id));
        }
        id
    }

    pub(crate) fn remove(&self, id: WindowId) {
        let removed = self.entries.borrow_mut().remove(&id);
        self.native.borrow_mut().retain(|_, value| *value != id);
        if self.root.get() == Some(id) {
            self.root.set(None);
        }
        if let Some(state) = removed {
            state.wake.close();
        }
    }

    pub(crate) fn root(&self) -> Option<WindowId> {
        self.root.get()
    }

    pub(crate) fn current(&self) -> WindowId {
        self.current
            .borrow()
            .as_ref()
            .map(|(id, _)| *id)
            .or(self.root.get())
            .expect("active window")
    }

    pub(crate) fn bind_native(&self, id: WindowId, native: usize) {
        self.native.borrow_mut().insert(native, id);
    }

    pub(crate) fn id_for_native(&self, native: usize) -> Option<WindowId> {
        self.native.borrow().get(&native).copied()
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn native(&self, id: WindowId) -> Option<usize> {
        self.native
            .borrow()
            .iter()
            .find_map(|(native, owner)| (*owner == id).then_some(*native))
    }

    pub(crate) fn ids(&self) -> Vec<WindowId> {
        self.entries.borrow().keys().copied().collect()
    }

    pub(crate) fn scope<T>(&self, id: WindowId, f: impl FnOnce() -> T) -> Option<T> {
        let state = self.entries.borrow().get(&id)?.clone();
        type Active = Option<(WindowId, Rc<WindowState>)>;
        struct Restore<'a>(&'a RefCell<Active>, Active);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.0.replace(self.1.take());
            }
        }
        let _restore = Restore(&self.current, self.current.replace(Some((id, state))));
        Some(f())
    }

    fn with<T>(&self, f: impl FnOnce(&WindowState) -> T) -> T {
        let state = self
            .current
            .borrow()
            .as_ref()
            .map(|(_, state)| state.clone());
        let state = state.unwrap_or_else(|| self.entries.borrow()[&self.current()].clone());
        f(&state)
    }
}

pub(crate) struct Field<T>(fn(&WindowState) -> &T);
impl<T> Field<T> {
    pub(crate) const fn new(project: fn(&WindowState) -> &T) -> Self {
        Self(project)
    }
    pub(crate) fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        crate::backend::WINDOWS.with(|windows| windows.with(|state| f(self.0(state))))
    }
}

impl<T> Field<RefCell<T>> {
    #[cfg(any(windows, all(target_os = "macos", feature = "diagnostics")))]
    pub(crate) fn with_borrow<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.with(|value| f(&value.borrow()))
    }

    #[cfg(all(target_os = "macos", feature = "diagnostics"))]
    pub(crate) fn with_borrow_mut<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        self.with(|value| f(&mut value.borrow_mut()))
    }
}

#[cfg(test)]
#[test]
fn restores_window_after_nested_callback_and_rejects_stale_ids() {
    let windows = Windows::default();
    let root = windows.insert();
    let first = windows.insert();
    let second = windows.insert();
    assert_eq!(windows.current(), root);
    let state = Rc::downgrade(&windows.entries.borrow()[&first]);
    windows.bind_native(first, 1024);
    windows.bind_native(second, 2048);
    windows.scope(first, || {
        assert_eq!(windows.current(), first);
        windows.scope(second, || assert_eq!(windows.current(), second));
        assert_eq!(windows.current(), first);
        windows.remove(first);
        assert!(state.upgrade().is_some());
        assert!(windows.scope(first, || panic!("stale callback")).is_none());
    });
    assert!(state.upgrade().is_none());
    assert_eq!(windows.current(), root);
    assert_eq!(windows.ids(), [root, second]);
    assert_eq!(windows.id_for_native(1024), None);
    assert_eq!(windows.id_for_native(2048), Some(second));
    assert_ne!(windows.insert(), first);
}
