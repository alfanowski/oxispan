use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{Event, Kind, Prop, Role, Symbol};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Something the user can do.
#[derive(Clone)]
pub struct Action {
    title: Dynamic<String>,
    symbol: Option<Symbol>,
    role: Role,
    enabled: Dynamic<bool>,
    run: Rc<dyn Fn()>,
}

/// An action called `title` that does `run`.
///
/// It is [`Role::Secondary`] until told otherwise.
pub fn action(title: impl Into<Dynamic<String>>, run: impl Fn() + 'static) -> Action {
    Action {
        title: title.into(),
        symbol: None,
        role: Role::Secondary,
        enabled: Dynamic::Fixed(true),
        run: Rc::new(run),
    }
}

impl Action {
    /// The idea its icon stands for. The title stays: it is what a screen
    /// reader says.
    #[must_use]
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    /// How much it matters, and what it risks.
    #[must_use]
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Whether it can be done now.
    #[must_use]
    pub fn enabled(mut self, enabled: impl Into<Dynamic<bool>>) -> Self {
        self.enabled = enabled.into();
        self
    }
}

impl Describe for Action {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Action);
        node.bind(&self.title, Prop::Title);
        if let Some(symbol) = self.symbol {
            node.set(Prop::Symbol(symbol));
        }
        node.set(Prop::Role(self.role));
        node.bind(&self.enabled, Prop::Enabled);
        let (enabled, run) = (self.enabled.clone(), Rc::clone(&self.run));
        node.listen(move |event| {
            // Asked again here: a tap can already be on its way when the
            // action is disabled.
            if matches!(event, Event::Activated { .. }) && untracked(|| enabled.get()) {
                run();
            }
        });
        node
    }
}
