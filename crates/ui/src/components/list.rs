use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::{Effect, Signal, untracked};
use ferrux_protocol::{Kind, NodeId};

use super::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mount, Mounted};
use crate::order::staying;

/// A list that has not said yet what it shows instead of its rows: see
/// [`otherwise`](Self::otherwise).
#[must_use = "a list is not one until it says what stands in for its rows"]
pub struct ListRows<T, K> {
    source: Signal<Load<Vec<T>>>,
    key: Rc<dyn Fn(&T) -> K>,
    row: Rc<dyn Fn(&T) -> Row>,
}

/// A list of `source`: one row per item, told apart by `key`.
///
/// `key` says that an item is the same one even if it changed or moved, and
/// has to be unique. `row` is called again only for items that changed, so it
/// must read the item and nothing else.
pub fn list<T, K>(
    source: &Signal<Load<Vec<T>>>,
    key: impl Fn(&T) -> K + 'static,
    row: impl Fn(&T) -> Row + 'static,
) -> ListRows<T, K> {
    ListRows {
        source: source.clone(),
        key: Rc::new(key),
        row: Rc::new(row),
    }
}

impl<T, K> ListRows<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    /// What the list shows when there are no items, and when they could not be
    /// had.
    pub fn otherwise(self, empty: Empty, failed: Failed) -> List {
        List(Rc::new(move |host| {
            let mut node = host.create(Kind::List);
            let source = self.source.clone();
            let (empty, failed) = (empty.clone(), failed.clone());
            let mut rows = Rows {
                host: Rc::clone(host),
                list: node.id,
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
                        node.place(rows.list, None);
                        stand_in = Some((wanted, node));
                    }
                });
            }));
            node
        }))
    }
}

/// What a list shows in place of its rows.
#[derive(Clone, Copy, PartialEq)]
enum StandIn {
    Loading,
    Empty,
    Failed,
}

/// A keyed collection of rows, with something to show when there are none.
#[derive(Clone)]
pub struct List(Rc<Mount>);

impl Describe for List {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}

/// The rows on the screen.
struct Rows<T, K> {
    host: Rc<Host>,
    list: NodeId,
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
                debug_assert!(unique, "two items of a list have the same key");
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
                entry.node.place(self.list, above);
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
            row.update(&entry.node, &entry.row);
            entry.row = row;
            entry.item = item.clone();
        }
        entry
    }
}
