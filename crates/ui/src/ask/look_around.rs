use ferrux_protocol::{Answer, Place};

use super::{Outcome, Request, Sealed, ask_only, status};
use crate::components::Action;
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;

#[derive(Clone, Debug)]
struct LookAround {
    place: Place,
}

impl Sealed for LookAround {}

impl Request for LookAround {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::LookAround {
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

/// An action called `title` that lets the user look around `place` in the
/// system's street view.
///
/// Only iOS has this request, so this returns [`OnlyOn`] and the page says
/// what the other system shows.
pub fn look_around(
    title: impl Into<Dynamic<String>>,
    place: Place,
    then: impl Fn(Outcome<()>) + 'static,
) -> OnlyOn<Action> {
    ask_only(title, LookAround { place }, then)
}
