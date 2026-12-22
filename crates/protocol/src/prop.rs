//! What a node says about itself.

use crate::{Purpose, Role, Symbol};

/// One property of a node: always a meaning, never an appearance.
///
/// There is no colour, font, spacing or position here, by rule
/// (`docs/decisions/0002-no-graphic-parameters.md`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prop {
    /// The node's name: what a screen reader says first.
    Title(String),
    /// What completes the title.
    Detail(String),
    /// The idea its icon stands for.
    Symbol(Symbol),
    /// How much it matters.
    Role(Role),
    /// Whether it answers to the user now.
    Enabled(bool),
    /// Whether activating it leads somewhere.
    Opens(bool),
    /// What a field is for.
    Purpose(Purpose),
    /// A field's text, and the last edit the core had seen when it wrote it.
    ///
    /// The renderer owns the text being typed: it drops a write whose
    /// `revision` is older than its own.
    Text {
        /// The new text.
        value: String,
        /// The revision of the last [`TextEdited`](crate::Event::TextEdited)
        /// the core had received; `0` before any.
        revision: u64,
    },
    /// Whether a toggle is on.
    On(bool),
}

/// Which property a [`Prop`] sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum PropKey {
    /// [`Prop::Title`].
    Title = 0,
    /// [`Prop::Detail`].
    Detail = 1,
    /// [`Prop::Symbol`].
    Symbol = 2,
    /// [`Prop::Role`].
    Role = 3,
    /// [`Prop::Enabled`].
    Enabled = 4,
    /// [`Prop::Opens`].
    Opens = 5,
    /// [`Prop::Purpose`].
    Purpose = 6,
    /// [`Prop::Text`].
    Text = 7,
    /// [`Prop::On`].
    On = 8,
}

impl PropKey {
    /// The key's stable tag on the wire.
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// The key with this tag, if there is one.
    pub const fn from_tag(tag: u8) -> Option<Self> {
        Some(match tag {
            0 => Self::Title,
            1 => Self::Detail,
            2 => Self::Symbol,
            3 => Self::Role,
            4 => Self::Enabled,
            5 => Self::Opens,
            6 => Self::Purpose,
            7 => Self::Text,
            8 => Self::On,
            _ => return None,
        })
    }
}

impl Prop {
    /// Which property this is.
    pub const fn key(&self) -> PropKey {
        match self {
            Self::Title(_) => PropKey::Title,
            Self::Detail(_) => PropKey::Detail,
            Self::Symbol(_) => PropKey::Symbol,
            Self::Role(_) => PropKey::Role,
            Self::Enabled(_) => PropKey::Enabled,
            Self::Opens(_) => PropKey::Opens,
            Self::Purpose(_) => PropKey::Purpose,
            Self::Text { .. } => PropKey::Text,
            Self::On(_) => PropKey::On,
        }
    }
}
