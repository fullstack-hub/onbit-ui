use crate::State;
use std::{any::Any, rc::Rc};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Input {
    #[default]
    Activate,
    Delta(i32),
    Reorder(String, String),
    Tree(String, Option<bool>),
}
type Callback = dyn Fn(&mut State, &Input);
/// A binding owned by one rendered scene. Widget identity is independent of behavior.
#[derive(Clone, Default)]
pub struct Action {
    key: String,
    handler: Option<Rc<Callback>>,
    message: Option<Rc<dyn Any>>,
    pub input: Input,
}
impl Action {
    pub fn none() -> Self {
        Self::default()
    }
    pub fn message<T: 'static>(value: T) -> Self {
        Self {
            message: Some(Rc::new(value)),
            ..Self::none()
        }
    }
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.message.as_ref()?.downcast_ref()
    }
    pub fn new(f: impl Fn(&mut State) + 'static) -> Self {
        Self::bind(move |s, _| f(s))
    }
    fn bind(f: impl Fn(&mut State, &Input) + 'static) -> Self {
        Self {
            handler: Some(Rc::new(f)),
            ..Self::none()
        }
    }
    pub fn delta(f: impl Fn(&mut State, i32) + 'static) -> Self {
        Self::bind(move |s, i| {
            if let Input::Delta(n) = i {
                f(s, *n)
            }
        })
    }
    pub fn reorder(f: impl Fn(&mut State, &str, &str) + 'static) -> Self {
        Self::bind(move |s, i| {
            if let Input::Reorder(a, b) = i {
                f(s, a, b)
            }
        })
    }
    pub fn tree(f: impl Fn(&mut State, &str, Option<bool>) + 'static) -> Self {
        Self::bind(move |s, i| {
            if let Input::Tree(key, open) = i {
                f(s, key, *open)
            }
        })
    }
    pub fn status(label: impl Into<String>) -> Self {
        let label = label.into();
        Self::new(move |s| s.status.clone_from(&label))
    }
    pub fn toggle(key: &'static str) -> Self {
        Self::new(move |s| s.toggle(key))
    }
    pub fn set(key: &'static str, value: impl Into<String>) -> Self {
        let v = value.into();
        Self::new(move |s| s.set(key, v.clone()))
    }
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.key = id.into();
        self
    }
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn with(&self, input: Input) -> Self {
        Self {
            input,
            ..self.clone()
        }
    }
    pub fn run(&self, state: &mut State) {
        if let Some(f) = &self.handler {
            f(state, &self.input)
        }
    }
    pub fn is_bound(&self) -> bool {
        self.handler.is_some() || self.message.is_some()
    }
}
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Action")
            .field(&self.key)
            .field(&self.input)
            .finish()
    }
}
impl std::fmt::Display for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.key)
    }
}
// Layout equality compares native identity. Hosts always dispatch from the latest model.
impl PartialEq for Action {
    fn eq(&self, b: &Self) -> bool {
        self.key == b.key && self.input == b.input && self.is_bound() == b.is_bound()
    }
}
impl Eq for Action {}
