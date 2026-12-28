//! What the core tells a renderer.

use crate::wire::{Reader, Writer};
use crate::{DecodeError, Kind, Prop, PropKey};

/// A node's identity, never reused while the app runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl NodeId {
    /// The node every tree hangs from: a renderer has it before any batch.
    pub const ROOT: Self = Self(0);
}

/// One change to the tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// A new node, attached to nothing yet.
    Create {
        /// The new node.
        id: NodeId,
        /// What it is.
        kind: Kind,
    },
    /// `id` now says `prop`, in place of what it said for the same key.
    Set {
        /// The node.
        id: NodeId,
        /// The property.
        prop: Prop,
    },
    /// `id` no longer says anything for `key`.
    Clear {
        /// The node.
        id: NodeId,
        /// The property.
        key: PropKey,
    },
    /// `child` goes under `parent`, right after `after` or first when there is
    /// none. A child already attached moves.
    ///
    /// Positions are named by sibling, not by index: an index would mean
    /// something different at every step of a reorder.
    Place {
        /// The parent.
        parent: NodeId,
        /// The node to place.
        child: NodeId,
        /// The sibling it follows.
        after: Option<NodeId>,
    },
    /// `id` and everything under it are gone.
    Remove {
        /// The node.
        id: NodeId,
    },
}

/// The changes of one turn of the core, shown together,
/// between two frames.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// Position in the stream, from 1 and without gaps.
    pub sequence: u64,
    /// The changes, in order.
    pub ops: Vec<Op>,
}

const CREATE: u8 = 0;
const SET: u8 = 1;
const CLEAR: u8 = 2;
const PLACE: u8 = 3;
const REMOVE: u8 = 4;

impl Batch {
    /// The batch as bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::new();
        out.varint(self.sequence);
        out.length(self.ops.len());
        for op in &self.ops {
            op.write(&mut out);
        }
        out.finish()
    }

    /// The batch in `bytes`.
    ///
    /// # Errors
    ///
    /// When the bytes are not exactly one batch of this wire version.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut input = Reader::new(bytes)?;
        let sequence = input.varint()?;
        let count = input.length()?;
        // Not `with_capacity(count)`: the count is still only a claim.
        let ops = (0..count)
            .map(|_| Op::read(&mut input))
            .collect::<Result<_, _>>()?;
        input.finish()?;
        Ok(Self { sequence, ops })
    }
}

impl Op {
    fn write(&self, out: &mut Writer) {
        match self {
            Self::Create { id, kind } => {
                out.byte(CREATE);
                out.id(*id);
                out.byte(kind.tag());
            }
            Self::Set { id, prop } => {
                out.byte(SET);
                out.id(*id);
                out.prop(prop);
            }
            Self::Clear { id, key } => {
                out.byte(CLEAR);
                out.id(*id);
                out.byte(key.tag());
            }
            Self::Place {
                parent,
                child,
                after,
            } => {
                out.byte(PLACE);
                out.id(*parent);
                out.id(*child);
                // The root follows nobody, so its id stands for "first".
                out.id(after.unwrap_or(NodeId::ROOT));
            }
            Self::Remove { id } => {
                out.byte(REMOVE);
                out.id(*id);
            }
        }
    }

    fn read(input: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(match input.byte()? {
            CREATE => Self::Create {
                id: input.id()?,
                kind: input.tagged("kind", Kind::from_tag)?,
            },
            SET => Self::Set {
                id: input.id()?,
                prop: input.prop()?,
            },
            CLEAR => Self::Clear {
                id: input.id()?,
                key: input.tagged("property to clear", |tag| {
                    PropKey::from_tag(tag).filter(|key| key.clearable())
                })?,
            },
            PLACE => Self::Place {
                parent: input.id()?,
                child: input.id()?,
                after: Some(input.id()?).filter(|after| *after != NodeId::ROOT),
            },
            REMOVE => Self::Remove { id: input.id()? },
            tag => return Err(DecodeError::UnknownTag { what: "op", tag }),
        })
    }
}
