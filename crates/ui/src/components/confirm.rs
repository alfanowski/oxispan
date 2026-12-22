use std::rc::Rc;

use ferrux_protocol::{Kind, Prop};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Field, Host, Mounted, update_props};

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

    fn fields(&self) -> [Field<'_>; 2] {
        [
            Field::Text(&self.title, Prop::Title),
            self.detail
                .as_ref()
                .map_or(Field::Absent, |detail| Field::Text(detail, Prop::Detail)),
        ]
    }

    pub(crate) fn props(&self) -> Vec<Prop> {
        self.fields()
            .into_iter()
            .filter_map(|field| field.prop())
            .collect()
    }

    pub(crate) fn fixed(&self) -> bool {
        self.fields().iter().all(Field::fixed)
    }

    pub(crate) fn update(&self, node: &mut Mounted, previous: &Self) {
        update_props(node, &previous.props(), &self.props());
    }
}

impl Describe for Confirm {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Confirm);
        for field in self.fields() {
            field.bind(&mut node);
        }
        node
    }
}
