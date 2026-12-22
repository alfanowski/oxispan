//! What the app knows.

use ferrux::{Load, Signal};

#[derive(Clone, PartialEq)]
pub(crate) struct Note {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) words: u32,
}

pub(crate) type Notes = Signal<Load<Vec<Note>>>;
pub(crate) type Path = Signal<Vec<Note>>;

pub(crate) fn note(id: u32, name: &str, words: u32) -> Note {
    Note {
        id,
        name: name.to_owned(),
        words,
    }
}
