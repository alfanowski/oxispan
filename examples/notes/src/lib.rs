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
