//! A small Oxispan app: notes, and a few settings.
//!
//! The same code runs on a phone, through [`launch`], and without a screen,
//! through `cargo run -p notes`.

mod model;
mod pages;

pub use model::{Note, State};
use oxispan::App;

oxispan_ffi::export!(launch);

/// The app as a phone starts it.
pub fn launch() -> App {
    App::launch(|| {
        let state = State::new();
        state.load();
        pages::root(&state)
    })
}

/// The app on restored state.
///
/// # Panics
///
/// When another `App` is alive on this thread, when `kept` was asked for before
/// the app started, or when a kept name was asked for with another type.
pub fn open_from(bytes: &[u8]) -> (State, App) {
    let mut held = None;
    let app = App::launch_from(bytes, || pages::root(held.insert(State::new())));
    (held.expect("the builder ran"), app)
}

#[cfg(test)]
mod tests {
    use oxispan::App;
    use oxispan_headless::Headless;
    use oxispan_protocol::{Event, Kind, Prop, PropKey};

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

    fn enabled(screen: &Headless, title: &str) -> bool {
        let id = screen.find(Kind::Action, title).expect("the action");
        matches!(
            screen.view(id).expect("the action").prop(PropKey::Enabled),
            Some(Prop::Enabled(true))
        )
    }

    fn start(bytes: &[u8]) -> (crate::State, App, Headless) {
        let (state, mut app) = crate::open_from(bytes);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        (state, app, screen)
    }

    fn arrive(state: &crate::State, app: &mut App, screen: &mut Headless, notes: &[(u32, &str)]) {
        let notes = notes.iter().map(|(id, name)| Note::new(*id, name, 50));
        state.show(notes.collect());
        turn(app, screen);
    }

    #[test]
    fn a_draft_outlives_the_app_until_its_note_is_added() {
        let (state, mut app, mut screen) = start(&[]);
        assert!(!enabled(&screen, "Add"));
        arrive(&state, &mut app, &mut screen, &[(0, "Packing")]);
        tap(&mut app, &mut screen, Kind::Action, "Add");
        let field = screen.find(Kind::Field, "Name").expect("the field");
        let edit = screen.type_text(field, "Half typed");
        send(&mut app, &mut screen, &edit);
        let bytes = app.save();
        drop(app);

        let (state, mut app, mut screen) = start(&bytes);
        assert_eq!(name(&screen), "Half typed");
        assert!(!enabled(&screen, "Save"));
        state.finish_adding();
        turn(&mut app, &mut screen);
        assert_eq!(name(&screen), "Half typed");

        arrive(&state, &mut app, &mut screen, &[(0, "Packing")]);
        tap(&mut app, &mut screen, Kind::Action, "Save");
        assert!(screen.find(Kind::Row, "Half typed").is_some());
        assert!(screen.find(Kind::Sheet, "").is_none());
    }

    #[test]
    fn a_new_note_starts_empty() {
        let (state, mut app, mut screen) = start(&[]);
        arrive(&state, &mut app, &mut screen, &[]);
        tap(&mut app, &mut screen, Kind::Action, "Add");
        let field = screen.find(Kind::Field, "Name").expect("the field");
        let edit = screen.type_text(field, "Forgotten");
        send(&mut app, &mut screen, &edit);
        let sheet = screen.find(Kind::Sheet, "").expect("the sheet");
        send(&mut app, &mut screen, &Event::Left { id: sheet });
        tap(&mut app, &mut screen, Kind::Action, "Add");
        assert_eq!(name(&screen), "");
    }

    #[test]
    fn an_open_page_is_back_at_once_and_follows_its_note() {
        let (state, mut app, mut screen) = start(&[]);
        arrive(
            &state,
            &mut app,
            &mut screen,
            &[(0, "Packing"), (1, "Garden")],
        );
        tap(&mut app, &mut screen, Kind::Row, "Packing");
        state.tab.set(1);
        let bytes = app.save();
        drop(app);

        let (state, mut app, mut screen) = start(&bytes);
        assert_eq!(state.tab.get(), 1);
        let open = screen
            .find(Kind::Page, "")
            .expect("the page, still unnamed");
        assert!(!enabled(&screen, "Delete"));
        assert!(screen.find(Kind::Text, "50 words").is_none());
        // Saved again before the notes are here, nothing is lost.
        assert_eq!(app.save(), bytes);
        arrive(&state, &mut app, &mut screen, &[(0, "Renamed")]);
        assert_eq!(screen.find(Kind::Page, "Renamed"), Some(open));
        assert!(enabled(&screen, "Delete"));
        assert!(screen.find(Kind::Text, "50 words").is_some());
        state.edit(|notes| notes[0] = Note::new(0, "Renamed", 51));
        turn(&mut app, &mut screen);
        assert!(screen.find(Kind::Text, "51 words").is_some());
        drop(app);

        let (state, mut app, mut screen) = start(&bytes);
        arrive(&state, &mut app, &mut screen, &[(1, "Garden")]);
        assert_eq!(screen.find(Kind::Page, ""), None);
        let bytes = app.save();
        drop(app);
        let (state, _app, _screen) = start(&bytes);
        assert_eq!(state.path.get(), Vec::<u32>::new());
    }

    #[test]
    fn a_page_left_by_hand_stays_closed() {
        let (state, mut app, mut screen) = start(&[]);
        arrive(
            &state,
            &mut app,
            &mut screen,
            &[(0, "Packing"), (1, "Garden")],
        );
        tap(&mut app, &mut screen, Kind::Row, "Packing");
        let open = screen.find(Kind::Page, "Packing").expect("the page");
        send(&mut app, &mut screen, &Event::Left { id: open });
        let bytes = app.save();
        drop(app);

        let (state, mut app, mut screen) = start(&bytes);
        arrive(
            &state,
            &mut app,
            &mut screen,
            &[(0, "Packing"), (1, "Garden")],
        );
        assert_eq!(screen.find(Kind::Page, "Packing"), None);
        tap(&mut app, &mut screen, Kind::Row, "Garden");
        assert_eq!(state.path.get(), [1]);
    }
}
