//! What the figures say about size, taken from real batches.

use oxispan::{App, Load, Role, Signal, Symbol, action, empty, failed, list, page, row, stack};
use oxispan_protocol::{Batch, Event, Kind, Op};

#[derive(Clone, PartialEq)]
struct Note {
    id: usize,
    name: String,
    words: usize,
}

fn note(id: usize) -> Note {
    Note {
        id,
        name: format!("Note {id}"),
        words: 32,
    }
}

/// An app that shows `count` notes, and its first batch.
fn launch(count: usize) -> (App, Signal<Load<Vec<Note>>>, Batch) {
    let notes = Signal::new(Load::Ready((0..count).map(note).collect::<Vec<_>>()));
    let add = {
        let notes = notes.clone();
        move || edit(&notes, |notes| notes.insert(0, note(notes.len())))
    };
    let page = page("Notes")
        .action(action("Add", add).symbol(Symbol::Add).role(Role::Primary))
        .content(
            list(
                &notes,
                |note| note.id,
                |note| row(&note.name).detail(format!("{} words", note.words)),
            )
            .otherwise(
                empty("No notes yet"),
                failed("Couldn't load your notes", action("Try again", || {})),
            ),
        );
    let mut app = App::launch(|| {
        stack(
            page,
            &Signal::new(Vec::<()>::new()),
            |()| -> oxispan::Page<oxispan::Blank> { unreachable!("nothing is pushed") },
        )
    });
    let first = app.turn().expect("a launch describes the app");
    (app, notes, first)
}

fn edit(notes: &Signal<Load<Vec<Note>>>, change: impl FnOnce(&mut Vec<Note>)) {
    notes.update(|load| {
        if let Load::Ready(notes) = load {
            change(notes);
        }
    });
}

/// The bytes it takes to change one row out of `rows`.
pub(crate) struct Cost {
    pub(crate) rows: usize,
    /// What Oxispan sends.
    pub(crate) change: usize,
    /// The whole page described again, in the same format.
    pub(crate) page: usize,
}

pub(crate) fn costs() -> [Cost; 4] {
    [10, 100, 1_000, 10_000].map(|rows| {
        let (mut app, notes, first) = launch(rows);
        edit(&notes, |notes| notes[rows / 2].words = 50);
        let change = app.turn().expect("a row changed");
        Cost {
            rows,
            change: change.encode().len(),
            page: first.encode().len(),
        }
    })
}

/// What crosses the boundary when a note is added.
pub(crate) struct Tap {
    pub(crate) event_bytes: usize,
    pub(crate) ops: usize,
    pub(crate) batch_bytes: usize,
}

pub(crate) fn tap() -> Tap {
    let (mut app, _notes, first) = launch(2);
    let id = first
        .ops
        .iter()
        .find_map(|op| match op {
            Op::Create {
                id,
                kind: Kind::Action,
            } => Some(*id),
            _ => None,
        })
        .expect("the page has an action");
    let event = Event::Activated { id };
    app.dispatch(&event);
    let batch = app.turn().expect("a note was added");
    Tap {
        event_bytes: event.encode().len(),
        ops: batch.ops.len(),
        batch_bytes: batch.encode().len(),
    }
}
