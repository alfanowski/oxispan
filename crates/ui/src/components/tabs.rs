use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Event, Kind, Prop, PropKey, Symbol};

use super::Stack;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// The application's top-level destinations, each with its own stack.
pub struct Tabs {
    open: Signal<usize>,
    tabs: Vec<(Dynamic<String>, Symbol, Stack)>,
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
        self.tabs.push((title.into(), symbol, stack));
        self
    }
}

impl Describe for Tabs {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Tabs);
        for (title, symbol, stack) in &self.tabs {
            let mut tab = stack.mount(host);
            tab.bind(title, Prop::Title);
            tab.set(Prop::Symbol(*symbol));
            node.append(tab);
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
