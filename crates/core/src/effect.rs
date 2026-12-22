//! Closures that follow the signals they read.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

/// Effects run by one [`flush`] before it concludes they will never settle.
const RUNAWAY: usize = 1_000_000;

thread_local! {
    static OBSERVER: RefCell<Option<Rc<Node>>> = const { RefCell::new(None) };
    static PENDING: RefCell<BTreeMap<u64, Weak<Node>>> = const { RefCell::new(BTreeMap::new()) };
    static NEXT_ID: Cell<u64> = const { Cell::new(0) };
}

/// Something an effect can depend on.
pub(crate) trait Source {
    fn unsubscribe(&self, effect: u64);
}

/// The effect behind an [`Effect`] handle.
pub(crate) struct Node {
    pub(crate) id: u64,
    run: RefCell<Box<dyn FnMut()>>,
    sources: RefCell<Vec<Weak<dyn Source>>>,
}

impl Node {
    fn execute(self: &Rc<Self>) {
        self.forget_sources();
        let _observing = Observing::start(Some(Rc::clone(self)));
        (self.run.borrow_mut())();
    }

    fn forget_sources(&self) {
        for source in self.sources.take() {
            if let Some(source) = source.upgrade() {
                source.unsubscribe(self.id);
            }
        }
    }

    pub(crate) fn depends_on(&self, source: Weak<dyn Source>) {
        self.sources.borrow_mut().push(source);
    }

    pub(crate) fn schedule(self: &Rc<Self>) {
        PENDING.with_borrow_mut(|pending| pending.insert(self.id, Rc::downgrade(self)));
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        self.forget_sources();
    }
}

/// Puts the previous observer back when dropped, panics included.
struct Observing(Option<Rc<Node>>);

impl Observing {
    fn start(observer: Option<Rc<Node>>) -> Self {
        Self(OBSERVER.replace(observer))
    }
}

impl Drop for Observing {
    fn drop(&mut self) {
        OBSERVER.set(self.0.take());
    }
}

pub(crate) fn observer() -> Option<Rc<Node>> {
    OBSERVER.with_borrow(Clone::clone)
}

/// A closure that runs once now, and again on [`flush`] after any signal it
/// read has changed.
///
/// It follows what its *last* run read, so a branch not taken costs nothing.
/// Dropping the handle stops it.
#[must_use = "an effect stops when its handle is dropped"]
pub struct Effect(#[expect(dead_code, reason = "held to keep the effect alive")] Rc<Node>);

impl Effect {
    /// Runs `run` and keeps following what it reads.
    pub fn new(run: impl FnMut() + 'static) -> Self {
        let node = Rc::new(Node {
            id: NEXT_ID.replace(NEXT_ID.get() + 1),
            run: RefCell::new(Box::new(run)),
            sources: RefCell::default(),
        });
        node.execute();
        Self(node)
    }
}

/// Runs every effect whose signals have changed, until none is left.
///
/// Older effects run first. An effect that creates others is older than them,
/// so it gets to drop the ones it no longer needs before they run.
///
/// # Panics
///
/// When effects keep changing the signals they read and never settle.
pub fn flush() {
    for _ in 0..RUNAWAY {
        let Some((_, effect)) = PENDING.with_borrow_mut(BTreeMap::pop_first) else {
            return;
        };
        if let Some(effect) = effect.upgrade() {
            effect.execute();
        }
    }
    panic!("effects never settle: one of them changes a signal it reads");
}

/// Reads signals without following them.
pub fn untracked<R>(read: impl FnOnce() -> R) -> R {
    let _observing = Observing::start(None);
    read()
}
