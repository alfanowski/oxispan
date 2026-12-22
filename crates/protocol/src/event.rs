//! What a renderer tells the core.

use crate::wire::{Reader, Writer};
use crate::{DecodeError, NodeId};

/// Something the user did, already finished: a gesture still under way stays
/// in the renderer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A row or an action was activated.
    Activated {
        /// The node.
        id: NodeId,
    },
    /// A field's text changed under the user's hands.
    TextEdited {
        /// The field.
        id: NodeId,
        /// The whole text, after the edit.
        text: String,
        /// The field's edit count, from 1 and growing.
        revision: u64,
    },
    /// A toggle was switched.
    Toggled {
        /// The toggle.
        id: NodeId,
        /// Its new position.
        on: bool,
    },
    /// The user left a page, and the transition is over: a back swipe that
    /// was abandoned half way sends nothing.
    Left {
        /// The page.
        id: NodeId,
    },
}

const ACTIVATED: u8 = 0;
const TEXT_EDITED: u8 = 1;
const TOGGLED: u8 = 2;
const LEFT: u8 = 3;

impl Event {
    /// The node it happened to.
    pub const fn id(&self) -> NodeId {
        match self {
            Self::Activated { id }
            | Self::TextEdited { id, .. }
            | Self::Toggled { id, .. }
            | Self::Left { id } => *id,
        }
    }

    /// The event as bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::new();
        match self {
            Self::Activated { id } => {
                out.byte(ACTIVATED);
                out.id(*id);
            }
            Self::TextEdited { id, text, revision } => {
                out.byte(TEXT_EDITED);
                out.id(*id);
                out.text(text);
                out.varint(*revision);
            }
            Self::Toggled { id, on } => {
                out.byte(TOGGLED);
                out.id(*id);
                out.flag(*on);
            }
            Self::Left { id } => {
                out.byte(LEFT);
                out.id(*id);
            }
        }
        out.finish()
    }

    /// The event in `bytes`.
    ///
    /// # Errors
    ///
    /// When the bytes are not exactly one event of this wire version.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut input = Reader::new(bytes)?;
        let event = match input.byte()? {
            ACTIVATED => Self::Activated { id: input.id()? },
            TEXT_EDITED => Self::TextEdited {
                id: input.id()?,
                text: input.text()?,
                revision: input.varint()?,
            },
            TOGGLED => Self::Toggled {
                id: input.id()?,
                on: input.flag()?,
            },
            LEFT => Self::Left { id: input.id()? },
            tag => return Err(DecodeError::UnknownTag { what: "event", tag }),
        };
        input.finish()?;
        Ok(event)
    }
}
