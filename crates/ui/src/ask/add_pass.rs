use ferrux_protocol::{Answer, File};

use super::{Outcome, Request, Sealed, status};

/// Add a pass to the system's wallet.
#[derive(Clone, Debug)]
pub struct AddPass {
    file: File,
}

/// Adds the pass in `file` to the system's wallet.
#[must_use]
pub fn add_pass(file: File) -> AddPass {
    AddPass { file }
}

impl Sealed for AddPass {}

impl Request for AddPass {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::AddPass {
            file: self.file.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
