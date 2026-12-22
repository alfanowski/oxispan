//! Values that are fixed, or that follow the state.

use std::rc::Rc;

use ferrux_core::Signal;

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

impl<T: 'static> Dynamic<T> {
    /// Whether the value is fixed and can be written in place.
    pub(crate) fn fixed(&self) -> bool {
        matches!(self, Self::Fixed(_))
    }
}

impl<T: Clone + 'static> Dynamic<T> {
    /// The same value, with `map` applied to it.
    pub fn map<U: 'static>(self, map: impl Fn(T) -> U + 'static) -> Dynamic<U> {
        match self {
            Self::Fixed(value) => Dynamic::Fixed(map(value)),
            Self::Live(compute) => Dynamic::Live(Rc::new(move || map(compute()))),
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
