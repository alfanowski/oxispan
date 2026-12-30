//! Where a core's ids sit in the renderer's tree, and how an event comes back.

use oxispan_protocol::{Batch, Event, IdOverflow, NodeId, Op};

#[derive(Default)]
pub(crate) struct IdSpace {
    offset: u32,
    highest: u32,
}

impl IdSpace {
    #[cfg(test)]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// A new core starts above every id an earlier one used.
    pub(crate) const fn restart(&mut self) {
        self.offset = self.highest;
    }

    /// Moves `batch` into the renderer's ids, or says that they ran out.
    pub(crate) fn admit(&mut self, batch: &Batch) -> Result<Batch, IdOverflow> {
        let shifted = batch.shifted(i64::from(self.offset))?;
        self.highest = self.highest.max(highest(&shifted).unwrap_or(0));
        Ok(shifted)
    }

    /// `None` when the event names a node of an earlier core.
    pub(crate) fn event(&self, event: &Event) -> Option<Event> {
        event.brought_back(self.offset)
    }
}

fn highest(batch: &Batch) -> Option<u32> {
    let mut highest = 0_u32;
    let mut note = |id: NodeId| highest = highest.max(id.0);
    for op in &batch.ops {
        match op {
            Op::Create { id, .. }
            | Op::Set { id, .. }
            | Op::Clear { id, .. }
            | Op::Remove { id } => note(*id),
            Op::Place {
                parent,
                child,
                after,
            } => {
                note(*parent);
                note(*child);
                if let Some(after) = after {
                    note(*after);
                }
            }
        }
    }
    (highest != 0).then_some(highest)
}

#[cfg(test)]
mod tests {
    use oxispan_protocol::{Batch, Event, IdOverflow, Kind, NodeId, Op};

    use super::IdSpace;

    fn created(id: u32) -> Batch {
        Batch {
            sequence: 1,
            ops: vec![Op::Create {
                id: NodeId(id),
                kind: Kind::Page,
            }],
        }
    }

    #[test]
    fn a_new_core_starts_above_every_earlier_id() {
        let mut ids = IdSpace::new();
        let first = ids.admit(&created(5)).expect("fits");
        assert_eq!(first.ops, created(5).ops);
        ids.restart();
        let second = ids.admit(&created(2)).expect("fits");
        assert_eq!(
            second.ops,
            [Op::Create {
                id: NodeId(7),
                kind: Kind::Page,
            }]
        );
        assert_eq!(
            ids.event(&Event::Activated { id: NodeId(5) }),
            None,
            "an earlier core's node reaches nobody"
        );
        assert_eq!(
            ids.event(&Event::Activated { id: NodeId(7) }),
            Some(Event::Activated { id: NodeId(2) })
        );
    }

    #[test]
    fn running_out_of_ids_is_a_sentence_not_a_wrap() {
        let mut ids = IdSpace::new();
        ids.admit(&created(u32::MAX)).expect("the last id fits");
        ids.restart();
        let error = ids
            .admit(&created(1))
            .expect_err("there is no id after the last");
        assert_eq!(error, IdOverflow);
        assert!(error.to_string().contains("node ids ran out"));
    }
}
