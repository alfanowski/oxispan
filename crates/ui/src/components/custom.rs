use std::rc::Rc;

use oxispan_protocol::{Event, Kind, Prop};

use crate::custom::{Component, Report};
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

type Listener<C> = Rc<dyn Fn(<C as Component>::Event)>;

/// A component that native code of its own draws.
#[derive(Clone)]
pub struct Custom<C: Component> {
    title: Dynamic<String>,
    data: Dynamic<C>,
    listener: Option<Listener<C>>,
}

/// The component `C` called `title`, showing `data`.
///
/// The title is not optional: it is what a screen reader says first.
pub fn custom<C: Component>(
    title: impl Into<Dynamic<String>>,
    data: impl Into<Dynamic<C>>,
) -> Custom<C> {
    Custom {
        title: title.into(),
        data: data.into(),
        listener: None,
    }
}

impl<C: Component> Custom<C> {
    /// What to do with what it reports.
    #[must_use]
    pub fn on_event(mut self, listener: impl Fn(C::Event) + 'static) -> Self {
        self.listener = Some(Rc::new(listener));
        self
    }
}

impl<C: Component> Describe for Custom<C> {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let name = C::CONTRACT.data.name;
        let mut node = host.create(Kind::Custom);
        node.set(Prop::Component(name.to_owned()));
        node.bind(&self.title, Prop::Title);
        node.bind(&self.data, |data| Prop::Data(data.value()));
        if let Some(listener) = self.listener.clone() {
            node.listen(move |event| {
                if let Event::Reported { event, values, .. } = event {
                    // Core and renderer ship together, so this is a build
                    // mistake, refused like any other message that cannot be read.
                    let event = C::Event::read(*event, values.clone())
                        .unwrap_or_else(|| panic!("{name} has no such event: write its bindings"));
                    listener(event);
                }
            });
        }
        node
    }
}
