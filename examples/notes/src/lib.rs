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
    let state = State::new();
    state.load();
    app(&state)
}

/// The app on `state`.
pub fn app(state: &State) -> App {
    App::launch(&pages::root(state))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use ferrux::App;
    use ferrux_headless::Headless;

    use crate::model::{Note, State};

    fn screen(app: &mut App) -> Headless {
        let mut screen = Headless::new();
        if let Some(batch) = app.turn() {
            screen.apply(&batch).expect("a valid batch");
        }
        screen
    }

    #[test]
    fn a_dismissed_sheet_keeps_its_draft() {
        let state = State::new();
        state.start_adding();
        state.draft.set("half typed".into());
        let mut app = crate::app(&state);
        let mut screen = Headless::new();
        if let Some(batch) = app.turn() {
            screen.apply(&batch).expect("a valid batch");
        }
        state.adding.set(None);
        if let Some(batch) = app.turn() {
            screen.apply(&batch).expect("a valid batch");
        }
        let bytes = app.save();
        drop(app);
        drop(state);
        for name in ["tab", "path", "adding", "draft"] {
            ferrux::forget(name);
        }

        let restored = Rc::new(RefCell::new(None));
        let send = Rc::clone(&restored);
        let _app = App::launch_from(&bytes, move || {
            let state = State::new();
            *send.borrow_mut() = Some(state.clone());
            crate::pages::root(&state)
        });
        let state = restored.borrow_mut().take().expect("state asked");
        assert_eq!(state.draft.get(), "half typed");
        assert_eq!(state.adding.get(), None);
    }

    #[test]
    fn the_app_comes_back_on_the_same_page_sheet_and_draft() {
        let notes = vec![
            Note::new(0, "Shopping list", 32),
            Note::new(1, "Packing", 50),
        ];
        let state = State::new();
        state.show(notes.clone());
        state.tab.set(1);
        state.path.set(vec![notes[1].clone()]);
        state.start_adding();
        state.draft.set("Half typed".into());
        let mut app = crate::app(&state);
        let before = screen(&mut app);
        let before_tree = before.to_string();
        assert!(before_tree.contains("Half typed"));
        assert!(before_tree.contains("Packing"));

        let bytes = app.save();
        drop(app);
        drop(state);
        for name in ["tab", "path", "adding", "draft"] {
            ferrux::forget(name);
        }

        let captured = Rc::new(RefCell::new(None));
        let send = Rc::clone(&captured);
        let restore_notes = notes.clone();
        let mut app = App::launch_from(&bytes, move || {
            let state = State::new();
            state.show(restore_notes);
            *send.borrow_mut() = Some(state.clone());
            crate::pages::root(&state)
        });
        let state = captured.borrow_mut().take().expect("state asked");
        assert_eq!(state.tab.get(), 1);
        assert_eq!(state.path.get(), vec![notes[1].clone()]);
        assert_eq!(state.adding.get(), Some(()));
        assert_eq!(state.draft.get(), "Half typed");
        let after = screen(&mut app);
        assert_eq!(after.to_string(), before_tree);
    }
}
