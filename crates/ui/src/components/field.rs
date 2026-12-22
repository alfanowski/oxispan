use std::cell::RefCell;
use std::rc::Rc;

use ferrux_core::{Effect, Signal};
use ferrux_protocol::{Event, Kind, Op, Prop, Purpose};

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

/// What the core knows the renderer to be showing.
#[derive(Default)]
struct Shown {
    text: String,
    revision: u64,
}

impl Describe for Field {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Field);
        node.bind(&self.title, Prop::Title);
        node.set(Prop::Purpose(self.purpose));

        let shown = Rc::new(RefCell::new(Shown::default()));
        node.listen({
            let (shown, text) = (Rc::clone(&shown), self.text.clone());
            move |event| {
                let Event::TextEdited {
                    text: typed,
                    revision,
                    ..
                } = event
                else {
                    return;
                };
                shown.replace(Shown {
                    text: typed.clone(),
                    revision: *revision,
                });
                text.set(typed.clone());
            }
        });

        let (host, id, text) = (Rc::clone(host), node.id, self.text.clone());
        node.keep(Effect::new(move || {
            let mut shown = shown.borrow_mut();
            text.with(|text| {
                if *text != shown.text {
                    shown.text.clone_from(text);
                    host.push(Op::Set {
                        id,
                        prop: Prop::Text {
                            value: text.clone(),
                            revision: shown.revision,
                        },
                    });
                }
            });
        }));
        node
    }
}
