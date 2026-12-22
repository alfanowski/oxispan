use ferrux_protocol::Answer;

use super::{Outcome, Request, Sealed, status};

/// Write a message in the system's composer.
#[derive(Clone, Debug, Default)]
pub struct ComposeMessage {
    to: Vec<String>,
    body: Option<String>,
}

/// Opens an empty message in the system's composer.
#[must_use]
pub fn compose_message() -> ComposeMessage {
    ComposeMessage::default()
}

impl ComposeMessage {
    /// Adds a recipient.
    #[must_use]
    pub fn to(mut self, recipient: impl Into<String>) -> Self {
        self.to.push(recipient.into());
        self
    }

    /// Sets the body.
    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }
}

impl Sealed for ComposeMessage {}

impl Request for ComposeMessage {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::ComposeMessage {
            to: self.to.clone(),
            body: self.body.clone(),
        }
    }

    fn receive(&self, answer: &Answer) -> Option<Outcome<Self::Answer>> {
        match answer {
            Answer::Nothing => Some(Outcome::Done(())),
            other => status(other),
        }
    }
}
