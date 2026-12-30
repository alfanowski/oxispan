use std::fmt;

use oxispan_protocol::{NodeId, PropKey};

/// A rule of the protocol that a batch broke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Violation {
    /// A batch was lost, repeated or reordered.
    Sequence {
        /// The sequence number due.
        expected: u64,
        /// The one that came.
        found: u64,
    },
    /// An op names a node that is not in the tree.
    Unknown(NodeId),
    /// A node id was created twice.
    Duplicate(NodeId),
    /// The root was removed or moved.
    Root(NodeId),
    /// A node was placed inside itself.
    Cycle(NodeId),
    /// A node was placed after one that is not under the same parent.
    NotASibling {
        /// The node being placed.
        child: NodeId,
        /// The one it was to follow.
        sibling: NodeId,
    },
    /// A property was cleared that the node did not have.
    NothingToClear(NodeId, PropKey),
    /// A property was cleared that the core never clears.
    NeverCleared(NodeId, PropKey),
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sequence { expected, found } => {
                write!(f, "batch {found} came when {expected} was due")
            }
            Self::Unknown(id) => write!(f, "node {} is not in the tree", id.0),
            Self::Duplicate(id) => write!(f, "node {} was created twice", id.0),
            Self::Root(id) => write!(f, "node {} is the root, which stays", id.0),
            Self::Cycle(id) => write!(f, "node {} was placed inside itself", id.0),
            Self::NotASibling { child, sibling } => write!(
                f,
                "node {} was placed after {}, which has another parent",
                child.0, sibling.0
            ),
            Self::NothingToClear(id, key) => write!(f, "node {} has no {key:?} to clear", id.0),
            Self::NeverCleared(id, key) => {
                write!(
                    f,
                    "node {} clears {key:?}, which the core never clears",
                    id.0
                )
            }
        }
    }
}

impl std::error::Error for Violation {}
