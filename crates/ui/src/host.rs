//! Where descriptions become nodes, and changes become ops.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ferrux_core::Effect;
use ferrux_protocol::{Event, Kind, NodeId, Op, Prop};

use crate::dynamic::Dynamic;

type Listener = Rc<dyn Fn(&Event)>;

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
        // No listener: the node was removed while the event was on its way.
        if let Some(listener) = listener {
            listener(event);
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
}

impl Mounted {
    pub(crate) fn host(&self) -> &Rc<Host> {
        &self.host
    }

    pub(crate) fn set(&self, prop: Prop) {
        self.host.push(Op::Set { id: self.id, prop });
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
