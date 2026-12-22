use ferrux_protocol::{Answer, Contact};

use super::{Outcome, Request, Sealed, status};

/// Show one person's contact card.
#[derive(Clone, Debug)]
pub struct ShowContact {
    contact: Contact,
}

/// Shows `contact` in the system's contact card.
#[must_use]
pub fn show_contact(contact: Contact) -> ShowContact {
    ShowContact { contact }
}

impl Sealed for ShowContact {}

impl Request for ShowContact {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::ShowContact {
            contact: self.contact.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
