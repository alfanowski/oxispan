use ferrux_protocol::{Answer, Contact};

use super::{Outcome, Request, Sealed, status};

/// Pick one person from the system's contacts.
#[derive(Clone, Debug)]
pub struct PickContact;

/// Opens the contact picker, allowing one person to be picked.
#[must_use]
pub fn pick_contact() -> PickContact {
    PickContact
}

impl Sealed for PickContact {}

impl Request for PickContact {
    type Answer = Contact;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::PickContact
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Contact(contact) => Some(Outcome::Done(contact.clone())),
            other => status(other),
        }
    }
}
