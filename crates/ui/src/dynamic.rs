//! Values that are fixed, or that follow the state.

use std::rc::Rc;

use oxispan_core::Signal;

/// A property that is either fixed or computed again when the state it reads
/// changes.
///
/// Anything that takes one accepts a plain value, a [`Signal`] or a closure.
#[derive(Clone)]
pub enum Dynamic<T> {
    /// Never changes.
    Fixed(T),
    /// Follows the signals it reads.
    Live(Rc<dyn Fn() -> T>),
}

impl<T: Clone> Dynamic<T> {
    /// The value now.
    pub fn get(&self) -> T {
        match self {
            Self::Fixed(value) => value.clone(),
            Self::Live(compute) => compute(),
        }
    }
}

impl<T: PartialEq> Dynamic<T> {
    /// Whether both are fixed and equal, so a node can stay.
    pub(crate) fn same(&self, other: &Self) -> bool {
        matches!((self, other), (Self::Fixed(one), Self::Fixed(two)) if one == two)
    }
}

impl<T: Clone + 'static> Dynamic<T> {
    /// The value after `change`, computed again whenever this one changes.
    pub(crate) fn map<U: Clone + 'static>(&self, change: impl Fn(T) -> U + 'static) -> Dynamic<U> {
        match self {
            Self::Fixed(value) => Dynamic::Fixed(change(value.clone())),
            Self::Live(compute) => {
                let compute = Rc::clone(compute);
                Dynamic::Live(Rc::new(move || change(compute())))
            }
        }
    }
}

impl From<&str> for Dynamic<String> {
    fn from(value: &str) -> Self {
        Self::Fixed(value.to_owned())
    }
}

impl From<String> for Dynamic<String> {
    fn from(value: String) -> Self {
        Self::Fixed(value)
    }
}

impl From<bool> for Dynamic<bool> {
    fn from(value: bool) -> Self {
        Self::Fixed(value)
    }
}

impl From<f64> for Dynamic<f64> {
    fn from(value: f64) -> Self {
        Self::Fixed(value)
    }
}

impl From<u32> for Dynamic<u32> {
    fn from(value: u32) -> Self {
        Self::Fixed(value)
    }
}

impl<T> From<Vec<T>> for Dynamic<Vec<T>> {
    fn from(value: Vec<T>) -> Self {
        Self::Fixed(value)
    }
}

impl<T, const N: usize> From<[T; N]> for Dynamic<Vec<T>> {
    fn from(value: [T; N]) -> Self {
        Self::Fixed(value.into())
    }
}

impl<T: Clone + 'static> From<Signal<T>> for Dynamic<T> {
    fn from(signal: Signal<T>) -> Self {
        Self::Live(Rc::new(move || signal.get()))
    }
}

impl<T, F: Fn() -> T + 'static> From<F> for Dynamic<T> {
    fn from(compute: F) -> Self {
        Self::Live(Rc::new(compute))
    }
}

/// Whether two optional things are both missing, or both there and `alike`.
pub(crate) fn same<T>(one: Option<&T>, other: Option<&T>, alike: impl Fn(&T, &T) -> bool) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => alike(one, other),
        (None, None) => true,
        _ => false,
    }
}
