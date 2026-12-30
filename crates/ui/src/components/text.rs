use std::rc::Rc;

use oxispan_protocol::{Kind, Prop};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// A paragraph.
#[derive(Clone)]
pub struct Text(Dynamic<String>);

/// A paragraph that says `content`.
pub fn text(content: impl Into<Dynamic<String>>) -> Text {
    Text(content.into())
}

impl Describe for Text {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Text);
        node.bind(&self.0, Prop::Title);
        node
    }
}
