use std::rc::Rc;

use oxispan_protocol::{Kind, Prop};

use super::Action;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Something that has to be fetched before it can be shown.
///
/// Refreshing what is already on the screen does not go back to
/// [`Loading`](Self::Loading): keep the old value until the new one is here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Load<T> {
    /// On its way.
    #[default]
    Loading,
    /// Here.
    Ready(T),
    /// Not coming.
    Failed,
}

/// What stands in for content that is, rightly, nothing.
#[derive(Clone)]
pub struct Empty {
    title: Dynamic<String>,
    detail: Option<Dynamic<String>>,
    action: Option<Action>,
}

/// An empty state that says `title`.
pub fn empty(title: impl Into<Dynamic<String>>) -> Empty {
    Empty {
        title: title.into(),
        detail: None,
        action: None,
    }
}

impl Empty {
    /// Why there is nothing, or what would change that.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<Dynamic<String>>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The way out of having nothing.
    #[must_use]
    pub fn action(mut self, action: Action) -> Self {
        self.action = Some(action);
        self
    }
}

impl Describe for Empty {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Empty);
        node.bind(&self.title, Prop::Title);
        if let Some(detail) = &self.detail {
            node.bind(detail, Prop::Detail);
        }
        if let Some(action) = &self.action {
            node.append(action.mount(host));
        }
        node
    }
}

/// What stands in for content that could not be had.
#[derive(Clone)]
pub struct Failed {
    title: Dynamic<String>,
    way_out: Action,
}

/// A failure that says `title`, and offers `way_out`.
///
/// The action is not optional: a failure with nothing to do about it is a dead
/// end.
pub fn failed(title: impl Into<Dynamic<String>>, way_out: Action) -> Failed {
    Failed {
        title: title.into(),
        way_out,
    }
}

impl Describe for Failed {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Failed);
        node.bind(&self.title, Prop::Title);
        node.append(self.way_out.mount(host));
        node
    }
}
