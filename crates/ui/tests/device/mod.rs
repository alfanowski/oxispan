//! What the tests of whole applications share.

#![allow(dead_code, reason = "each test uses its own part")]

use oxispan::{App, Body, Page, Root, Signal, stack};
use oxispan_headless::Headless;
use oxispan_protocol::{Batch, Event, Kind, NodeId, Op, Prop, PropKey};

/// An application and its renderer, talking in bytes as on a device.
pub(crate) struct Device {
    pub(crate) app: App,
    pub(crate) screen: Headless,
}

impl Device {
    pub(crate) fn launch<R: Root>(build: impl FnOnce() -> R) -> Self {
        let mut device = Self {
            app: App::launch(build),
            screen: Headless::new(),
        };
        device.turn();
        device
    }

    pub(crate) fn page<S: Body + 'static>(page: Page<S>) -> Self {
        Self::launch(|| {
            stack(
                page,
                &Signal::new(Vec::<()>::new()),
                |()| -> Page<oxispan::Blank> { unreachable!("nothing is pushed") },
            )
        })
    }

    /// Runs one turn and returns the ops it took.
    pub(crate) fn turn(&mut self) -> Vec<Op> {
        let Some(batch) = self.app.turn() else {
            return Vec::new();
        };
        let batch = Batch::decode(&batch.encode()).expect("the batch is well formed");
        self.screen
            .apply(&batch)
            .unwrap_or_else(|violation| panic!("{violation}"));
        batch.ops
    }

    pub(crate) fn send(&mut self, event: &Event) -> Vec<Op> {
        let event = Event::decode(&event.encode()).expect("the event is well formed");
        self.app.dispatch(&event);
        self.turn()
    }

    pub(crate) fn find(&self, kind: Kind, title: &str) -> NodeId {
        self.screen
            .find(kind, title)
            .unwrap_or_else(|| panic!("no {kind:?} {title:?} in:\n{}", self.screen))
    }

    pub(crate) fn has(&self, kind: Kind, title: &str) -> bool {
        self.screen.find(kind, title).is_some()
    }

    pub(crate) fn prop(&self, id: NodeId, key: PropKey) -> Option<&Prop> {
        self.screen.view(id).and_then(|view| view.prop(key))
    }
}
