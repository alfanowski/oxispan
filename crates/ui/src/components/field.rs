use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop, Purpose};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Editable text, kept equal to a signal.
#[derive(Clone)]
pub struct Field {
    title: Dynamic<String>,
    purpose: Purpose,
    text: Signal<String>,
}

/// A field called `title` that edits `text`.
///
/// The platform owns the text while it is being typed. The core writes to the
/// field only when the application changes `text` by itself, and such a write
/// never undoes a keystroke it had not seen.
pub fn field(title: impl Into<Dynamic<String>>, text: &Signal<String>) -> Field {
    Field {
        title: title.into(),
        purpose: Purpose::Plain,
        text: text.clone(),
    }
}

impl Field {
    /// What it is for: it decides keyboard, autofill and masking.
    #[must_use]
    pub fn purpose(mut self, purpose: Purpose) -> Self {
        self.purpose = purpose;
        self
    }
}

impl Describe for Field {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Field);
        node.bind(&self.title, Prop::Title);
        node.set(Prop::Purpose(self.purpose));
        node.edit(
            &self.text,
            |value, revision| Prop::Text { value, revision },
            |event| match event {
                Event::TextEdited { text, revision, .. } => Some((text.clone(), *revision)),
                _ => None,
            },
        );
        node
    }
}
