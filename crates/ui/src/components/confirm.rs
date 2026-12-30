use std::rc::Rc;

use oxispan_protocol::{Kind, Prop};

use crate::dynamic::{Dynamic, same};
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

    /// Whether both questions say the same, fixed, words.
    pub(crate) fn says_same(&self, other: &Self) -> bool {
        self.title.same(&other.title)
            && same(self.detail.as_ref(), other.detail.as_ref(), Dynamic::same)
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
