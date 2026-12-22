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
mod components;
mod dynamic;
mod host;
mod order;

pub use app::App;
pub use components::{
    Action, Empty, Failed, Field, List, ListRows, Load, Page, PageContent, Row, Section,
    SectionContent, Stack, Toggle, action, empty, failed, field, list, page, row, section, stack,
    toggle,
};
pub use dynamic::Dynamic;
pub use ferrux_core::{Effect, Signal, untracked};
pub use ferrux_protocol::{Batch, Event, Purpose, Role, Symbol};
