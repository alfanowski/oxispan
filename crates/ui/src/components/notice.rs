use std::rc::Rc;

use oxispan_protocol::{Kind, Prop};

use super::Action;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Something that just happened, said in passing.
#[derive(Clone)]
pub struct Notice {
    text: Dynamic<String>,
    action: Option<Action>,
}

/// A notice that says `text`.
pub fn notice(text: impl Into<Dynamic<String>>) -> Notice {
    Notice {
        text: text.into(),
        action: None,
    }
}

impl Notice {
    /// The one thing the user can do about it, such as Undo.
    #[must_use]
    pub fn action(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }
}

impl Describe for Notice {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Notice);
        node.bind(&self.text, Prop::Title);
        if let Some(action) = &self.action {
            node.append(action.mount(host));
        }
        node
    }
}
