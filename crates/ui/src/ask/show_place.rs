use ferrux_protocol::{Answer, Place};

use super::{Outcome, Request, Sealed, ask_only, status};
use crate::components::Action;
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;

#[derive(Clone, Debug)]
struct ShowPlace {
    place: Place,
}

impl Sealed for ShowPlace {}

impl Request for ShowPlace {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::ShowPlace {
            place: self.place.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}

/// An action called `title` that shows `place` in the system map.
///
/// Only iOS has this request, so this returns [`OnlyOn`] and the page says
/// what the other system shows.
pub fn show_place(
    title: impl Into<Dynamic<String>>,
    place: Place,
    then: impl Fn(Outcome<()>) + 'static,
) -> OnlyOn<Action> {
    ask_only(title, ShowPlace { place }, then)
}
