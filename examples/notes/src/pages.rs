//! What the app shows.

use oxispan::{
    Page, Role, Row, Symbol, Tabs, action, choice, confirm, empty, failed, field, list, menu, page,
    row, section, slider, stack, tabs, text, time_picker, toggle,
};

use crate::model::{Note, State, Template};

pub(crate) fn root(state: &State) -> Tabs {
    let note = {
        let state = state.clone();
        move |id: &u32| note_page(&state, *id)
    };
    let nowhere = oxispan::Signal::new(Vec::<()>::new());
    tabs(&state.tab)
        .tab(
            "Notes",
            Symbol::Document,
            stack(notes_page(state), &state.path, note),
        )
        .tab(
            "Settings",
            Symbol::Settings,
            stack(settings_page(state), &nowhere, |()| page("")),
        )
}

fn notes_page(state: &State) -> Page {
    let note_row = {
        let state = state.clone();
        move |note: &Note| -> Row {
            let (state, id) = (state.clone(), note.id);
            row(&note.name)
                .detail(format!("{} words", note.words))
                .on_open(move || state.open(id))
        }
    };
    let ready = {
        let state = state.clone();
        move || state.ready()
    };
    let add = {
        let state = state.clone();
        move || state.start_adding()
    };
    let reload = {
        let state = state.clone();
        move || state.load()
    };
    let new_note = {
        let state = state.clone();
        move |(): &()| new_note_page(&state)
    };

    page("Notes")
        .action(
            action("Add", add.clone())
                .symbol(Symbol::Add)
                .role(Role::Primary)
                .enabled(ready.clone()),
        )
        .content(
            list(&state.notes, |note| note.id, note_row).otherwise(
                empty("No notes yet")
                    .detail("The ones you add will be here.")
                    .action(action("Add a note", add).enabled(ready)),
                failed(
                    "Couldn't load your notes",
                    action("Try again", reload).symbol(Symbol::Retry),
                ),
            ),
        )
        .sheet(&state.adding, new_note)
}

fn new_note_page(state: &State) -> Page {
    let can_save = {
        let state = state.clone();
        move || state.ready() && state.draft.with(|name| !name.trim().is_empty())
    };
    let save = {
        let state = state.clone();
        move || state.finish_adding()
    };
    page("New note")
        .action(
            action("Save", save)
                .symbol(Symbol::Done)
                .role(Role::Primary)
                .enabled(can_save),
        )
        .content(
            section()
                .item(field("Name", &state.draft))
                .detail("You can change it later."),
        )
}

/// The page of one note. It is described from the id, so it can be open before
/// the notes are here, and it follows the note when it changes.
fn note_page(state: &State, id: u32) -> Page {
    let name = {
        let state = state.clone();
        move || state.about(id, |note| note.name.clone())
    };
    let words = {
        let state = state.clone();
        move || state.about(id, |note| format!("{} words", note.words))
    };
    let ready = {
        let state = state.clone();
        move || state.ready()
    };
    let delete = {
        let state = state.clone();
        move || state.delete(id)
    };
    page(name)
        .action(
            menu("More").symbol(Symbol::More).action(
                action("Delete", delete)
                    .symbol(Symbol::Delete)
                    .role(Role::Destructive)
                    .enabled(ready)
                    .confirm(confirm("Delete this note?").detail("It cannot come back.")),
            ),
        )
        .content(section().title("Length").item(text(words)))
}

fn settings_page(state: &State) -> Page {
    let reminder = {
        let (on, time) = (state.reminder.clone(), state.reminder_time.clone());
        move || {
            if on.get() {
                let time = time.get();
                format!("Every day at {:02}:{:02}.", time.hour(), time.minute())
            } else {
                "You will not be reminded.".to_owned()
            }
        }
    };
    let new_notes = {
        let (template, goal) = (state.template.clone(), state.goal.clone());
        move || {
            let template = match template.get() {
                Template::Blank => "A blank page",
                Template::Checklist => "A checklist",
                Template::Letter => "A letter",
            };
            format!("{template}, with a goal of {} words.", goal.get())
        }
    };
    let templates = [
        (Template::Blank, "Blank"),
        (Template::Checklist, "Checklist"),
        (Template::Letter, "Letter"),
    ];
    let delete_all = {
        let state = state.clone();
        move || state.edit(Vec::clear)
    };

    page("Settings")
        .content(
            section()
                .title("Reminder")
                .detail(reminder)
                .item(toggle("Remind me to write", &state.reminder))
                .item(time_picker("Time", &state.reminder_time)),
        )
        .content(
            section()
                .title("New notes")
                .detail(new_notes)
                .item(choice("Template", templates, &state.template))
                .item(slider("Goal", 100.0..=1000.0, &state.goal).step(100.0)),
        )
        .content(
            section().item(
                action("Delete all notes", delete_all)
                    .role(Role::Destructive)
                    .confirm(confirm("Delete all notes?").detail("They cannot come back.")),
            ),
        )
}
