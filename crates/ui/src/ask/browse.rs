use ferrux_protocol::Answer;

use super::{Outcome, Request, Sealed, status};

/// Open an address in the system's browser.
#[derive(Clone, Debug)]
pub struct Browse {
    address: String,
}

/// Opens `address` in the system's browser.
#[must_use]
pub fn browse(address: impl Into<String>) -> Browse {
    Browse {
        address: address.into(),
    }
}

impl Sealed for Browse {}

impl Request for Browse {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::Browse {
            address: self.address.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
