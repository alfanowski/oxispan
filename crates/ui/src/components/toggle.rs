use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// A setting that is on or off, kept equal to a signal.
#[derive(Clone)]
pub struct Toggle {
    title: Dynamic<String>,
    on: Signal<bool>,
}

/// A toggle called `title` that switches `on`.
pub fn toggle(title: impl Into<Dynamic<String>>, on: &Signal<bool>) -> Toggle {
    Toggle {
        title: title.into(),
        on: on.clone(),
    }
}

impl Describe for Toggle {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Toggle);
        node.bind(&self.title, Prop::Title);
        node.mirror(
            &self.on,
            PropKey::On,
            |on| Some(Prop::On(*on)),
            |event| match event {
                Event::Toggled { on, .. } => Some(*on),
                _ => None,
            },
        );
        node
    }
}
