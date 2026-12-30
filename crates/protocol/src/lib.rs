//! The wire contract between the Oxispan core and its native renderers.
//!
//! The core speaks in [`Batch`]es of [`Op`]s; a renderer answers with
//! [`Event`]s. Both cross the boundary as bytes, through [`Batch::encode`] and
//! [`Event::decode`]. Nothing here says how anything looks: a renderer
//! receives a *kind* and what it *means*, and picks the system component.
//!
//! The rules a renderer must follow are in `docs/spec/protocol.md`.

mod ask;
mod color;
mod coordinate;
mod event;
mod moment;
mod op;
mod prop;
mod value;
mod vocabulary;
mod wire;

pub use ask::{Answer, Contact, Credential, File, Place, Request};
pub use color::Color;
pub use coordinate::Coordinate;
pub use event::Event;
pub use moment::{Date, DateTime, Moment, Time};
pub use op::{Batch, IdOverflow, NodeId, Op};
pub use prop::{Prop, Range, Source, Span};
pub use value::Value;
pub use vocabulary::{
    AnswerTag, EventTag, Kind, PropKey, Purpose, Refusal, RequestTag, Role, Symbol,
};
pub use wire::DecodeError;

/// The version of the wire format, the first byte of every message.
///
/// Core and renderer ship in the same binary, so a mismatch is a build
/// mistake: it is detected and refused, never negotiated.
pub const WIRE_VERSION: u8 = 1;
