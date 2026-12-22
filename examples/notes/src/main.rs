//! A small Ferrux app, run without a screen.
//!
//! It prints the tree a renderer builds from the first batch, then what each
//! later change costs on the wire:
//!
//! ```text
//! cargo run -p notes
//! ```

mod model;
mod pages;

use ferrux::{App, Load, stack};
use ferrux_headless::Headless;
use ferrux_protocol::{Event, Kind};

use model::{Notes, Path, note};
use pages::{note_page, notes_page};

fn main() {
    let notes = Notes::new(Load::Loading);
    let path = Path::new(Vec::new());
    let mut app = App::launch(&stack(notes_page(&notes, &path), &path, note_page));
    let mut screen = Headless::new();

    let mut show = |app: &mut App, what: &str| {
        let batch = app.turn().expect("something changed");
        screen
            .apply(&batch)
            .expect("the batch follows the protocol");
        let (count, bytes) = (batch.ops.len(), batch.encode().len());
        let ops = if count == 1 { "op" } else { "ops" };
        println!("── {what} · {count} {ops}, {bytes} bytes\n{screen}");
        screen.clone()
    };

    show(&mut app, "Launch");

    notes.set(Load::Ready(vec![
        note(0, "Shopping list", 32),
        note(1, "Packing", 48),
    ]));
    let screen = show(&mut app, "The notes arrive");

    notes.update(|load| {
        if let Load::Ready(notes) = load {
            notes[1].words = 50;
        }
    });
    show(&mut app, "One of them changes");

    let id = screen.find(Kind::Row, "Packing").expect("it is a row");
    app.dispatch(&Event::Activated { id });
    show(&mut app, "The user opens it");
}
