use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::Kind;

use super::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mount, Mounted};
use crate::keyed::{Keyed, Refresh, keyed};

/// A keyed collection that has not said yet what it shows instead of its
/// items: see [`otherwise`](Self::otherwise).
#[must_use = "a collection is not one until it says what stands in for its items"]
pub struct CollectionRows<T, K> {
    kind: Kind,
    keyed: Keyed<T, K>,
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
        keyed: keyed(source, key, row),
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
            keyed,
            refresh,
        } = self;
        Collection(Rc::new(move |host| {
            keyed.mount(host, kind, &empty, &failed, refresh.as_ref())
        }))
    }
}

/// A keyed collection of rows, with something to show when there are none.
#[derive(Clone)]
pub struct Collection(Rc<Mount>);

impl Describe for Collection {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}
