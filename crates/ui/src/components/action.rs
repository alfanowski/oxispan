use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{Event, Kind, Prop, Role, Symbol};

use super::Confirm;
use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// Something the user can do.
#[derive(Clone)]
pub struct Action {
    title: Dynamic<String>,
    symbol: Option<Symbol>,
    role: Role,
    enabled: Dynamic<bool>,
    confirm: Option<Confirm>,
    request: Option<Rc<dyn Describe>>,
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
        confirm: None,
        request: None,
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

    /// The question to ask first.
    #[must_use]
    pub fn confirm(mut self, confirm: Confirm) -> Self {
        self.confirm = Some(confirm);
        self
    }

    /// Whether it can be done now.
    #[must_use]
    pub fn enabled(mut self, enabled: impl Into<Dynamic<bool>>) -> Self {
        self.enabled = enabled.into();
        self
    }

    /// Adds the child node that asks the system for something.
    pub(crate) fn asking(mut self, request: impl Describe + 'static) -> Self {
        self.request = Some(Rc::new(request));
        self
    }
}

impl OnlyOn<Action> {
    /// The idea its icon stands for.
    pub fn symbol(self, symbol: Symbol) -> Self {
        self.map(|action| action.symbol(symbol))
    }

    /// How much it matters, and what it risks.
    pub fn role(self, role: Role) -> Self {
        self.map(|action| action.role(role))
    }

    /// The question to ask first.
    pub fn confirm(self, confirm: Confirm) -> Self {
        self.map(|action| action.confirm(confirm))
    }

    /// Whether it can be done now.
    pub fn enabled(self, enabled: impl Into<Dynamic<bool>>) -> Self {
        self.map(|action| action.enabled(enabled))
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
        if let Some(confirm) = &self.confirm {
            node.append(confirm.mount(host));
        }
        if let Some(request) = &self.request {
            node.append(request.mount(host));
        }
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
