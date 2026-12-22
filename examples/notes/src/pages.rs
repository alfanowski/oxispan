//! What the app shows.

use ferrux::{Load, Page, Role, Row, Symbol, action, empty, failed, list, page, row, section};

use crate::model::{Note, Notes, Path, note};

pub(crate) fn notes_page(notes: &Notes, path: &Path) -> Page {
    let open = path.clone();
    let note_row = move |note: &Note| -> Row {
        let (open, target) = (open.clone(), note.clone());
        row(&note.name)
            .detail(format!("{} words", note.words))
            .on_open(move || open.update(|path| path.push(target.clone())))
    };
    let add = {
        let notes = notes.clone();
        move || {
            notes.update(|load| {
                if let Load::Ready(notes) = load {
                    let id = u32::try_from(notes.len()).unwrap_or(u32::MAX);
                    notes.insert(0, note(id, "New note", 0));
                }
            });
        }
    };
    let reload = {
        let notes = notes.clone();
        move || notes.set(Load::Loading)
    };

    page("Notes")
        .action(action("Add", add).symbol(Symbol::Add).role(Role::Primary))
        .content(list(notes, |note| note.id, note_row).otherwise(
            empty("No notes yet").detail("The ones you add will be here."),
            failed(
                "Couldn't load your notes",
                action("Try again", reload).symbol(Symbol::Retry),
            ),
        ))
}

pub(crate) fn note_page(note: &Note) -> Page {
    page(note.name.as_str())
        .content(section().item(row("Length").detail(format!("{} words", note.words))))
}
