use ferrux_protocol::Answer;

use super::{Outcome, Request, Sealed, ask_only, status};
use crate::components::Action;
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;

#[derive(Clone, Debug)]
struct Define {
    term: String,
}

impl Sealed for Define {}

impl Request for Define {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::Define {
            term: self.term.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}

/// An action called `title` that looks `term` up in the system dictionary.
///
/// Only iOS has a system dictionary, so this returns [`OnlyOn`] and the page
/// says what the other system shows.
pub fn define(
    title: impl Into<Dynamic<String>>,
    term: impl Into<String>,
    then: impl Fn(Outcome<()>) + 'static,
) -> OnlyOn<Action> {
    ask_only(title, Define { term: term.into() }, then)
}
