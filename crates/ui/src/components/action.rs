use std::rc::Rc;

use ferrux_core::{Signal, untracked};
use ferrux_protocol::{Event, Kind, Prop, PropKey, Role, Symbol};

use super::Confirm;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Something the user can do.
#[derive(Clone)]
pub struct Action {
    title: Dynamic<String>,
    symbol: Option<Symbol>,
    role: Role,
    enabled: Dynamic<bool>,
    confirm: Option<Confirm>,
    run: Option<Rc<dyn Fn()>>,
    on: Option<Signal<bool>>,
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
        run: Some(Rc::new(run)),
        on: None,
    }
}

impl Action {
    /// An action called `title` that stays on or off, equal to `on`.
    pub(crate) fn toggling(title: impl Into<Dynamic<String>>, on: &Signal<bool>) -> Self {
        Self {
            title: title.into(),
            symbol: None,
            role: Role::Secondary,
            enabled: Dynamic::Fixed(true),
            confirm: None,
            run: None,
            on: Some(on.clone()),
        }
    }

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
        if let Some(on) = &self.on {
            let enabled = self.enabled.clone();
            node.mirror(
                on,
                PropKey::On,
                |on| Some(Prop::On(*on)),
                move |event| match event {
                    // Asked again here: a tap can already be on its way when
                    // the action is disabled.
                    Event::Toggled { on, .. } if untracked(|| enabled.get()) => Some(*on),
                    _ => None,
                },
            );
        } else if let Some(run) = &self.run {
            let (run, enabled) = (Rc::clone(run), self.enabled.clone());
            node.listen(move |event| {
                // Asked again here: a tap can already be on its way when the
                // action is disabled.
                if matches!(event, Event::Activated { .. }) && untracked(|| enabled.get()) {
                    run();
                }
            });
        }
        node
    }
}
