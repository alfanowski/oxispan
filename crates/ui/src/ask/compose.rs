use oxispan_protocol::DateTime;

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
        super::shared(oxispan_protocol::Request::ComposeMail {
            to: mail.to,
            subject: mail.subject,
            body: mail.body,
        })
    }
}

/// A message for the system's composer.
///
/// Start with [`compose_message`], then say what it holds.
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

impl From<ComposeMessage> for Request<()> {
    fn from(message: ComposeMessage) -> Self {
        super::shared(oxispan_protocol::Request::ComposeMessage {
            to: message.to,
            body: message.body,
        })
    }
}

/// An event for the system's event editor.
#[derive(Clone, Debug)]
pub struct AddEvent {
    title: String,
    start: DateTime,
    end: DateTime,
    notes: Option<String>,
}

/// Opens the system's event editor for `title`, from `start` to `end`.
#[must_use]
pub fn add_event(title: impl Into<String>, start: DateTime, end: DateTime) -> AddEvent {
    AddEvent {
        title: title.into(),
        start,
        end,
        notes: None,
    }
}

impl AddEvent {
    /// What is worth remembering about it.
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }
}

impl From<AddEvent> for Request<()> {
    fn from(event: AddEvent) -> Self {
        assert!(event.start < event.end, "an event ends after it starts");
        super::shared(oxispan_protocol::Request::AddEvent {
            title: event.title,
            start: event.start,
            end: event.end,
            notes: event.notes,
        })
    }
}
