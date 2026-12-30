//! The running application, as its renderer sees it.

use std::rc::Rc;

use oxispan_core::flush;
use oxispan_protocol::{Batch, Event, NodeId};

use crate::components::{Pages, Split, Stack, Tabs};
use crate::host::{Describe, Host, Mounted};
use crate::store::{self, Guard};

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
/// then show what [`turn`](Self::turn) returns. There is one store per thread
/// and it lives exactly as long as this value.
pub struct App {
    host: Rc<Host>,
    sequence: u64,
    _root: Mounted,
    _guard: Guard,
}

impl App {
    /// Starts the application on the root that `build` returns. The first turn
    /// describes it whole. Ask for [`kept`](crate::kept()) inside `build`.
    ///
    /// # Panics
    ///
    /// When another `App` is alive on this thread, or when `kept` was asked for
    /// before the app started.
    pub fn launch<R: Root>(build: impl FnOnce() -> R) -> Self {
        Self::start(None, build)
    }

    /// Starts the application from saved bytes, adopted before `build` runs,
    /// so every [`kept`](crate::kept()) inside it takes its restored value.
    ///
    /// # Panics
    ///
    /// When another `App` is alive on this thread, or when `kept` was asked for
    /// before the app started.
    pub fn launch_from<R: Root>(bytes: &[u8], build: impl FnOnce() -> R) -> Self {
        Self::start(Some(bytes), build)
    }

    fn start<R: Root>(bytes: Option<&[u8]>, build: impl FnOnce() -> R) -> Self {
        let guard = Guard::start(bytes);
        let root = build();
        let host = Host::new();
        let root = root.mount(&host);
        root.place(NodeId::ROOT, None);
        Self {
            host,
            sequence: 0,
            _root: root,
            _guard: guard,
        }
    }

    /// The bytes of the kept values. One nested deeper than 128 levels is
    /// left out. One that would take the message over 256 KiB panics in a
    /// debug build and is left out in a release build.
    ///
    /// Takes the driver exclusively: call between turns, on the core thread,
    /// never inside `Signal::update` or an effect. Pending effects run first,
    /// so a value an effect writes is in the bytes.
    pub fn save(&mut self) -> Vec<u8> {
        flush();
        store::snapshot()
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

impl Drop for App {
    /// The pages go before the store does, and what they drop must not find it
    /// open.
    fn drop(&mut self) {
        store::close();
    }
}
