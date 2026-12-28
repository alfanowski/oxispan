//! Keyed children: the reconciliation shared by collections and maps.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{Coordinate, NodeId, Op, Prop, PropKey, Source, Symbol};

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
    shown: HashSet<K>,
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
            shown: HashSet::new(),
        }
    }

    /// Turns the children on the screen into those of `items`: removes,
    /// changes, adds and moves only what it has to.
    ///
    /// The common prefix and suffix stay in place, so a single changed row
    /// costs no allocation and no hashing. Only the middle is matched by key
    /// and ordered with the fewest moves.
    pub(crate) fn show(&mut self, items: &[T]) {
        let old_len = self.entries.len();
        let new_len = items.len();

        let prefix = self
            .entries
            .iter()
            .zip(items)
            .take_while(|(entry, item)| entry.key == (self.key)(item))
            .count();

        let suffix = self.entries[prefix..]
            .iter()
            .rev()
            .zip(items[prefix..].iter().rev())
            .take_while(|(entry, item)| entry.key == (self.key)(item))
            .count();

        let build = &*self.build;
        for (entry, item) in self.entries[..prefix].iter_mut().zip(&items[..prefix]) {
            refresh(entry, item, build);
        }
        for (entry, item) in self
            .entries
            .iter_mut()
            .rev()
            .zip(items.iter().rev())
            .take(suffix)
        {
            refresh(entry, item, build);
        }

        let old_end = old_len - suffix;
        let new_end = new_len - suffix;
        if prefix == old_end && prefix == new_end {
            return;
        }

        let mut old: HashMap<K, (usize, Entry<T, K, V>)> = HashMap::with_capacity(old_end - prefix);
        for (position, entry) in self.entries.drain(prefix..old_end).enumerate() {
            old.insert(entry.key.clone(), (position, entry));
        }

        let mut middle = Vec::with_capacity(new_end - prefix);
        let mut previous = Vec::with_capacity(new_end - prefix);
        for item in &items[prefix..new_end] {
            let key = (self.key)(item);
            // An append has no old middle to look in, so it pays only the one
            // hash of recording its key.
            let found = if old.is_empty() {
                None
            } else {
                old.remove(&key)
            };
            if let Some((position, mut entry)) = found {
                refresh(&mut entry, item, build);
                middle.push(entry);
                previous.push(Some(position));
            } else {
                let added = self.shown.insert(key.clone());
                debug_assert!(added, "two items of a collection have the same key");
                if added {
                    middle.push(self.add(key, item));
                    previous.push(None);
                }
            }
        }
        let mut removed: Vec<_> = old.into_values().collect();
        removed.sort_unstable_by_key(|(position, _)| *position);
        for (_, entry) in removed {
            self.shown.remove(&entry.key);
            entry.node.remove();
        }

        let mut above = self.entries[..prefix].last().map(|entry| entry.node.id);
        for (entry, stays) in middle.iter().zip(staying(&previous)) {
            if !stays {
                entry.node.place(self.parent, above);
            }
            above = Some(entry.node.id);
        }
        self.entries.splice(prefix..prefix, middle);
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
}

fn refresh<T, K, V>(entry: &mut Entry<T, K, V>, item: &T, build: &dyn Fn(&T) -> V)
where
    T: Clone + PartialEq,
    V: Value,
{
    if entry.item != *item {
        let value = untracked(|| build(item));
        value.update(&mut entry.node, &entry.value);
        entry.value = value;
        entry.item = item.clone();
    }
}

/// One property of a value, borrowed so that comparing costs no clone.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Property<'a> {
    Title(&'a str),
    Detail(&'a str),
    Symbol(Symbol),
    Source(&'a Source),
    Badge(u32),
    Opens(bool),
    Coordinate(Coordinate),
}

impl Property<'_> {
    fn key(&self) -> PropKey {
        match self {
            Self::Title(_) => PropKey::Title,
            Self::Detail(_) => PropKey::Detail,
            Self::Symbol(_) => PropKey::Symbol,
            Self::Source(_) => PropKey::Source,
            Self::Badge(_) => PropKey::Badge,
            Self::Opens(_) => PropKey::Opens,
            Self::Coordinate(_) => PropKey::Coordinate,
        }
    }

    pub(crate) fn into_prop(self) -> Prop {
        match self {
            Self::Title(title) => Prop::Title(title.to_owned()),
            Self::Detail(detail) => Prop::Detail(detail.to_owned()),
            Self::Symbol(symbol) => Prop::Symbol(symbol),
            Self::Source(source) => Prop::Source(source.clone()),
            Self::Badge(count) => Prop::Badge(count),
            Self::Opens(opens) => Prop::Opens(opens),
            Self::Coordinate(coordinate) => Prop::Coordinate(coordinate),
        }
    }
}

/// Makes `node` say `current`, in place of the properties in `previous`.
///
/// A property that disappeared is cleared, and only the properties that
/// differ are sent, cloning only those. A node has a bounded number of
/// properties, so the pair of scans is a constant per changed node.
pub(crate) fn update_props<'a>(
    node: &Mounted,
    previous: &(impl Iterator<Item = Property<'a>> + Clone),
    current: impl Iterator<Item = Property<'a>> + Clone,
) {
    for prop in previous.clone() {
        let key = prop.key();
        if current.clone().all(|new| new.key() != key) {
            node.host().push(Op::Clear { id: node.id, key });
        }
    }
    for prop in current {
        if !previous.clone().any(|old| old == prop) {
            node.set(prop.into_prop());
        }
    }
}
