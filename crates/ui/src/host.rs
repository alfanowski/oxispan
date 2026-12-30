//! Where descriptions become nodes, and changes become ops.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use oxispan_core::{Effect, Signal, untracked};
use oxispan_protocol::{Event, Kind, NodeId, Op, Prop, PropKey};

use crate::dynamic::Dynamic;

type Listener = Rc<dyn Fn(&Event)>;

/// An amount the renderer reports, if it lies inside the range it was shown.
///
/// The bounds are finite and ordered, so a NaN or infinity falls outside.
pub(crate) fn within(amount: f64, min: f64, max: f64) -> Option<f64> {
    (min <= amount && amount <= max).then_some(amount)
}

/// An index the renderer reports, if it names one of `count`.
pub(crate) fn index_of(index: u32, count: usize) -> Option<usize> {
    usize::try_from(index).ok().filter(|index| *index < count)
}

/// The core's side of one tree: the ops not sent yet, and who listens to what.
pub struct Host {
    next: Cell<u32>,
    ops: RefCell<Vec<Op>>,
    listeners: RefCell<HashMap<NodeId, Listener>>,
}

impl Host {
    pub(crate) fn new() -> Rc<Self> {
        Rc::new(Self {
            next: Cell::new(NodeId::ROOT.0),
            ops: RefCell::default(),
            listeners: RefCell::default(),
        })
    }

    pub(crate) fn create(self: &Rc<Self>, kind: Kind) -> Mounted {
        let id = self.next.get().checked_add(1).expect("node ids ran out");
        self.next.set(id);
        let id = NodeId(id);
        self.push(Op::Create { id, kind });
        Mounted {
            host: Rc::clone(self),
            id,
            effects: Vec::new(),
            children: Vec::new(),
            optionals: None,
        }
    }

    pub(crate) fn push(&self, op: Op) {
        self.ops.borrow_mut().push(op);
    }

    pub(crate) fn take_ops(&self) -> Vec<Op> {
        self.ops.take()
    }

    pub(crate) fn dispatch(&self, event: &Event) {
        // Cloned out, so that a listener is free to do anything.
        let listener = self.listeners.borrow().get(&event.id()).cloned();
        match listener {
            Some(listener) => listener(event),
            // No listener: the node was removed while the event was on its way.
            // Files it brought never reach the app, so they are deleted here.
            None => crate::ask::discard_event(event),
        }
    }
}

/// A node in the tree, with everything that keeps it current.
///
/// Dropping it silences the node; [`remove`](Self::remove) also takes it off
/// the screen. A child only needs the former: its parent's removal covers it.
pub struct Mounted {
    host: Rc<Host>,
    pub(crate) id: NodeId,
    effects: Vec<Effect>,
    children: Vec<Mounted>,
    /// The current node of each optional child, in declaration order.
    optionals: Option<Rc<RefCell<Vec<Option<NodeId>>>>>,
}

impl Mounted {
    pub(crate) fn host(&self) -> &Rc<Host> {
        &self.host
    }

    pub(crate) fn children_mut(&mut self) -> &mut Vec<Mounted> {
        &mut self.children
    }

    pub(crate) fn set(&self, prop: Prop) {
        self.host.push(Op::Set { id: self.id, prop });
    }

