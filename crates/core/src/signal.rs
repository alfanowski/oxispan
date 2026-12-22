//! Values that know who read them.

use std::cell::{Ref, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::{Rc, Weak};

use crate::effect::{Node, Source, observer};

struct Inner<T> {
    value: RefCell<T>,
    readers: RefCell<BTreeMap<u64, Weak<Node>>>,
}

impl<T> Source for Inner<T> {
    fn unsubscribe(&self, effect: u64) {
        self.readers.borrow_mut().remove(&effect);
    }
}

/// A value that tells the effects that read it when it changes.
///
/// Cloning a signal gives another handle to the same value.
pub struct Signal<T>(Rc<Inner<T>>);

impl<T: 'static> Signal<T> {
    /// A signal holding `value`.
    pub fn new(value: T) -> Self {
        Self(Rc::new(Inner {
            value: RefCell::new(value),
            readers: RefCell::default(),
        }))
    }

    /// Reads the value in place; the running effect, if any, follows it.
    ///
    /// # Panics
    ///
    /// When called from inside [`update`](Self::update) on the same signal.
    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        read(&self.follow())
    }

    /// A copy of the value; the running effect, if any, follows it.
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// Replaces the value. An equal one changes nothing and wakes nobody.
    pub fn set(&self, value: T)
    where
        T: PartialEq,
    {
        if *self.0.value.borrow() != value {
            self.update(|current| *current = value);
        }
    }

    /// Changes the value in place, and wakes its readers.
    ///
    /// # Panics
    ///
    /// When called while the same signal is being read.
    pub fn update<R>(&self, change: impl FnOnce(&mut T) -> R) -> R {
        let result = change(&mut self.0.value.borrow_mut());
        for reader in self.0.readers.borrow().values() {
            if let Some(reader) = reader.upgrade() {
                reader.schedule();
            }
        }
        result
    }

    fn follow(&self) -> Ref<'_, T> {
        if let Some(effect) = observer() {
            let known = self
                .0
                .readers
                .borrow_mut()
                .insert(effect.id, Rc::downgrade(&effect));
            if known.is_none() {
                let inner = Rc::clone(&self.0);
                let source: Weak<dyn Source> = Rc::downgrade(&(inner as Rc<dyn Source>));
                effect.depends_on(source);
            }
        }
        self.0.value.borrow()
    }

    /// How many effects follow this signal, for tests and diagnostics.
    pub fn reader_count(&self) -> usize {
        self.0.readers.borrow().len()
    }
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: fmt::Debug> fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Signal").field(&self.0.value).finish()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::Signal;
    use crate::{Effect, flush, untracked};

    /// An effect over `read`, and how many times it has run.
    fn counted(read: impl Fn() + 'static) -> (Effect, Rc<Cell<usize>>) {
        let runs = Rc::new(Cell::new(0));
        let effect = Effect::new({
            let runs = Rc::clone(&runs);
            move || {
                read();
                runs.set(runs.get() + 1);
            }
        });
        (effect, runs)
    }

    #[test]
    fn changes_made_together_are_seen_together() {
        let (a, b) = (Signal::new(1), Signal::new(1));
        let (_effect, runs) = counted({
            let (a, b) = (a.clone(), b.clone());
            move || assert_eq!(a.get(), b.get())
        });
        a.set(2);
        b.set(2);
        assert_eq!(runs.get(), 1);
        flush();
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn an_equal_value_wakes_nobody() {
        let signal = Signal::new(1);
        let (_effect, runs) = counted({
            let signal = signal.clone();
            move || {
                signal.get();
            }
        });
        signal.set(1);
        flush();
        assert_eq!(runs.get(), 1);
    }

    #[test]
    fn a_branch_not_taken_is_not_followed() {
        let (first, a, b) = (Signal::new(true), Signal::new(0), Signal::new(0));
        let (_effect, runs) = counted({
            let (first, a, b) = (first.clone(), a.clone(), b.clone());
            move || {
                if first.get() {
                    a.get()
                } else {
                    b.get()
                };
            }
        });
        first.set(false);
        flush();
        assert_eq!((a.reader_count(), b.reader_count()), (0, 1));
        a.set(1);
        flush();
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn a_dropped_effect_leaves_nothing_behind() {
        let signal = Signal::new(0);
        let (effect, runs) = counted({
            let signal = signal.clone();
            move || {
                signal.get();
            }
        });
        signal.set(1);
        drop(effect);
        flush();
        assert_eq!((runs.get(), signal.reader_count()), (1, 0));
    }

    #[test]
    fn an_effect_drops_its_children_before_they_run() {
        let shown = Signal::new(Some(1));
        let child = Rc::new(std::cell::RefCell::new(None));
        let _parent = Effect::new({
            let shown = shown.clone();
            move || {
                let present = shown.with(Option::is_some);
                *child.borrow_mut() = present.then(|| {
                    let shown = shown.clone();
                    // Would panic if it ran after the value went away.
                    Effect::new(move || assert!(shown.get().is_some()))
                });
            }
        });
        shown.set(None);
        flush();
    }

    #[test]
    fn untracked_reads_are_not_followed() {
        let signal = Signal::new(0);
        let (_effect, _) = counted({
            let signal = signal.clone();
            move || {
                untracked(|| signal.get());
            }
        });
        assert_eq!(signal.reader_count(), 0);
    }

    #[test]
    #[should_panic(expected = "never settle")]
    fn a_runaway_effect_is_reported() {
        let signal = Signal::new(0_u64);
        let _effect = Effect::new({
            let signal = signal.clone();
            move || {
                let value = signal.get();
                signal.set(value + 1);
            }
        });
        flush();
    }
}
