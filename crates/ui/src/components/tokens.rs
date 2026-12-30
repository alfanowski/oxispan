use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Short texts the user adds and takes away, kept equal to a signal.
#[derive(Clone)]
pub struct Tokens {
    title: Dynamic<String>,
    tokens: Signal<Vec<String>>,
}

/// A token field called `title` that edits `tokens`.
pub fn tokens(title: impl Into<Dynamic<String>>, tokens: &Signal<Vec<String>>) -> Tokens {
    Tokens {
        title: title.into(),
        tokens: tokens.clone(),
    }
}

impl Describe for Tokens {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Tokens);
        node.bind(&self.title, Prop::Title);
        node.mirror(
            &self.tokens,
            PropKey::Tokens,
            |tokens| Some(Prop::Tokens(tokens.clone())),
            |event| match event {
                Event::TokensEdited { tokens, .. } => Some(tokens.clone()),
                _ => None,
            },
        );
        node
    }
}
