//! Where descriptions become nodes, and changes become ops.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ferrux_core::{Effect, Signal, untracked};
use ferrux_protocol::{Event, Kind, NodeId, Op, Prop, PropKey};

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

    pub(crate) fn children_mut(&mut self) -> &mut Vec<Mounted> {
        &mut self.children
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

    /// Keeps editable text equal to `signal` under the protocol's revision
    /// rule: the renderer owns the text being typed, and a write from the core
    /// carries the last edit it had seen.
    pub(crate) fn edit(&mut self, signal: &Signal<String>) {
        #[derive(Default)]
        struct Shown {
            text: String,
            revision: u64,
        }

        let shown = Rc::new(RefCell::new(Shown::default()));
        self.listen({
            let (shown, signal) = (Rc::clone(&shown), signal.clone());
            move |event| {
                let Event::TextEdited { text, revision, .. } = event else {
                    return;
                };
                shown.replace(Shown {
                    text: text.clone(),
                    revision: *revision,
                });
                signal.set(text.clone());
            }
        });

        let (host, id, signal) = (Rc::clone(&self.host), self.id, signal.clone());
        self.keep(Effect::new(move || {
            let mut shown = shown.borrow_mut();
            signal.with(|text| {
                if *text != shown.text {
                    shown.text.clone_from(text);
                    host.push(Op::Set {
                        id,
                        prop: Prop::Text {
                            value: text.clone(),
                            revision: shown.revision,
                        },
                    });
                }
            });
        }));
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
            }
            shown = wanted.map(|value| {
                let node = untracked(|| mount(&host, &value));
                node.place(parent, after);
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

/// Makes `node` say `current`, in place of the properties in `previous`.
///
/// A property that disappeared is cleared, and only the properties that
/// differ are sent. A node has a bounded number of properties, so the pair of
/// scans is a constant per changed node.
pub(crate) fn update_props(node: &Mounted, previous: &[Prop], current: &[Prop]) {
    for prop in previous {
        let key = prop.key();
        if current.iter().all(|new| new.key() != key) {
            node.host.push(Op::Clear { id: node.id, key });
        }
    }
    for prop in current {
        if !previous.contains(prop) {
            node.set(prop.clone());
        }
    }
}

/// Something that can become a node, any number of times.
pub trait Describe {
    /// Creates the node, attached to nothing yet.
    fn mount(&self, host: &Rc<Host>) -> Mounted;
}

/// One property of a description, written once for mounting and comparing.
pub(crate) enum Field<'a> {
    /// A text property that may follow the state.
    Text(&'a Dynamic<String>, fn(String) -> Prop),
    /// A flag that may follow the state.
    Flag(&'a Dynamic<bool>, fn(bool) -> Prop),
    /// A fixed property.
    Value(Prop),
    /// A property that is not there now.
    Absent,
}

impl Field<'_> {
    /// Whether it is the same every time it is read.
    pub(crate) fn fixed(&self) -> bool {
        match self {
            Self::Text(dynamic, _) => dynamic.fixed(),
            Self::Flag(dynamic, _) => dynamic.fixed(),
            Self::Value(_) | Self::Absent => true,
        }
    }

    /// What it says now.
    pub(crate) fn prop(&self) -> Option<Prop> {
        match self {
            Self::Text(dynamic, prop) => Some(prop(untracked(|| dynamic.get()))),
            Self::Flag(dynamic, prop) => Some(prop(untracked(|| dynamic.get()))),
            Self::Value(prop) => Some(prop.clone()),
            Self::Absent => None,
        }
    }

    /// Writes it onto `node`, keeping live values live.
    pub(crate) fn bind(&self, node: &mut Mounted) {
        match self {
            Self::Text(dynamic, prop) => node.bind(dynamic, *prop),
            Self::Flag(dynamic, prop) => node.bind(dynamic, *prop),
            Self::Value(prop) => node.set(prop.clone()),
            Self::Absent => {}
        }
    }
}
