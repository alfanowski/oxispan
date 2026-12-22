use ferrux_protocol::{Answer, File};

use super::{Outcome, Request, Sealed, status};

/// Pick files from the system's document provider.
#[derive(Clone, Debug)]
pub struct PickFile {
    multiple: bool,
}

/// Opens the file picker for one file.
#[must_use]
pub fn pick_file() -> PickFile {
    PickFile { multiple: false }
}

impl PickFile {
    /// Allows more than one file to be picked.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }
}

impl Sealed for PickFile {}

impl Request for PickFile {
    type Answer = Vec<File>;

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::PickFile {
            multiple: self.multiple,
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Files(files) => Some(Outcome::Done(files.clone())),
            other => status(other),
        }
    }
}
