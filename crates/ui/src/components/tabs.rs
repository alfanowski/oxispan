use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop, PropKey, Symbol};

use super::Stack;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// One destination in [`Tabs`].
struct Tab {
    title: Dynamic<String>,
    symbol: Symbol,
    stack: Stack,
    badge: Option<u32>,
}

/// The application's top-level destinations, each with its own stack.
pub struct Tabs {
    open: Signal<usize>,
    tabs: Vec<Tab>,
}

/// Tabs with nothing in them yet. `open` is the one on the screen, counting
/// from 0.
pub fn tabs(open: &Signal<usize>) -> Tabs {
    Tabs {
        open: open.clone(),
        tabs: Vec::new(),
    }
}

impl Tabs {
    /// Adds a destination.
    #[must_use]
    pub fn tab(mut self, title: impl Into<Dynamic<String>>, symbol: Symbol, stack: Stack) -> Self {
        self.tabs.push(Tab {
            title: title.into(),
            symbol,
            stack,
            badge: None,
        });
        self
    }

    /// Gives the tab just added a badge; zero shows nothing.
    ///
    /// # Panics
    ///
    /// When there is no tab yet.
    #[must_use]
    pub fn badge(mut self, count: u32) -> Self {
        self.tabs
            .last_mut()
            .expect("a badge names the tab just added")
            .badge = Some(count);
        self
    }
}

impl Describe for Tabs {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Tabs);
        for tab in &self.tabs {
            let mut destination = tab.stack.mount(host);
            destination.bind(&tab.title, Prop::Title);
            destination.set(Prop::Symbol(tab.symbol));
            if let Some(badge) = tab.badge {
                destination.set(Prop::Badge(badge));
            }
            node.append(destination);
        }
        let count = self.tabs.len();
        node.mirror(
            &self.open,
            PropKey::Selected,
            move |open| {
                (*open < count)
                    .then(|| u32::try_from(*open).ok().map(Prop::Selected))
                    .flatten()
            },
            |event| match event {
                Event::Selected { index, .. } => usize::try_from(*index).ok(),
                _ => None,
            },
        );
        node
    }
}