    /// Keeps `prop` equal to `current`, knowing what `previous` said.
    ///
    /// On mount `previous` is `None`; on update only what differs is sent.
    /// A value that became `None` clears its key. Nothing is cloned unless it
    /// is sent: clearing moves the old value into `prop` to learn its key.
    pub(crate) fn say<'a, T>(
        &self,
        previous: Option<T>,
        current: impl Into<Option<&'a T>>,
        prop: impl FnOnce(T) -> Prop,
    ) where
        T: Clone + PartialEq + 'a,
    {
        match (previous, current.into()) {
            (Some(old), Some(new)) if old == *new => {}
            (_, Some(new)) => self.set(prop(new.clone())),
            (Some(old), None) => self.host.push(Op::Clear {
                id: self.id,
                key: prop(old).key(),
            }),
            (None, None) => {}
        }
    }

    /// Keeps a property equal to `value`.
    pub(crate) fn bind<T>(&mut self, value: &Dynamic<T>, prop: fn(T) -> Prop)
    where
        T: Clone + PartialEq + 'static,
    {
        match value {
            Dynamic::Fixed(value) => self.set(prop(value.clone())),
            Dynamic::Live(compute) => {
                let (host, id, compute) = (Rc::clone(&self.host), self.id, Rc::clone(compute));
                let mut shown = None;
                self.keep(Effect::new(move || {
                    let value = compute();
                    if shown.as_ref() != Some(&value) {
                        host.push(Op::Set {
                            id,
                            prop: prop(value.clone()),
                        });
                        shown = Some(value);
                    }
                }));
            }
        }
    }

    /// Keeps `signal` and what the renderer shows equal, whichever changes.
    ///
    /// `say` is the property for a value, if it has one. `hear` is the value an
    /// event brings: the renderer already shows that one, so it is not sent
    /// back.
    pub(crate) fn mirror<T>(
        &mut self,
        signal: &Signal<T>,
        key: PropKey,
        say: impl Fn(&T) -> Option<Prop> + 'static,
        hear: impl Fn(&Event) -> Option<T> + 'static,
    ) where
        T: Clone + PartialEq + 'static,
    {
        let shown = Rc::new(RefCell::new(None));
        self.listen({
            let (shown, signal) = (Rc::clone(&shown), signal.clone());
            move |event| {
                if let Some(value) = hear(event) {
                    shown.replace(Some(value.clone()));
                    signal.set(value);
                }
            }
        });

        let (host, id, signal) = (Rc::clone(&self.host), self.id, signal.clone());
        self.keep(Effect::new(move || {
            let value = signal.get();
            let previous = shown.replace(Some(value.clone()));
            if previous.as_ref() == Some(&value) {
                return;
            }
            if let Some(prop) = say(&value) {
                host.push(Op::Set { id, prop });
            } else if previous.is_some_and(|value| say(&value).is_some()) {
                host.push(Op::Clear { id, key });
            }
        }));
    }

    /// Keeps an edited value equal to `signal` both ways, with revisions.
    ///
    /// `say` is the property for a value and the last revision the core had
    /// seen. `hear` is the value and revision an event brings: the renderer
    /// already shows that value, so it is not sent back.
    pub(crate) fn edit<T>(
        &mut self,
        signal: &Signal<T>,
        say: impl Fn(T, u64) -> Prop + 'static,
        hear: impl Fn(&Event) -> Option<(T, u64)> + 'static,
    ) where
        T: Clone + PartialEq + Default + 'static,
    {
        let shown = Rc::new(RefCell::new((T::default(), 0_u64)));
        self.listen({
            let (shown, signal) = (Rc::clone(&shown), signal.clone());
            move |event| {
                if let Some((value, revision)) = hear(event) {
                    shown.replace((value.clone(), revision));
                    signal.set(value);
                }
            }
        });

        let (host, id, signal) = (Rc::clone(&self.host), self.id, signal.clone());
        self.keep(Effect::new(move || {
            let mut shown = shown.borrow_mut();
            signal.with(|value| {
                if *value != shown.0 {
                    shown.0.clone_from(value);
                    host.push(Op::Set {
                        id,
                        prop: say(value.clone(), shown.1),
                    });
                }
            });
        }));
    }

    /// Lets a node that listens again drop what its last listener kept.
    pub(crate) fn clear_effects(&mut self) {
        self.effects.clear();
    }

    /// Keeps an editable text equal to `signal` under the protocol's
    /// revision rule.
    pub(crate) fn edit_text(&mut self, signal: &Signal<String>) {
        self.edit(
            signal,
            |value, revision| Prop::Text { value, revision },
            |event| match event {
                Event::TextEdited { text, revision, .. } => Some((text.clone(), *revision)),
                _ => None,
            },
        );
    }

    /// Ties `effect` to the life of this node.
    pub(crate) fn keep(&mut self, effect: Effect) {
        self.effects.push(effect);
    }

    pub(crate) fn listen(&self, listener: impl Fn(&Event) + 'static) {
        self.host
            .listeners
            .borrow_mut()
            .insert(self.id, Rc::new(listener));
    }

    /// Stops listening, and drops what the listener kept.
    pub(crate) fn ignore(&self) {
        self.host.listeners.borrow_mut().remove(&self.id);
    }

    /// Shows a child for the value of `signal`, and none when it has none.
    ///
    /// It goes after the children already here.
    pub(crate) fn append_optional<T>(
        &mut self,
        signal: &Signal<Option<T>>,
        mount: impl Fn(&Rc<Host>, &T) -> Mounted + 'static,
    ) where
        T: Clone + PartialEq + 'static,
    {
        let slots = Rc::clone(
            self.optionals
                .get_or_insert_with(|| Rc::new(RefCell::new(Vec::new()))),
        );
        let slot = {
            let mut slots = slots.borrow_mut();
            slots.push(None);
            slots.len() - 1
        };
        let (host, parent, signal) = (Rc::clone(&self.host), self.id, signal.clone());
        let after = self.children.last().map(|child| child.id);
        let mut shown: Option<(T, Mounted)> = None;
        self.keep(Effect::new(move || {
            let wanted = signal.get();
            if shown.as_ref().map(|(value, _)| value) == wanted.as_ref() {
                return;
            }
            if let Some((_, node)) = shown.take() {
                node.remove();
                slots.borrow_mut()[slot] = None;
            }
            shown = wanted.map(|value| {
                let node = untracked(|| mount(&host, &value));
                let anchor = {
                    let slots = slots.borrow();
                    slots[..slot].iter().rev().find_map(|id| *id).or(after)
                };
                node.place(parent, anchor);
                slots.borrow_mut()[slot] = Some(node.id);
                (value, node)
            });
        }));
    }

    /// Adds `child` after the ones already here.
    pub(crate) fn append(&mut self, child: Mounted) {
        let last = self.children.last().map(|child| child.id);
        child.place(self.id, last);
        self.children.push(child);
    }

    pub(crate) fn place(&self, parent: NodeId, after: Option<NodeId>) {
        self.host.push(Op::Place {
            parent,
            child: self.id,
            after,
        });
    }

    pub(crate) fn remove(self) {
        self.host.push(Op::Remove { id: self.id });
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.host.listeners.borrow_mut().remove(&self.id);
    }
}

/// A description already closed over what it needs.
pub(crate) type Mount = dyn Fn(&Rc<Host>) -> Mounted;

/// Something that can become a node, any number of times.
pub trait Describe {
    /// Creates the node, attached to nothing yet.
    fn mount(&self, host: &Rc<Host>) -> Mounted;
}
