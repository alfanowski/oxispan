use std::rc::Rc;

use oxispan_protocol::{Kind, Prop, Symbol};

use super::Action;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Actions grouped behind one control.
#[derive(Clone)]
pub struct Menu {
    title: Dynamic<String>,
    symbol: Option<Symbol>,
    actions: Vec<Action>,
}

/// A menu called `title`, with nothing in it yet.
pub fn menu(title: impl Into<Dynamic<String>>) -> Menu {
    Menu {
        title: title.into(),
        symbol: None,
        actions: Vec::new(),
    }
}

impl Menu {
    /// The idea its icon stands for.
    #[must_use]
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    /// Adds an action.
    #[must_use]
    pub fn action(mut self, action: Action) -> Self {
        self.actions.push(action);
        self
    }
}

impl Describe for Menu {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Menu);
        node.bind(&self.title, Prop::Title);
        if let Some(symbol) = self.symbol {
            node.set(Prop::Symbol(symbol));
        }
        for action in &self.actions {
            node.append(action.mount(host));
        }
        node
    }
}
