use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::Kind;

use super::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mount, Mounted};
use crate::keyed::{Keyed, Refresh, keyed, refresh};

/// A list that has not said yet what it shows instead of its rows: see
/// [`otherwise`](Self::otherwise).
#[must_use = "a list is not one until it says what stands in for its rows"]
pub struct ListRows<T, K> {
    keyed: Keyed<T, K>,
    refresh: Option<Refresh>,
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
        keyed: keyed(source, key, row),
        refresh: None,
    }
}

impl<T, K> ListRows<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    /// Lets the user pull the list to ask for it again while `refreshing` is
    /// under way. `ask` runs on every pull.
    pub fn refresh(mut self, refreshing: &Signal<bool>, ask: impl Fn() + 'static) -> Self {
        self.refresh = Some(refresh(refreshing, ask));
        self
    }

    /// What the list shows when there are no items, and when they could not be
    /// had.
    pub fn otherwise(self, empty: Empty, failed: Failed) -> List {
        let (keyed, refresh) = (self.keyed, self.refresh);
        List(Rc::new(move |host| {
            keyed.mount(host, Kind::List, &empty, &failed, refresh.as_ref())
        }))
    }
}

/// A keyed collection of rows, with something to show when there are none.
#[derive(Clone)]
pub struct List(Rc<Mount>);

impl Describe for List {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}
