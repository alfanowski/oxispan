use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::Kind;

use crate::host::{Describe, Host, Mounted};

/// What the user looks for in a page, kept equal to a signal.
#[derive(Clone)]
pub struct Search {
    query: Signal<String>,
}

/// A search field that edits `query`.
///
/// Cancelling the search empties `query`; the renderer reports the empty text
/// under the same revision rule as a [`Field`](super::Field).
pub fn search(query: &Signal<String>) -> Search {
    Search {
        query: query.clone(),
    }
}

impl Describe for Search {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Search);
        node.edit(&self.query);
        node
    }
}
