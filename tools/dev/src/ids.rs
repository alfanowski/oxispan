//! Where a core's ids sit in the renderer's tree, and how an event comes back.

use ferrux_protocol::{Batch, Event, IdOverflow, NodeId, Op};

/// The ids the renderer has seen so far, and the window of the current core.
pub(crate) struct IdSpace {
    offset: u32,
    highest: u32,
}

impl IdSpace {
    /// Before any core has spoken.
    pub(crate) const fn new() -> Self {
        Self {
            offset: 0,
            highest: 0,
        }
    }

    /// Starts a new core above every id any earlier core used.
    pub(crate) const fn restart(&mut self) {
        self.offset = self.highest;
    }

    /// Moves `batch` into the renderer's ids, remembering the highest used.
    ///
    /// # Errors
    ///
    /// When any id would leave `1..=u32::MAX`.
    pub(crate) fn admit(&mut self, batch: &Batch) -> Result<Batch, IdOverflow> {
        let shifted = batch.shifted(i64::from(self.offset))?;
        if let Some(highest) = highest(&shifted) {
            self.highest = self.highest.max(highest);
        }
        Ok(shifted)
    }

    /// Brings a renderer event back; `None` when it names an earlier core.
    pub(crate) fn event(&self, event: &Event) -> Option<Event> {
        event.brought_back(self.offset)
    }
}

fn highest(batch: &Batch) -> Option<u32> {
    let mut highest: Option<u32> = None;
    let mut note = |id: NodeId| {
        if id != NodeId::ROOT {
            highest = Some(highest.map_or(id.0, |current| current.max(id.0)));
        }
    };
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
    highest
}

#[cfg(test)]
mod tests {
    use ferrux_protocol::{Batch, Event, IdOverflow, Kind, NodeId, Op};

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
