//! Fine-grained reactive state for Ferrux.
//!
//! A [`Signal`] holds a value; an [`Effect`] runs a closure again whenever a
//! signal it read has changed. Nothing runs at the moment of a change: effects
//! wait for [`flush`], so any number of changes made together are seen
//! together, and a half-updated state is never observed.
//!
//! ```
//! use ferrux_core::{Effect, Signal, flush};
//!
//! let name = Signal::new("Ada");
//! let seen = Signal::new(String::new());
//! let _greeting = Effect::new({
//!     let (name, seen) = (name.clone(), seen.clone());
//!     move || seen.set(format!("Hello, {}", name.get()))
//! });
//!
//! name.set("Grace");
//! assert_eq!(seen.get(), "Hello, Ada");
//! flush();
//! assert_eq!(seen.get(), "Hello, Grace");
//! ```
//!
//! State lives on one thread, the core thread, and none of these types can
//! leave it: that is what makes locks unnecessary.

mod effect;
mod signal;
mod store;

pub use effect::{Effect, flush, untracked};
pub use signal::Signal;
pub use store::{CodecInput, Kept, forget, kept, restore as restore_kept, snapshot as save_kept};
#[doc(hidden)]
pub use store::{read_string as kept_read_string, write_len as kept_write_len};
