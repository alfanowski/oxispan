//! The app without a screen.
//!
//! It prints the tree a renderer builds from the first batch, then what each
//! later change costs on the wire:
//!
//! ```text
//! cargo run -p notes
//! ```

use ferrux::App;
use ferrux_headless::Headless;
use ferrux_protocol::{Event, Kind};
use notes::{Note, State};

fn main() {
    let state = State::new();
    let mut app = notes::app(&state);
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

    state.show(vec![
        Note::new(0, "Shopping list", 32),
        Note::new(1, "Packing", 48),
    ]);
    let screen = show(&mut app, "The notes arrive");

    state.edit(|notes| notes[1] = Note::new(1, "Packing", 50));
    show(&mut app, "One of them changes");

    let id = screen.find(Kind::Row, "Packing").expect("it is a row");
    app.dispatch(&Event::Activated { id });
    show(&mut app, "The user opens it");
}
