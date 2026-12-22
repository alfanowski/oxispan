use std::hash::Hash;
use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::Kind;

use super::{Empty, Failed, Load, Row};
use crate::host::{Describe, Host, Mount, Mounted};
use crate::keyed::{Keyed, keyed};

/// A carousel that has not said yet what it shows instead of its cards: see
/// [`otherwise`](Self::otherwise).
#[must_use = "a carousel is not one until it says what stands in for its cards"]
pub struct CarouselCells<T, K> {
    keyed: Keyed<T, K>,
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
) -> CarouselCells<T, K> {
    CarouselCells {
        keyed: keyed(source, key, cell),
    }
}

impl<T, K> CarouselCells<T, K>
where
    T: Clone + PartialEq + 'static,
    K: Clone + Eq + Hash + 'static,
{
    /// What the carousel shows when there are no items, and when they could
    /// not be had.
    pub fn otherwise(self, empty: Empty, failed: Failed) -> Carousel {
        let keyed = self.keyed;
        Carousel(Rc::new(move |host| {
            keyed.mount(host, Kind::Carousel, &empty, &failed, None)
        }))
    }
}

/// A keyed collection of cards along one line, with something to show when
/// there are none.
#[derive(Clone)]
pub struct Carousel(Rc<Mount>);

impl Describe for Carousel {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}
