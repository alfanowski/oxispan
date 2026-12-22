use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{Event, Kind, Prop, Role, Symbol};

use super::Confirm;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// Something the user can do.
#[derive(Clone)]
pub struct Action {
    title: Dynamic<String>,
    symbol: Option<Symbol>,
    role: Role,
    tip: Option<Dynamic<String>>,
    enabled: Dynamic<bool>,
    confirm: Option<Confirm>,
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
        tip: None,
        enabled: Dynamic::Fixed(true),
        confirm: None,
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

    /// The properties it says, as they are now.
    pub(crate) fn props(&self) -> Vec<Prop> {
        let title = untracked(|| self.title.get());
        let enabled = untracked(|| self.enabled.get());
        let tip = self.tip.as_ref().map(|tip| untracked(|| tip.get()));
        let mut props = vec![Prop::Title(title)];
        if let Some(symbol) = self.symbol {
            props.push(Prop::Symbol(symbol));
        }
        props.push(Prop::Role(self.role));
        if let Some(tip) = tip {
            props.push(Prop::Tip(tip));
        }
        props.push(Prop::Enabled(enabled));
        props
    }

    /// Whether `other` can take this action's place without rebuilding its
    /// node: every live binding must be the same closure, and the question
    /// must stay in the same shape.
    pub(crate) fn compatible(&self, other: &Self) -> bool {
        self.title.compatible(&other.title)
            && self.enabled.compatible(&other.enabled)
            && match (&self.tip, &other.tip) {
                (Some(first), Some(second)) => first.compatible(second),
                (None, None) => true,
                _ => false,
            }
            && match (&self.confirm, &other.confirm) {
                (Some(first), Some(second)) => first.compatible(second),
                (None, None) => true,
                _ => false,
            }
    }

    /// Turns `node`, which runs `previous`, into this action, in place.
    ///
    /// The caller has checked [`compatible`](Self::compatible); a different
    /// closure or question shape is rebuilt by the row instead.
    pub(crate) fn update(&self, node: &mut Mounted, previous: &Self) {
        debug_assert!(previous.compatible(self));
        let old = previous.props();
        let new = self.props();
        crate::host::update_props(node, &old, &new);
        if let (Some(old_confirm), Some(confirm)) = (&previous.confirm, &self.confirm)
            && let Some(child) = node.children_mut().first_mut()
        {
            let old = old_confirm.props();
            let new = confirm.props();
            crate::host::update_props(child, &old, &new);
        }
        self.listen(node);
    }

    fn listen(&self, node: &Mounted) {
        let (enabled, run) = (self.enabled.clone(), Rc::clone(&self.run));
        node.listen(move |event| {
            // Asked again here: a tap can already be on its way when the
            // action is disabled.
            if matches!(event, Event::Activated { .. }) && untracked(|| enabled.get()) {
                run();
            }
        });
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
        if let Some(tip) = &self.tip {
            node.bind(tip, Prop::Tip);
        }
        node.bind(&self.enabled, Prop::Enabled);
        if let Some(confirm) = &self.confirm {
            node.append(confirm.mount(host));
        }
        self.listen(&node);
        node
    }
}
