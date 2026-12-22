//! The keyed reconciliation that every collection shares.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::{Effect, Signal, untracked};
use ferrux_protocol::{Event, Kind, NodeId, Op, Prop};

use crate::components::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mounted};
use crate::order::staying;

/// A keyed source of items, each described as a [`Row`].
pub(crate) struct Keyed<T, K> {
    source: Signal<Load<Vec<T>>>,
    key: Rc<dyn Fn(&T) -> K>,
    row: Rc<dyn Fn(&T) -> Row>,
}

/// A collection that can be asked for again, and whether that is under way.
#[derive(Clone)]
pub(crate) struct Refresh {
    pub(crate) signal: Signal<bool>,
    pub(crate) ask: Rc<dyn Fn()>,
}

impl<T, K> Clone for Keyed<T, K> {
    fn clone(&self) -> Self {
        Self {
            source: self.source.clone(),
            key: Rc::clone(&self.key),
            row: Rc::clone(&self.row),
        }
    }
}

/// The items of `source`, told apart by `key` and shown through `row`.
pub(crate) fn keyed<T, K>(
    source: &Signal<Load<Vec<T>>>,
    key: impl Fn(&T) -> K + 'static,
    row: impl Fn(&T) -> Row + 'static,
) -> Keyed<T, K> {
    Keyed {
        source: source.clone(),
        key: Rc::new(key),
        row: Rc::new(row),
    }
}

impl<T, K> Keyed<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    /// Creates a collection of `kind` whose rows follow `source`, with
    /// `empty` and `failed` standing in when there are none to show.
    pub(crate) fn mount(
        &self,
        host: &Rc<Host>,
        kind: Kind,
        empty: &Empty,
        failed: &Failed,
        refresh: Option<&Refresh>,
    ) -> Mounted {
        let mut node = host.create(kind);
        if let Some(refresh) = refresh {
            bind_refresh(&mut node, refresh);
        }
        let source = self.source.clone();
        let (empty, failed) = (empty.clone(), failed.clone());
        let mut rows = Rows {
            host: Rc::clone(host),
            collection: node.id,
            key: Rc::clone(&self.key),
            row: Rc::clone(&self.row),
            entries: Vec::new(),
        };
        let mut stand_in: Option<(StandIn, Mounted)> = None;

        node.keep(Effect::new(move || {
            source.with(|load| {
                let (wanted, items) = match load {
                    Load::Loading => (Some(StandIn::Loading), &[][..]),
                    Load::Failed => (Some(StandIn::Failed), &[][..]),
                    Load::Ready(items) if items.is_empty() => (Some(StandIn::Empty), &[][..]),
                    Load::Ready(items) => (None, &items[..]),
                };
                if stand_in.as_ref().map(|(shown, _)| *shown) != wanted
                    && let Some((_, node)) = stand_in.take()
                {
                    node.remove();
                }
                rows.show(items);
                if let (None, Some(wanted)) = (&stand_in, wanted) {
                    let node = untracked(|| match wanted {
                        StandIn::Loading => rows.host.create(Kind::Loading),
                        StandIn::Empty => empty.mount(&rows.host),
                        StandIn::Failed => failed.mount(&rows.host),
                    });
                    node.place(rows.collection, None);
                    stand_in = Some((wanted, node));
                }
            });
        }));
        node
    }
}

/// Keeps `Refreshing` equal to the signal, and always answers a pull with the
/// value it has once the ask has run, even when it did not change.
fn bind_refresh(node: &mut Mounted, refresh: &Refresh) {
    let refreshing = refresh.signal.clone();
    let ask = Rc::clone(&refresh.ask);
    let shown = Rc::new(Cell::new(None::<bool>));
    let (host, id) = (Rc::clone(node.host()), node.id);

    node.listen({
        let (host, refreshing, shown) = (Rc::clone(&host), refreshing.clone(), Rc::clone(&shown));
        move |event| {
            if matches!(event, Event::Refreshed { .. }) {
                ask();
                let value = untracked(|| refreshing.get());
                host.push(Op::Set {
                    id,
                    prop: Prop::Refreshing(value),
                });
                shown.set(Some(value));
            }
        }
    });
    node.keep(Effect::new(move || {
        let value = refreshing.get();
        if shown.get() != Some(value) {
            shown.set(Some(value));
            host.push(Op::Set {
                id,
                prop: Prop::Refreshing(value),
            });
        }
    }));
}

/// What a collection shows in place of its rows.
#[derive(Clone, Copy, PartialEq)]
enum StandIn {
    Loading,
    Empty,
    Failed,
}

/// The rows on the screen.
struct Rows<T, K> {
    host: Rc<Host>,
    collection: NodeId,
    key: Rc<dyn Fn(&T) -> K>,
    row: Rc<dyn Fn(&T) -> Row>,
    entries: Vec<Entry<T, K>>,
}

struct Entry<T, K> {
    key: K,
    item: T,
    row: Row,
    node: Mounted,
}

