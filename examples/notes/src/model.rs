//! What the app knows, and what can happen to it.

use std::time::Duration;

use oxispan::{Load, Signal, Time, kept, spawn};

/// A note.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) words: u32,
}

impl Note {
    /// A note called `name`.
    pub fn new(id: u32, name: &str, words: u32) -> Self {
        Self {
            id,
            name: name.to_owned(),
            words,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Template {
    Blank,
    Checklist,
    Letter,
}

/// Everything the app remembers. A clone is another handle on the same state.
#[derive(Clone)]
pub struct State {
    pub(crate) tab: Signal<usize>,
    pub(crate) notes: Signal<Load<Vec<Note>>>,
    pub(crate) path: Signal<Vec<u32>>,
    pub(crate) adding: Signal<Option<()>>,
    pub(crate) draft: Signal<String>,
    pub(crate) reminder: Signal<bool>,
    pub(crate) reminder_time: Signal<Time>,
    pub(crate) template: Signal<Template>,
    pub(crate) goal: Signal<f64>,
}

impl State {
    /// An app whose notes have not been read yet.
    ///
    /// # Panics
    ///
    /// When one of the kept names already holds another type.
    pub fn new() -> Self {
        Self {
            tab: kept("tab", 0),
            notes: Signal::new(Load::Loading),
            path: kept("path", Vec::new()),
            adding: kept("adding", None),
            draft: kept("draft", String::new()),
            reminder: Signal::new(true),
            reminder_time: Signal::new(Time::new(9, 30).expect("nine thirty is a time")),
            template: Signal::new(Template::Blank),
            goal: Signal::new(300.0),
        }
    }

    /// Reads the notes, slowly and somewhere else, as a real app would.
    pub(crate) fn load(&self) {
        self.notes.set(Load::Loading);
        let state = self.clone();
        let read = || {
            std::thread::sleep(Duration::from_millis(400));
            vec![
                Note::new(0, "Shopping list", 32),
                Note::new(1, "Packing", 50),
                Note::new(2, "Books to read", 18),
                Note::new(3, "Garden plan", 74),
            ]
        };
        spawn(read, move |notes| state.show(notes));
    }

    /// Whether the notes are here.
    pub(crate) fn ready(&self) -> bool {
        self.notes.with(|load| matches!(load, Load::Ready(_)))
    }

    /// What `say` says of the note with this id, or nothing until it is here.
    pub(crate) fn about(&self, id: u32, say: impl FnOnce(&Note) -> String) -> String {
        self.notes
            .with(|load| match load {
                Load::Ready(notes) => notes.iter().find(|note| note.id == id).map(say),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// Shows `notes`, and closes the pages of those no longer there.
    pub fn show(&self, notes: Vec<Note>) {
        self.notes.set(Load::Ready(notes));
        self.close_missing();
    }

    /// Changes the notes, if they are here.
    pub fn edit(&self, change: impl FnOnce(&mut Vec<Note>)) {
        self.notes.update(|load| {
            if let Load::Ready(notes) = load {
                change(notes);
            }
        });
        self.close_missing();
    }

    fn close_missing(&self) {
        self.notes.with(|load| {
            if let Load::Ready(notes) = load {
                self.path
                    .update(|path| path.retain(|id| notes.iter().any(|note| note.id == *id)));
            }
        });
    }

    /// Opens the page of the note with this id.
    pub(crate) fn open(&self, id: u32) {
        self.path.update(|path| path.push(id));
    }

    /// Opens the sheet for a new note.
    pub(crate) fn start_adding(&self) {
        if self.ready() {
            self.draft.set(String::new());
            self.adding.set(Some(()));
        }
    }

    /// Adds the note being typed, on top.
    pub(crate) fn finish_adding(&self) {
        let name = self.draft.with(|draft| draft.trim().to_owned());
        if name.is_empty() || !self.ready() {
            return;
        }
        self.edit(|notes| {
            let id = notes.iter().map(|note| note.id + 1).max().unwrap_or(0);
            notes.insert(0, Note::new(id, &name, 0));
        });
        self.adding.set(None);
    }

    /// Deletes a note, and leaves its page.
    pub(crate) fn delete(&self, id: u32) {
        self.edit(|notes| notes.retain(|note| note.id != id));
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}
