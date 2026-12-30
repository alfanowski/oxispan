use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A canvas for drawing, kept equal to a signal.
#[derive(Clone)]
pub struct Canvas {
    description: Dynamic<String>,
    drawing: Signal<Vec<u8>>,
}

/// A canvas that shows `drawing` and edits it in place. Only iOS has one.
///
/// The drawing is opaque to the core: it stores what the canvas sends when a
/// stroke ends and gives it back.
pub fn drawing(
    description: impl Into<Dynamic<String>>,
    drawing: &Signal<Vec<u8>>,
) -> OnlyOn<Canvas> {
    OnlyOn::new(Canvas {
        description: description.into(),
        drawing: drawing.clone(),
    })
}

impl Describe for Canvas {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Drawing);
        node.bind(&self.description, Prop::Title);
        node.edit(
            &self.drawing,
            |value, revision| Prop::Drawing { value, revision },
            |event| match event {
                Event::Drawn {
                    drawing, revision, ..
                } => Some((drawing.clone(), *revision)),
                _ => None,
            },
        );
        node
    }
}
