use std::rc::Rc;

use oxispan_core::{Signal, untracked};
use oxispan_protocol::{Event, Kind, Prop, PropKey, Role, Symbol};

use super::Confirm;
use crate::dynamic::{Dynamic, same};
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// What an action does when it is done.
#[derive(Clone)]
enum Behavior {
    /// Runs once.
    Run(Rc<dyn Fn()>),
    /// Stays on or off.
    Toggle(Signal<bool>),
}

/// Something the user can do.
#[derive(Clone)]
pub struct Action {
    title: Dynamic<String>,
    symbol: Option<Symbol>,
    role: Role,
    tip: Option<Dynamic<String>>,
    enabled: Dynamic<bool>,
    confirm: Option<Confirm>,
    request: Option<Rc<dyn Describe>>,
    behavior: Behavior,
}

/// An action called `title` that does `run`.
///
/// It is [`Role::Secondary`] until told otherwise.
pub fn action(title: impl Into<Dynamic<String>>, run: impl Fn() + 'static) -> Action {
    Action::new(title, Behavior::Run(Rc::new(run)))
}

/// An action called `title` that stays on or off, equal to `on`.
///
/// It is an [`Action`] in every place one is allowed, with a selected state.
pub fn toggle_action(title: impl Into<Dynamic<String>>, on: &Signal<bool>) -> Action {
    Action::new(title, Behavior::Toggle(on.clone()))
}

impl Action {
    fn new(title: impl Into<Dynamic<String>>, behavior: Behavior) -> Self {
        Self {
            title: title.into(),
            symbol: None,
            role: Role::Secondary,
            tip: None,
            enabled: Dynamic::Fixed(true),
            confirm: None,
            request: None,
            behavior,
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

    /// What is worth knowing about it, for whoever has not used it.
    #[must_use]
    pub fn tip(mut self, tip: impl Into<Dynamic<String>>) -> Self {
        self.tip = Some(tip.into());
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

    /// Whether both actions say the same, fixed, words. One that asks the
    /// system never does: what it asks for may have changed.
    pub(crate) fn says_same(&self, other: &Self) -> bool {
        matches!(
            (&self.behavior, &other.behavior),
            (Behavior::Run(_), Behavior::Run(_)) | (Behavior::Toggle(_), Behavior::Toggle(_))
        ) && self.title.same(&other.title)
            && self.symbol == other.symbol
            && self.role == other.role
            && same(self.tip.as_ref(), other.tip.as_ref(), Dynamic::same)
            && self.enabled.same(&other.enabled)
            && same(
                self.confirm.as_ref(),
                other.confirm.as_ref(),
                Confirm::says_same,
            )
            && self.request.is_none()
            && other.request.is_none()
    }

    /// Listens again, replacing whoever listened before.
    pub(crate) fn listen(&self, node: &mut Mounted) {
        node.clear_effects();
        match &self.behavior {
            Behavior::Toggle(on) => {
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
            }
            Behavior::Run(run) => {
                let (run, enabled) = (Rc::clone(run), self.enabled.clone());
                node.listen(move |event| {
                    // Asked again here: a tap can already be on its way when the
                    // action is disabled.
                    if matches!(event, Event::Activated { .. }) && untracked(|| enabled.get()) {
                        run();
                    }
                });
            }
        }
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
        self.listen(&mut node);
        node.bind(&self.title, Prop::Title);
        if let Some(symbol) = self.symbol {
            node.set(Prop::Symbol(symbol));
        }
        node.set(Prop::Role(self.role));
        if let Some(tip) = &self.tip {
            node.bind(tip, Prop::Tip);
        }
        node.bind(&self.enabled, Prop::Enabled);
        if let Some(confirm) = &self.confirm {
            node.append(confirm.mount(host));
        }
        if let Some(request) = &self.request {
            node.append(request.mount(host));
        }
        node
    }
}
