use super::Request;
use ferrux_protocol::DateTime;

/// An event for the system's event editor.
#[derive(Clone, Debug, Default)]
pub struct AddEvent {
    title: Option<String>,
    start: Option<DateTime>,
    end: Option<DateTime>,
    notes: Option<String>,
}

/// Opens the system's event editor for a new event.
#[must_use]
pub fn add_event() -> AddEvent {
    AddEvent::default()
}

impl AddEvent {
    /// What the event is called.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// When it starts.
    #[must_use]
    pub fn start(mut self, start: DateTime) -> Self {
        self.start = Some(start);
        self
    }

    /// When it ends.
    #[must_use]
    pub fn end(mut self, end: DateTime) -> Self {
        self.end = Some(end);
        self
    }

    /// What is worth remembering about it.
    #[must_use]
    pub fn notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }
}

impl From<AddEvent> for Request<()> {
    fn from(event: AddEvent) -> Self {
        let title = event.title.expect("an event has a title");
        let start = event.start.expect("an event has a start");
        let end = event.end.expect("an event has an end");
        assert!(start < end, "an event ends after it starts");
        super::shared(ferrux_protocol::Request::AddEvent {
            title,
            start,
            end,
            notes: event.notes,
        })
    }
}
