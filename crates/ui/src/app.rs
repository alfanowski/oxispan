//! The running application, as its renderer sees it.

use std::rc::Rc;

use ferrux_core::flush;
use ferrux_protocol::{Batch, Event, NodeId};

use crate::components::{Pages, Split, Stack, Tabs};
use crate::host::{Describe, Host, Mounted};

/// What an application can start on: a [`Stack`], several under [`Tabs`], or
/// one of the screens that hold pages itself.
pub trait Root: Describe {}

impl Root for Pages {}
impl Root for Split {}
impl Root for Stack {}
impl Root for Tabs {}

/// A running application.
///
/// The renderer's loop is: [`dispatch`](Self::dispatch) what the user did,
/// then show what [`turn`](Self::turn) returns.
pub struct App {
    host: Rc<Host>,
    sequence: u64,
    _root: Mounted,
}

impl App {
    /// Starts the application on `root`. The first turn describes it whole.
    pub fn launch(root: &impl Root) -> Self {
        let host = Host::new();
        let root = root.mount(&host);
        root.place(NodeId::ROOT, None);
        Self {
            host,
            sequence: 0,
            _root: root,
        }
    }

    /// Hands the application something the user did.
    ///
    /// An event for a node already gone is dropped: the user acted on what was
    /// still on the screen. That holds within a turn too: what the events before
    /// this one removed is gone before it is heard.
    pub fn dispatch(&self, event: &Event) {
        flush();
        self.host.dispatch(event);
    }

    /// Lets every change since the last turn take effect, and returns what the
    /// renderer has to change, or `None` when that is nothing.
    pub fn turn(&mut self) -> Option<Batch> {
        flush();
        let ops = self.host.take_ops();
        if ops.is_empty() {
            return None;
        }
        self.sequence += 1;
        Some(Batch {
            sequence: self.sequence,
            ops,
        })
    }
}
