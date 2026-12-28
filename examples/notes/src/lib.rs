//! A small Ferrux app: notes, and a few settings.
//!
//! The same code runs on a phone, through [`launch`], and without a screen,
//! through `cargo run -p notes`.

mod model;
mod pages;

use std::cell::RefCell;
use std::rc::Rc;

use ferrux::App;
pub use model::{Note, State};

ferrux_ffi::export!(launch);

/// The app as a phone starts it.
pub fn launch() -> App {
    App::launch(|| {
        let state = State::new();
        state.load();
        pages::root(&state)
    })
}

/// The app on restored state.
/// # Panics
/// Never: the builder always runs.
pub fn open_from(bytes: &[u8]) -> (State, App) {
    let held = Rc::new(RefCell::new(None));
    let keep = Rc::clone(&held);
    let app = App::launch_from(bytes, move || {
        let state = State::new();
        *keep.borrow_mut() = Some(state.clone());
        pages::root(&state)
    });
    (held.borrow_mut().take().expect("built"), app)
}

#[cfg(test)]
mod tests {
    use ferrux::App;
    use ferrux_headless::Headless;
    use ferrux_protocol::{Event, Kind};

    use crate::model::Note;

    fn turn(app: &mut App, screen: &mut Headless) {
        let _ = app.turn().map(|batch| screen.apply(&batch).expect("ok"));
    }

    fn send(app: &mut App, screen: &mut Headless, event: &Event) {
        app.dispatch(event);
        turn(app, screen);
    }

    fn tap(app: &mut App, screen: &mut Headless, kind: Kind, title: &str) {
        let id = screen.find(kind, title).expect("the control");
        send(app, screen, &Event::Activated { id });
    }

    fn name(screen: &Headless) -> &str {
        let id = screen.find(Kind::Field, "Name").expect("the field");
        screen.view(id).expect("the field").text()
    }

    #[test]
    fn a_draft_survives_and_empties_when_its_note_is_added() {
        let (state, mut app) = crate::open_from(&[]);
        state.show(vec![Note::new(0, "Shopping list", 32)]);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        tap(&mut app, &mut screen, Kind::Action, "Add");
        let field = screen.find(Kind::Field, "Name").expect("the field");
        let edit = screen.type_text(field, "Half typed");
        send(&mut app, &mut screen, &edit);
        let sheet = screen.find(Kind::Sheet, "").expect("the sheet");
        send(&mut app, &mut screen, &Event::Left { id: sheet });
        let row = screen.find(Kind::Row, "Shopping list").expect("the row");
        send(&mut app, &mut screen, &Event::Activated { id: row });
        let bytes = app.save();
        drop(app);
        let (state, mut app) = crate::open_from(&bytes);
        state.show(vec![Note::new(1, "Packing", 50)]);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        tap(&mut app, &mut screen, Kind::Action, "Add");
        assert_eq!(name(&screen), "Half typed");
        tap(&mut app, &mut screen, Kind::Action, "Save");
        tap(&mut app, &mut screen, Kind::Action, "Add");
        assert_eq!(name(&screen), "");
    }
}
