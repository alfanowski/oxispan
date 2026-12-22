//! Keyed children: the reconciliation shared by collections and maps.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{NodeId, Op, Prop};

use crate::host::{Host, Mounted};
use crate::order::staying;

/// A value that mounts as one child node of a keyed collection and can replace
/// the value that node shows.
pub(crate) trait Value {
    /// Creates the child node for this value.
    fn mount(&self, host: &Rc<Host>) -> Mounted;
    /// Turns `node`, which shows `previous`, into this value.
    fn update(&self, node: &mut Mounted, previous: &Self);
}

/// The children of a keyed collection, matched by key.
pub(crate) struct Keyed<T, K, V> {
    host: Rc<Host>,
    parent: NodeId,
    key: Rc<dyn Fn(&T) -> K>,
    build: Rc<dyn Fn(&T) -> V>,
    entries: Vec<Entry<T, K, V>>,
}

struct Entry<T, K, V> {
    key: K,
    item: T,
    value: V,
    node: Mounted,
}

impl<T, K, V> Keyed<T, K, V>
where
    T: Clone + PartialEq,
    K: Clone + Eq + Hash,
    V: Value,
{
    pub(crate) fn new(
        host: Rc<Host>,
        parent: NodeId,
        key: Rc<dyn Fn(&T) -> K>,
        build: Rc<dyn Fn(&T) -> V>,
    ) -> Self {
        Self {
            host,
            parent,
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

    fn add(&self, key: K, item: &T) -> Entry<T, K, V> {
        let value = untracked(|| (self.build)(item));
        let node = value.mount(&self.host);
        Entry {
            key,
            item: item.clone(),
            value,
            node,
        }
    }

    fn refresh(&self, mut entry: Entry<T, K, V>, item: &T) -> Entry<T, K, V> {
        if entry.item != *item {
            let value = untracked(|| (self.build)(item));
            value.update(&mut entry.node, &entry.value);
            entry.value = value;
            entry.item = item.clone();
        }
        entry
    }
}

/// Makes `node` say `current`, in place of the properties in `previous`.
///
/// A property that disappeared is cleared, and only the properties that
/// differ are sent. A node has a bounded number of properties, so the pair of
/// scans is a constant per changed node.
pub(crate) fn update_props(node: &Mounted, previous: &[Prop], current: &[Prop]) {
    for prop in previous {
        let key = prop.key();
        if current.iter().all(|new| new.key() != key) {
            node.host().push(Op::Clear { id: node.id, key });
        }
    }
    for prop in current {
        if !previous.contains(prop) {
            node.set(prop.clone());
        }
    }
}