impl<T, K> Rows<T, K>
where
    T: Clone + PartialEq,
    K: Clone + Eq + Hash,
{
    /// Turns the rows on the screen into those of `items`: removes, changes,
    /// adds and moves only what it has to.
    fn show(&mut self, items: &[T]) {
        let mut keys = HashSet::with_capacity(items.len());
        let wanted: Vec<(K, &T)> = items
            .iter()
            .map(|item| ((self.key)(item), item))
            .filter(|(key, _)| {
                let unique = keys.insert(key.clone());
                debug_assert!(unique, "two items of a collection have the same key");
                unique
            })
            .collect();

        let mut shown = HashMap::with_capacity(self.entries.len());
        for (position, entry) in std::mem::take(&mut self.entries).into_iter().enumerate() {
            if keys.contains(&entry.key) {
                shown.insert(entry.key.clone(), (position, entry));
            } else {
                entry.node.remove();
            }
        }

        let mut previous = Vec::with_capacity(wanted.len());
        for (key, item) in wanted {
            let (position, entry) = match shown.remove(&key) {
                Some((position, entry)) => (Some(position), self.refresh(entry, item)),
                None => (None, self.add(key, item)),
            };
            previous.push(position);
            self.entries.push(entry);
        }

        let mut above = None;
        for (entry, stays) in self.entries.iter().zip(staying(&previous)) {
            if !stays {
                entry.node.place(self.collection, above);
            }
            above = Some(entry.node.id);
        }
    }

    fn add(&self, key: K, item: &T) -> Entry<T, K> {
        let row = untracked(|| (self.row)(item));
        Entry {
            key,
            item: item.clone(),
            node: row.mount(&self.host),
            row,
        }
    }

    fn refresh(&self, mut entry: Entry<T, K>, item: &T) -> Entry<T, K> {
        if entry.item != *item {
            let row = untracked(|| (self.row)(item));
            row.update(&mut entry.node, &entry.row);
            entry.row = row;
            entry.item = item.clone();
        }
        entry
    }
}

/// A value that mounts as one child node of a keyed collection.
pub(crate) trait NodeValue {
    /// What the child says, in key order.
    fn props(&self) -> Vec<Prop>;
    /// Who hears the child's events.
    fn listen(&self, node: &Mounted);
}

/// The children of a keyed collection, matched by key.
pub(crate) struct KeyedNodes<T, K, V> {
    host: Rc<Host>,
    parent: NodeId,
    kind: Kind,
    key: Rc<dyn Fn(&T) -> K>,
    build: Rc<dyn Fn(&T) -> V>,
    entries: Vec<NodeEntry<T, K, V>>,
}

struct NodeEntry<T, K, V> {
    key: K,
    item: T,
    value: V,
    node: Mounted,
}

impl<T, K, V> KeyedNodes<T, K, V>
where
    T: Clone + PartialEq,
    K: Clone + Eq + Hash,
    V: NodeValue,
{
    pub(crate) fn new(
        host: Rc<Host>,
        parent: NodeId,
        kind: Kind,
        key: Rc<dyn Fn(&T) -> K>,
        build: Rc<dyn Fn(&T) -> V>,
    ) -> Self {
        Self {
            host,
            parent,
            kind,
            key,
            build,
            entries: Vec::new(),
        }
    }

    /// Turns the children on the screen into those of `items`: removes,
    /// changes, adds and moves only what it has to.
    pub(crate) fn show(&mut self, items: &[T]) {
        let mut keys = HashSet::with_capacity(items.len());
        let wanted: Vec<(K, &T)> = items
            .iter()
            .map(|item| ((self.key)(item), item))
            .filter(|(key, _)| {
                let unique = keys.insert(key.clone());
                debug_assert!(unique, "two items of a collection have the same key");
                unique
            })
            .collect();

        let mut shown = HashMap::with_capacity(self.entries.len());
        for (position, entry) in std::mem::take(&mut self.entries).into_iter().enumerate() {
            if keys.contains(&entry.key) {
                shown.insert(entry.key.clone(), (position, entry));
            } else {
                entry.node.remove();
            }
        }

        let mut previous = Vec::with_capacity(wanted.len());
        for (key, item) in wanted {
            let (position, entry) = match shown.remove(&key) {
                Some((position, entry)) => (Some(position), self.refresh(entry, item)),
                None => (None, self.add(key, item)),
            };
            previous.push(position);
            self.entries.push(entry);
        }

        let mut above = None;
        for (entry, stays) in self.entries.iter().zip(staying(&previous)) {
            if !stays {
                entry.node.place(self.parent, above);
            }
            above = Some(entry.node.id);
        }
    }

    fn add(&self, key: K, item: &T) -> NodeEntry<T, K, V> {
        let value = untracked(|| (self.build)(item));
        let node = self.host.create(self.kind);
        for prop in value.props() {
            node.set(prop);
        }
        value.listen(&node);
        NodeEntry {
            key,
            item: item.clone(),
            value,
            node,
        }
    }

    fn refresh(&self, mut entry: NodeEntry<T, K, V>, item: &T) -> NodeEntry<T, K, V> {
        if entry.item != *item {
            let value = untracked(|| (self.build)(item));
            let old = entry.value.props();
            let new = value.props();
            for prop in &old {
                let key = prop.key();
                if new.iter().all(|prop| prop.key() != key) {
                    self.host.push(Op::Clear {
                        id: entry.node.id,
                        key,
                    });
                }
            }
            for prop in new {
                if !old.contains(&prop) {
                    entry.node.set(prop);
                }
            }
            value.listen(&entry.node);
            entry.value = value;
            entry.item = item.clone();
        }
        entry
    }
}
