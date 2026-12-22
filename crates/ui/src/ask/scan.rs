use ferrux_protocol::{Answer, File};

use super::{Outcome, Request, Sealed, status};

/// Scan pages with the system's document scanner.
#[derive(Clone, Debug)]
pub struct Scan;

/// Opens the document scanner.
#[must_use]
pub fn scan() -> Scan {
    Scan
}

impl Sealed for Scan {}

impl Request for Scan {
    type Answer = Vec<File>;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::Scan
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Files(files) => Some(Outcome::Done(files.clone())),
            other => status(other),
        }
    }
}
