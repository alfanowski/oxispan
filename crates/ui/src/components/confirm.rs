use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{Kind, Prop};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// A question asked before an [`Action`](super::Action) is done.
///
/// The platform asks it. The application hears of the action only once the
/// answer is yes, so there is no state to keep for the question.
#[derive(Clone)]
pub struct Confirm {
    title: Dynamic<String>,
    detail: Option<Dynamic<String>>,
}

/// A confirmation that asks `question`.
pub fn confirm(question: impl Into<Dynamic<String>>) -> Confirm {
    Confirm {
        title: question.into(),
        detail: None,
    }
}

impl Confirm {
    /// What happens if the answer is yes.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<Dynamic<String>>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub(crate) fn props(&self) -> Vec<Prop> {
        let mut props = vec![Prop::Title(untracked(|| self.title.get()))];
        if let Some(detail) = &self.detail {
            props.push(Prop::Detail(untracked(|| detail.get())));
        }
        props
    }

    pub(crate) fn compatible(&self, other: &Self) -> bool {
        self.title.compatible(&other.title)
            && match (&self.detail, &other.detail) {
                (Some(first), Some(second)) => first.compatible(second),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Describe for Confirm {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Confirm);
        node.bind(&self.title, Prop::Title);
        if let Some(detail) = &self.detail {
            node.bind(detail, Prop::Detail);
        }
        node
    }
}
