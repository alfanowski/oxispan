use std::rc::Rc;

use ferrux_protocol::{Kind, Prop};

use super::{Action, List, Section};
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// What a [`Page`] can hold.
pub trait PageContent: Describe {}

impl PageContent for List {}
impl PageContent for Section {}

/// One screen of content.
#[derive(Clone)]
pub struct Page {
    title: Dynamic<String>,
    parts: Vec<Rc<dyn Describe>>,
}

/// A page called `title`.
pub fn page(title: impl Into<Dynamic<String>>) -> Page {
    Page {
        title: title.into(),
        parts: Vec::new(),
    }
}

impl Page {
    /// Adds content under what is already there.
    #[must_use]
    pub fn content(mut self, content: impl PageContent + 'static) -> Self {
        self.parts.push(Rc::new(content));
        self
    }

    /// Adds something the user can do about the whole page. Where it goes is
    /// the platform's choice, guided by its role.
    #[must_use]
    pub fn action(mut self, action: Action) -> Self {
        self.parts.push(Rc::new(action));
        self
    }
}

impl Describe for Page {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Page);
        node.bind(&self.title, Prop::Title);
        for part in &self.parts {
            node.append(part.mount(host));
        }
        node
    }
}
