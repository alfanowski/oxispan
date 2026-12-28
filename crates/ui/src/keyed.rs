//! Keyed children: the reconciliation shared by collections and maps.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::NodeId;

use crate::host::{Host, Mounted};
use crate::order::staying;

/// A value that mounts as one child node of a keyed collection and can replace
/// the value that node shows.
pub(crate) trait Value {
    /// Creates the child node for this value.
    fn mount(&self, host: &Rc<Host>) -> Mounted;
    /// Turns `node`, which shows `previous`, into this value.
    fn update(&self, node: &mut Mounted, previous: Self);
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
        let build = &*self.build;
        let key = &*self.key;

        let prefix = self
            .entries
            .iter_mut()
            .zip(items)
            .take_while(|(entry, item)| entry.key == key(item))
            .map(|(entry, item)| refresh(entry, item, build))
            .count();

        let suffix = self.entries[prefix..]
            .iter_mut()
            .rev()
            .zip(items[prefix..].iter().rev())
            .take_while(|(entry, item)| entry.key == key(item))
            .map(|(entry, item)| refresh(entry, item, build))
            .count();

        let old_end = old_len - suffix;
        let new_end = new_len - suffix;
        if prefix == old_end && prefix == new_end {
            return;
        }

        let mut old: Vec<Option<Entry<T, K, V>>> =
            self.entries.drain(prefix..old_end).map(Some).collect();
        let mut positions: HashMap<K, usize> = HashMap::with_capacity(old.len());
        for (position, entry) in old.iter().enumerate() {
            if let Some(entry) = entry {
                positions.insert(entry.key.clone(), position);
            }
        }

        let mut middle = Vec::with_capacity(new_end - prefix);
        let mut previous = Vec::with_capacity(new_end - prefix);
        for item in &items[prefix..new_end] {
            let key = (self.key)(item);
            // An append has no old middle to look in, so it pays only the one
            // hash of recording its key.
            let found = if positions.is_empty() {
                None
            } else {
                positions.remove(&key).and_then(|position| {
                    old.get_mut(position)
                        .and_then(Option::take)
                        .map(|entry| (position, entry))
                })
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
        for entry in old.into_iter().flatten() {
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
        let previous = std::mem::replace(&mut entry.value, value);
        entry.value.update(&mut entry.node, previous);
        entry.item = item.clone();
    }
}
