use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Editable text of any length, kept equal to a signal.
#[derive(Clone)]
pub struct Editor {
    title: Dynamic<String>,
    text: Signal<String>,
}

/// An editor called `title` that edits `text`.
///
/// The platform owns the text while it is being typed. The core writes to the
/// editor only when the application changes `text` by itself, and such a write
/// never undoes a keystroke it had not seen.
pub fn editor(title: impl Into<Dynamic<String>>, text: &Signal<String>) -> Editor {
    Editor {
        title: title.into(),
        text: text.clone(),
    }
}

impl Describe for Editor {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Editor);
        node.bind(&self.title, Prop::Title);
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
