//! The connection's tree, id range and batch numbering across its cores.

use oxispan_headless::Headless;
use oxispan_protocol::{Batch, Event, NodeId, Op};

use crate::ids::IdSpace;

/// What one renderer has seen: it takes a change of core for one more batch.
#[derive(Default)]
pub(crate) struct View {
    ids: IdSpace,
    tree: Headless,
    origin: u64,
    local: u64,
}

impl View {
    /// The next batch is the first of another core: new ids above the old ones, the same count of batches.
    pub(crate) fn restart_core(&mut self) {
        self.ids.restart();
        self.origin = self.origin.saturating_add(std::mem::take(&mut self.local));
    }

    pub(crate) fn apply(&mut self, batch: &Batch) -> Result<Batch, String> {
        let first = self.local == 0;
        let next = self
            .local
            .checked_add(1)
            .ok_or("the core's batch sequence ran out");
        let expected = if first { 1 } else { next? };
        if batch.sequence != expected {
            return Err(if first {
                format!(
                    "the first batch of a core is numbered {}, not 1",
                    batch.sequence
                )
            } else {
                format!(
                    "the core sent batch {} when {expected} was due",
                    batch.sequence
                )
            });
        }
        let shifted = self.ids.admit(batch).map_err(|error| error.to_string())?;
        let sequence = self
            .origin
            .checked_add(expected)
            .ok_or("the batch sequence ran out")?;
        let global = if first {
            splice(&self.tree, shifted, sequence)
        } else {
            Batch {
                sequence,
                ops: shifted.ops,
            }
        };
        self.tree.apply(&global).map_err(|violation| {
            let what = if first {
                "the splice"
            } else {
                "the core sent a batch that"
            };
            format!("{what} broke the protocol: {violation}")
        })?;
        self.local = expected;
        Ok(global)
    }

    pub(crate) const fn first(&self) -> bool {
        self.local == 0
    }

    /// The event for the core that runs now, or `None` when its node was of an earlier one.
    pub(crate) fn event(&self, event: &Event) -> Option<Event> {
        self.ids.event(event)
    }
}

/// Takes away what is on the screen and puts `shifted` there, in one batch.
pub(crate) fn splice(tree: &Headless, shifted: Batch, sequence: u64) -> Batch {
    let mut ops = Vec::new();
    if let Some(root) = tree.view(NodeId::ROOT) {
        for child in root.children() {
            ops.push(Op::Remove { id: *child });
        }
    }
    ops.extend(shifted.ops);
    Batch { sequence, ops }
}

#[cfg(test)]
mod tests {
    use oxispan_headless::Headless;
    use oxispan_protocol::{Batch, Kind, NodeId, Op};

    use super::splice;

    #[test]
    fn the_old_tree_goes_and_the_new_tree_arrives_in_one_batch() {
        let mut tree = Headless::new();
        tree.apply(&Batch {
            sequence: 1,
            ops: vec![
                Op::Create {
                    id: NodeId(1),
                    kind: Kind::Page,
                },
                Op::Place {
                    parent: NodeId::ROOT,
                    child: NodeId(1),
                    after: None,
                },
            ],
        })
        .expect("an old tree");
        let replacement = Batch {
            sequence: 1,
            ops: vec![
                Op::Create {
                    id: NodeId(11),
                    kind: Kind::Page,
                },
                Op::Place {
                    parent: NodeId::ROOT,
                    child: NodeId(11),
                    after: None,
                },
            ],
        };
        let batch = splice(&tree, replacement, 2);
        assert_eq!(batch.sequence, 2);
        assert_eq!(batch.ops[0], Op::Remove { id: NodeId(1) });
        tree.apply(&batch).expect("the splice is valid");
        assert!(tree.view(NodeId(1)).is_none());
        assert!(tree.view(NodeId(11)).is_some());
    }
}
