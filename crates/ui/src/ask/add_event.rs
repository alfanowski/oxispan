use ferrux_protocol::Answer;

use super::{Outcome, Request, Sealed, status};

/// Add an event in the system's event editor.
#[derive(Clone, Debug)]
pub struct AddEvent;

/// Opens the system's event editor for a new event.
#[must_use]
pub fn add_event() -> AddEvent {
    AddEvent
}

impl Sealed for AddEvent {}

impl Request for AddEvent {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::AddEvent
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
