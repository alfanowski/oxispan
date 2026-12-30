use std::rc::Rc;

use oxispan_protocol::{Kind, Prop, Source};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// A picture.
#[derive(Clone)]
pub struct Image {
    source: Source,
    description: Dynamic<String>,
}

/// The picture at `source`, which shows what `description` says.
///
/// The description is not optional: for whoever cannot see the picture, it is
/// the picture.
pub fn image(source: Source, description: impl Into<Dynamic<String>>) -> Image {
    Image {
        source,
        description: description.into(),
    }
}

impl Describe for Image {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Image);
        node.set(Prop::Source(self.source.clone()));
        node.bind(&self.description, Prop::Title);
        node
    }
}
