use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop, PropKey};

use super::page::{Body, Page};
use crate::host::{Describe, Host, Mounted};

/// Sibling pages in one place.
pub struct Pages {
    current: Signal<usize>,
    pages: Vec<Rc<dyn Describe>>,
}

/// Pages with nothing in them yet. `current` is the one on the screen,
/// counting from 0.
pub fn pages(current: &Signal<usize>) -> Pages {
    Pages {
        current: current.clone(),
        pages: Vec::new(),
    }
}

impl Pages {
    /// Adds a page. Its title is its own.
    #[must_use]
    pub fn page<S: Body + 'static>(mut self, page: Page<S>) -> Self {
        self.pages.push(Rc::new(page));
        self
    }
}

impl Describe for Pages {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Pages);
        for page in &self.pages {
            node.append(page.mount(host));
        }
        let count = self.pages.len();
        node.mirror(
            &self.current,
            PropKey::Selected,
            move |open| {
                if *open < count {
                    u32::try_from(*open).ok().map(Prop::Selected)
                } else {
                    None
                }
            },
            move |event| match event {
                Event::Selected { index, .. } => {
                    usize::try_from(*index).ok().filter(|index| *index < count)
                }
                _ => None,
            },
        );
        node
    }
}
