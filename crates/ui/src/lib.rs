//! The semantic vocabulary of Ferrux.
//!
//! A page is described by what it means. Which control that becomes, where it
//! sits and how it moves is the platform's business.
//!
//! ```
//! use ferrux::{Load, Row, Signal, action, empty, failed, list, page, row};
//!
//! #[derive(Clone, PartialEq)]
//! struct Note { id: u32, name: String, words: u32 }
//!
//! fn note_row(note: &Note) -> Row {
//!     row(&note.name).detail(format!("{} words", note.words))
//! }
//!
//! let notes = Signal::new(Load::<Vec<Note>>::Loading);
//! let reload = || { /* ask for them again */ };
//!
//! let page = page("Notes").content(
//!     list(&notes, |note| note.id, note_row).otherwise(
//!         empty("No notes yet"),
//!         failed("Couldn't load your notes", action("Try again", reload)),
//!     ),
//! );
//! ```
//!
//! A list has to say what it shows when there is nothing to show. One that
//! does not is not a list yet, and does not compile:
//!
//! ```compile_fail
//! use ferrux::{Load, Signal, list, page, row};
//!
//! let names = Signal::new(Load::Ready(vec!["Ada".to_owned()]));
//! page("People").content(list(&names, String::clone, |name| row(name)));
//! ```

mod app;
mod ask;
mod components;
pub mod custom;
mod dynamic;
mod elsewhere;
mod fingerprint;
mod host;
mod kept;
mod keyed;
mod order;
mod runtime;

pub use app::{App, Root};
pub use components::*;
pub use dynamic::Dynamic;
pub use elsewhere::{Native, OnlyOn};
pub use ferrux_core::{CodecInput, Effect, Kept, Signal, forget, kept, untracked};
#[doc(hidden)]
pub use ferrux_core::{kept_read_string as __kept_read_string, kept_write_len as __kept_write_len};
pub use ferrux_protocol::{
    Batch, Color, Contact, Coordinate, Credential, Date, DateTime, Event, File, Moment, Place,
    Purpose, Refusal, Role, Source, Symbol, Time,
};
pub use runtime::{Runtime, spawn};
