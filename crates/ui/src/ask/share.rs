use ferrux_protocol::{Answer, File};

use super::{Outcome, Request, Sealed, status};

/// What a share sheet hands to another app.
///
/// Start with [`share`], then say what there is to share.
#[derive(Clone, Debug, Default)]
pub struct Share {
    text: Option<String>,
    address: Option<String>,
    files: Vec<File>,
}

/// A share sheet, with nothing in it yet.
#[must_use]
pub fn share() -> Share {
    Share::default()
}

impl Share {
    /// Adds text to share.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Adds a link to share.
    #[must_use]
    pub fn address(mut self, address: impl Into<String>) -> Self {
        self.address = Some(address.into());
        self
    }

    /// Adds files to share.
    #[must_use]
    pub fn files(mut self, files: impl IntoIterator<Item = File>) -> Self {
        self.files = files.into_iter().collect();
        self
    }
}

impl Sealed for Share {}

impl Request for Share {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        assert!(
            self.text.is_some() || self.address.is_some() || !self.files.is_empty(),
            "a share has something to share"
        );
        ferrux_protocol::Request::Share {
            text: self.text.clone(),
            address: self.address.clone(),
            files: self.files.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
