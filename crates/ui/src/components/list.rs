use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::{Effect, Signal, untracked};
use ferrux_protocol::{Kind, Prop};

use super::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mount, Mounted};
use crate::keyed::{Keyed, Value};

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
            let host = Rc::clone(host);
            let mut node = host.create(Kind::List);
            let list = node.id;
            let source = self.source.clone();
            let (empty, failed) = (empty.clone(), failed.clone());
            let mut rows = Keyed::new(
                Rc::clone(&host),
                list,
                Kind::Row,
                Rc::clone(&self.key),
                Rc::clone(&self.row),
            );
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
                        node.place(list, None);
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

impl Value for Row {
    fn props(&self) -> Vec<Prop> {
        Row::props(self).collect()
    }

    fn listen(&self, node: &Mounted) {
        Row::listen(self, node);
    }
}
