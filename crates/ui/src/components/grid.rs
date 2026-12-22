use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::Kind;

use super::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mount, Mounted};
use crate::keyed::{Keyed, keyed};

/// A grid that has not said yet what it shows instead of its cells: see
/// [`otherwise`](Self::otherwise).
#[must_use = "a grid is not one until it says what stands in for its cells"]
pub struct GridCells<T, K> {
    keyed: Keyed<T, K>,
}

/// A grid of `source`: one cell per item, told apart by `key`.
///
/// Each cell is a picture with a title, and may open. `cell` is called again
/// only for items that changed, so it must read the item and nothing else.
pub fn grid<T, K>(
    source: &Signal<Load<Vec<T>>>,
    key: impl Fn(&T) -> K + 'static,
    cell: impl Fn(&T) -> Row + 'static,
) -> GridCells<T, K> {
    GridCells {
        keyed: keyed(source, key, cell),
    }
}

impl<T, K> GridCells<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    /// What the grid shows when there are no items, and when they could not be
    /// had.
    pub fn otherwise(self, empty: Empty, failed: Failed) -> Grid {
        let keyed = self.keyed;
        Grid(Rc::new(move |host| {
            keyed.mount(host, Kind::Grid, &empty, &failed)
        }))
    }
}

/// A keyed collection of cells side by side, with something to show when
/// there are none.
#[derive(Clone)]
pub struct Grid(Rc<Mount>);

impl Describe for Grid {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}
