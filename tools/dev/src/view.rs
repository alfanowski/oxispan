//! The connection's tree, id range and batch numbering across its cores.

use ferrux_headless::Headless;
use ferrux_protocol::{Batch, Event};

use crate::ids::IdSpace;
use crate::splice;

/// What one renderer has seen: its ids, its batches and the tree they make.
pub(crate) struct View {
    ids: IdSpace,
    tree: Headless,
    origin: u64,
    local: u64,
}

impl View {
    pub(crate) fn new() -> Self {
        Self {
            ids: IdSpace::new(),
            tree: Headless::new(),
            origin: 0,
            local: 0,
        }
    }

    /// A new core starts here: its ids above earlier ones, its batches next.
    pub(crate) fn restart_core(&mut self) {
        self.ids.restart();
        self.origin = self.origin.saturating_add(self.local);
        self.local = 0;
    }

    /// Admits one core batch and returns the ordinary batch for the renderer.
    ///
    /// # Errors
    ///
    /// When the batch sequence is wrong, an id runs out, or the tree refuses it.
    pub(crate) fn apply(&mut self, batch: &Batch) -> Result<Batch, String> {
        if self.local == 0 {
            if batch.sequence != 1 {
                return Err(format!(
                    "the first batch of a core is numbered {}, not 1",
                    batch.sequence
                ));
            }
            let shifted = self.ids.admit(batch).map_err(|error| error.to_string())?;
            let sequence = self
                .origin
                .checked_add(1)
                .ok_or_else(|| "the batch sequence ran out".to_owned())?;
            let spliced = splice::splice(&self.tree, shifted, sequence);
            self.tree
                .apply(&spliced)
                .map_err(|violation| format!("the splice broke the protocol: {violation}"))?;
            self.local = 1;
            Ok(spliced)
        } else {
            let expected = self
                .local
                .checked_add(1)
                .ok_or_else(|| "the core's batch sequence ran out".to_owned())?;
            if batch.sequence != expected {
                return Err(format!(
                    "the core sent batch {} when {expected} was due",
                    batch.sequence
                ));
            }
            let shifted = self.ids.admit(batch).map_err(|error| error.to_string())?;
            let sequence = self
                .origin
                .checked_add(batch.sequence)
                .ok_or_else(|| "the batch sequence ran out".to_owned())?;
            let global = Batch {
                sequence,
                ops: shifted.ops,
            };
            self.tree.apply(&global).map_err(|violation| {
                format!("the core sent a batch that breaks the protocol: {violation}")
            })?;
            self.local = batch.sequence;
            Ok(global)
        }
    }

    /// Whether the next batch is the first of a core.
    pub(crate) const fn first(&self) -> bool {
        self.local == 0
    }

    /// Brings a renderer event back; `None` when it names an earlier core.
    pub(crate) fn event(&self, event: &Event) -> Option<Event> {
        self.ids.event(event)
    }
}
