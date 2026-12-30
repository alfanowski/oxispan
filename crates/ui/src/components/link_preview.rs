use std::rc::Rc;

use oxispan_protocol::{Kind, Prop};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A rich preview of a link.
#[derive(Clone)]
pub struct LinkPreview {
    address: Dynamic<String>,
}

/// A preview of the link at `address`. Only iOS has one.
pub fn link_preview(address: impl Into<Dynamic<String>>) -> OnlyOn<LinkPreview> {
    OnlyOn::new(LinkPreview {
        address: address.into(),
    })
}

impl Describe for LinkPreview {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::LinkPreview);
        node.bind(&self.address, Prop::Address);
        node
    }
}
