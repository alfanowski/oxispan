use super::Request;

/// An email for the system's composer.
///
/// Start with [`compose_mail`], then say what it holds.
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

impl From<ComposeMail> for Request<()> {
    fn from(mail: ComposeMail) -> Self {
        super::shared(ferrux_protocol::Request::ComposeMail {
            to: mail.to,
            subject: mail.subject,
            body: mail.body,
        })
    }
}
