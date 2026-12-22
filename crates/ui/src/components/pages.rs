use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop, PropKey};

use super::Page;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Sibling pages in one place.
pub struct Pages {
    current: Signal<usize>,
    pages: Vec<(Dynamic<String>, Page)>,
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
    /// Adds a page named `title`, for the page control and whoever cannot see
    /// the screen.
    #[must_use]
    pub fn page(mut self, title: impl Into<Dynamic<String>>, page: Page) -> Self {
        self.pages.push((title.into(), page));
        self
    }
}

impl Describe for Pages {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Pages);
        let titles: Vec<Dynamic<String>> =
            self.pages.iter().map(|(title, _)| title.clone()).collect();
        let options: Dynamic<Vec<String>> =
            Dynamic::from(move || titles.iter().map(Dynamic::get).collect::<Vec<_>>());
        node.bind(&options, Prop::Options);
        for (_, page) in &self.pages {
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
