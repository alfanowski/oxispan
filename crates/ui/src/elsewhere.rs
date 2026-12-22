//! Components that only one of the two systems has.

use std::rc::Rc;

use ferrux_protocol::Kind;

use crate::components::SectionContent;
use crate::host::{Describe, Host, Mounted};

/// A component that only one system has, before it says what the other shows.
///
/// It cannot go on a page yet: [`elsewhere`](Self::elsewhere) or
/// [`nowhere_else`](Self::nowhere_else) has to answer first.
#[must_use = "say what the other system shows"]
#[derive(Clone)]
pub struct OnlyOn<T>(T);

impl<T> OnlyOn<T> {
    #[expect(dead_code, reason = "the words only one system has will use it")]
    pub(crate) fn new(component: T) -> Self {
        Self(component)
    }

    /// Changes the component, for the options of its own.
    #[expect(dead_code, reason = "the words only one system has will use it")]
    pub(crate) fn map(self, change: impl FnOnce(T) -> T) -> Self {
        Self(change(self.0))
    }

    /// Shows `item` on the system that does not have this component.
    pub fn elsewhere(self, item: impl SectionContent + 'static) -> Native<T> {
        Native {
            component: self.0,
            elsewhere: Some(Rc::new(item)),
        }
    }

    /// Shows nothing on the system that does not have this component.
    pub fn nowhere_else(self) -> Native<T> {
        Native {
            component: self.0,
            elsewhere: None,
        }
    }
}

/// A component that only one system has, with an answer for the other.
#[derive(Clone)]
pub struct Native<T> {
    component: T,
    elsewhere: Option<Rc<dyn Describe>>,
}

impl<T: SectionContent> SectionContent for Native<T> {}

impl<T: Describe> Describe for Native<T> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = self.component.mount(host);
        // Always there, even empty: a renderer without the component looks for
        // it, and one with the component ignores it.
        let mut elsewhere = host.create(Kind::Elsewhere);
        if let Some(item) = &self.elsewhere {
            elsewhere.append(item.mount(host));
        }
        node.append(elsewhere);
        node
    }
}
