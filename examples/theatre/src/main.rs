//! The app without a screen.
//!
//! ```text
//! cargo run -p theatre
//! ```

use ferrux::custom::Value;
use ferrux_headless::Headless;
use ferrux_protocol::{Event, Kind};
use theatre::State;

fn main() {
    let mut app = theatre::app(&State::new());
    let mut screen = Headless::new();
    let mut show = |app: &mut ferrux::App, what: &str| {
        let batch = app.turn().expect("something changed");
        screen
            .apply(&batch)
            .expect("the batch follows the protocol");
        println!("── {what} · {} bytes\n{screen}", batch.encode().len());
        screen.clone()
    };

    let screen = show(&mut app, "Launch");
    let id = screen.find(Kind::Custom, "Seats").expect("it is drawn");
    app.dispatch(&Event::Reported {
        id,
        event: 0,
        values: vec![Value::Number(2.0)],
    });
    let screen = show(&mut app, "The user touches a free seat");
    let id = screen.find(Kind::Action, "Reserve").expect("it is there");
    app.dispatch(&Event::Activated { id });
    show(&mut app, "And reserves it");
}
