use ferrux_protocol::Answer;

use super::{Outcome, Request, Sealed, status};

/// Write an email in the system's composer.
#[derive(Clone, Debug, Default)]
pub struct ComposeMail {
    to: Vec<String>,
    subject: Option<String>,
    body: Option<String>,
}

/// Opens an empty email in the system's composer.
#[must_use]
pub fn compose_mail() -> ComposeMail {
    ComposeMail::default()
}

impl ComposeMail {
    /// Adds a recipient.
    #[must_use]
    pub fn to(mut self, address: impl Into<String>) -> Self {
        self.to.push(address.into());
        self
    }

    /// Sets the subject.
    #[must_use]
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = Some(subject.into());
        self
    }

    /// Sets the body.
    #[must_use]
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }
}

impl Sealed for ComposeMail {}

impl Request for ComposeMail {
    type Answer = ();

    fn wire(&self) -> ferrux_protocol::Request {
        ferrux_protocol::Request::ComposeMail {
            to: self.to.clone(),
            subject: self.subject.clone(),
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
