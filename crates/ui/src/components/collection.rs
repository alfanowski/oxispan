use std::cell::Cell;
use std::hash::Hash;
use std::rc::Rc;

use oxispan_core::{Effect, Signal, untracked};
use oxispan_protocol::{Event, Kind, Op, Prop};

use super::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mount, Mounted};
use crate::keyed::Keyed;

/// A collection that can be asked for again, and whether that is under way.
struct Refresh {
    signal: Signal<bool>,
    ask: Rc<dyn Fn()>,
}

/// A keyed collection that has not said yet what it shows instead of its
/// items: see [`otherwise`](Self::otherwise).
#[must_use = "a collection is not one until it says what stands in for its items"]
pub struct CollectionRows<T, K> {
    kind: Kind,
    source: Signal<Load<Vec<T>>>,
    key: Rc<dyn Fn(&T) -> K>,
    row: Rc<dyn Fn(&T) -> Row>,
    refresh: Option<Refresh>,
}

fn collection<T, K>(
    source: &Signal<Load<Vec<T>>>,
    key: impl Fn(&T) -> K + 'static,
    row: impl Fn(&T) -> Row + 'static,
    kind: Kind,
) -> CollectionRows<T, K> {
    CollectionRows {
        kind,
        source: source.clone(),
        key: Rc::new(key),
        row: Rc::new(row),
        refresh: None,
    }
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
) -> CollectionRows<T, K> {
    collection(source, key, row, Kind::List)
}

/// A grid of `source`: one cell per item, told apart by `key`.
///
/// Each cell is a picture with a title, and may open. `cell` is called again
/// only for items that changed, so it must read the item and nothing else.
pub fn grid<T, K>(
    source: &Signal<Load<Vec<T>>>,
    key: impl Fn(&T) -> K + 'static,
    cell: impl Fn(&T) -> Row + 'static,
) -> CollectionRows<T, K> {
    collection(source, key, cell, Kind::Grid)
}

/// A carousel of `source`: one card per item, told apart by `key`, along one
/// line.
///
/// Each card is the same picture with a title as a grid cell, and may open.
/// `cell` is called again only for items that changed.
pub fn carousel<T, K>(
    source: &Signal<Load<Vec<T>>>,
    key: impl Fn(&T) -> K + 'static,
    cell: impl Fn(&T) -> Row + 'static,
) -> CollectionRows<T, K> {
    collection(source, key, cell, Kind::Carousel)
}

impl<T, K> CollectionRows<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    /// Lets the user pull the collection to ask for it again while
    /// `refreshing` is under way. `ask` runs on every pull.
    pub fn refresh(mut self, refreshing: &Signal<bool>, ask: impl Fn() + 'static) -> Self {
        self.refresh = Some(Refresh {
            signal: refreshing.clone(),
            ask: Rc::new(ask),
        });
        self
    }

    /// What the collection shows when there are no items, and when they could
    /// not be had.
    pub fn otherwise(self, empty: Empty, failed: Failed) -> Collection {
        let Self {
            kind,
            source,
            key,
            row,
            refresh,
        } = self;
        Collection(Rc::new(move |host| {
            let mut node = host.create(kind);
            if let Some(refresh) = &refresh {
                bind_refresh(&mut node, refresh);
            }
            let host = Rc::clone(host);
            let (source, key, row) = (source.clone(), Rc::clone(&key), Rc::clone(&row));
            let collection = node.id;
            let (empty, failed) = (empty.clone(), failed.clone());
            let mut rows = Keyed::new(Rc::clone(&host), collection, key, row);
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
                            StandIn::Loading => host.create(Kind::Loading),
                            StandIn::Empty => empty.mount(&host),
                            StandIn::Failed => failed.mount(&host),
                        });
                        node.place(collection, None);
                        stand_in = Some((wanted, node));
                    }
                });
            }));
            node
        }))
    }
}

/// What a collection shows in place of its rows.
#[derive(Clone, Copy, PartialEq)]
enum StandIn {
    Loading,
    Empty,
    Failed,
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

/// A keyed collection of rows, with something to show when there are none.
#[derive(Clone)]
pub struct Collection(Rc<Mount>);

impl Describe for Collection {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}
