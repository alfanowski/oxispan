use ferrux_protocol::{Answer, Place};

use super::{Outcome, Request, Sealed, ask_only, status};
use crate::components::Action;
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;

#[derive(Clone, Debug)]
struct CurrentLocation;

impl Sealed for CurrentLocation {}

impl Request for CurrentLocation {
    type Answer = Place;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::CurrentLocation
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Place(place) => Some(Outcome::Done(place.clone())),
            other => status(other),
        }
    }
}

/// An action called `title` that asks the system where the user is now.
///
/// Only iOS has this request, so this returns [`OnlyOn`] and the page says
/// what the other system shows.
pub fn current_location(
    title: impl Into<Dynamic<String>>,
    then: impl Fn(Outcome<Place>) + 'static,
) -> OnlyOn<Action> {
    ask_only(title, CurrentLocation, then)
}
