//! A small Ferrux app: notes, and a few settings.
//!
//! The same code runs on a phone, through [`launch`], and without a screen,
//! through `cargo run -p notes`.

mod model;
mod pages;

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
///
/// # Panics
///
/// When another `App` is alive on this thread, when `kept` was asked for before
/// the app started, or when a kept name was asked for with another type.
pub fn open_from(bytes: &[u8]) -> (State, App) {
    let mut held = None;
    let app = App::launch_from(bytes, || {
        let state = State::new();
        held = Some(state.clone());
        pages::root(&state)
    });
    (held.expect("the builder ran"), app)
}

#[cfg(test)]
mod tests {
    use ferrux::App;
    use ferrux_headless::Headless;
    use ferrux_protocol::{Event, Kind, Prop, PropKey};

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

    fn saved() -> Vec<u8> {
        let (state, mut app) = crate::open_from(&[]);
        state.show(vec![
            Note::new(0, "Shopping list", 32),
            Note::new(1, "Packing", 50),
        ]);
        state.tab.set(1);
        state.open(0);
        state.start_adding();
        state.draft.set("Half typed".into());
        let bytes = app.save();
        drop(app);
        bytes
    }

    #[test]
    fn a_draft_survives_and_empties_when_its_note_is_added() {
        let (state, mut app) = crate::open_from(&[]);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        assert!(!enabled(&screen, "Add"));
        tap(&mut app, &mut screen, Kind::Action, "Add");
        assert_eq!(state.adding.get(), None);

        state.show(vec![Note::new(0, "Shopping list", 32)]);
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
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        state.show(vec![Note::new(1, "Packing", 50)]);
        turn(&mut app, &mut screen);
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        assert_eq!(state.path.get(), Vec::<u32>::new());
        tap(&mut app, &mut screen, Kind::Action, "Add");
        assert_eq!(name(&screen), "Half typed");
        tap(&mut app, &mut screen, Kind::Action, "Save");
        assert!(screen.find(Kind::Row, "Half typed").is_some());
        assert!(screen.find(Kind::Sheet, "").is_none());
        assert_eq!(state.draft.get(), "");
        assert_eq!(state.adding.get(), None);
        tap(&mut app, &mut screen, Kind::Action, "Add");
        assert_eq!(name(&screen), "");
    }

    #[test]
    fn save_before_the_notes_arrive_changes_nothing() {
        let bytes = saved();
        let (state, mut app) = crate::open_from(&bytes);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        assert_eq!(state.tab.get(), 1);
        assert_eq!(state.path.get(), vec![0]);
        assert_eq!(state.adding.get(), Some(()));
        assert_eq!(state.draft.get(), "Half typed");
        assert_eq!(name(&screen), "Half typed");
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        assert!(!enabled(&screen, "Save"));
        tap(&mut app, &mut screen, Kind::Action, "Save");
        state.finish_adding();
        assert_eq!(state.draft.get(), "Half typed");
        assert_eq!(state.adding.get(), Some(()));
        assert_eq!(state.notes.get(), ferrux::Load::Loading);

        state.show(vec![Note::new(0, "Shopping list", 32)]);
        turn(&mut app, &mut screen);
        assert!(enabled(&screen, "Save"));
        tap(&mut app, &mut screen, Kind::Action, "Save");
        assert!(screen.find(Kind::Row, "Half typed").is_some());
        assert!(screen.find(Kind::Sheet, "").is_none());
        assert_eq!(state.draft.get(), "");
        assert_eq!(state.adding.get(), None);
    }

    #[test]
    fn a_restored_path_waits_for_its_note_and_follows_the_data() {
        let bytes = saved();
        let (_state, mut app) = crate::open_from(&bytes);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        let again = app.save();
        drop(app);

        let (state, mut app) = crate::open_from(&again);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        assert_eq!(state.path.get(), vec![0]);
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        state.show(vec![Note::new(0, "Renamed", 50)]);
        turn(&mut app, &mut screen);
        assert!(screen.find(Kind::Page, "Renamed").is_some());
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        assert!(screen.to_string().contains("50 words"));
        assert_eq!(state.path.get(), vec![0]);
        drop(app);

        let (state, mut app) = crate::open_from(&bytes);
        let mut screen = Headless::new();
        turn(&mut app, &mut screen);
        state.show(vec![Note::new(1, "Packing", 50)]);
        turn(&mut app, &mut screen);
        assert!(screen.find(Kind::Page, "Shopping list").is_none());
        assert_eq!(state.path.get(), Vec::<u32>::new());
        let cleared = app.save();
        drop(app);
        let (state, _app) = crate::open_from(&cleared);
        assert_eq!(state.path.get(), Vec::<u32>::new());
    }
}
