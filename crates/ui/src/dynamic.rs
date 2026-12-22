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

impl<T: PartialEq> Dynamic<T> {
    /// Whether a new binding can keep the one that follows the old value.
    ///
    /// Two fixed values can be compared and written in place; a live value
    /// can only be kept if it is the very same closure. A fixed value changed
    /// later is just a new value; a live closure replaced by another needs a
    /// new effect, so the two are not compatible.
    pub(crate) fn compatible(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Fixed(_), Self::Fixed(_)) => true,
            (Self::Live(first), Self::Live(second)) => Rc::ptr_eq(first, second),
            _ => false,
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
