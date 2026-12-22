use super::Request;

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
        super::shared(ferrux_protocol::Request::ComposeMessage {
            to: message.to,
            body: message.body,
        })
    }
}
