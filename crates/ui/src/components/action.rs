use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{Event, Kind, Prop, Role, Symbol};

use super::Confirm;
use crate::dynamic::Dynamic;
use crate::host::{Describe, Field, Host, Mounted, update_props};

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

    fn fields(&self) -> [Field<'_>; 5] {
        [
            Field::Text(&self.title, Prop::Title),
            self.symbol
                .map_or(Field::Absent, |symbol| Field::Value(Prop::Symbol(symbol))),
            Field::Value(Prop::Role(self.role)),
            self.tip
                .as_ref()
                .map_or(Field::Absent, |tip| Field::Text(tip, Prop::Tip)),
            Field::Flag(&self.enabled, Prop::Enabled),
        ]
    }

    /// The properties it says, as they are now.
    pub(crate) fn props(&self) -> Vec<Prop> {
        self.fields()
            .into_iter()
            .filter_map(|field| field.prop())
            .collect()
    }

    /// Whether everything it says is fixed, so a row can write it in place.
    pub(crate) fn fixed(&self) -> bool {
        self.fields().iter().all(Field::fixed) && self.confirm.as_ref().is_none_or(Confirm::fixed)
    }

    /// Turns `node`, which runs `previous`, into this action, in place.
    ///
    /// The caller has checked that both actions are fixed; a live value is
    /// mounted again by the row instead.
    pub(crate) fn update(&self, node: &mut Mounted, previous: &Self) {
        debug_assert!(previous.fixed() && self.fixed());
        update_props(node, &previous.props(), &self.props());
        match (&previous.confirm, &self.confirm) {
            (Some(old), Some(new)) => {
                if let Some(child) = node.children_mut().first_mut() {
                    new.update(child, old);
                }
            }
            (old, new) => {
                if old.is_some()
                    && let Some(child) = node.children_mut().pop()
                {
                    child.remove();
                }
                if let Some(new) = new {
                    let host = Rc::clone(node.host());
                    let fresh = untracked(|| new.mount(&host));
                    fresh.place(node.id, None);
                    node.children_mut().push(fresh);
                }
            }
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
        for field in self.fields() {
            field.bind(&mut node);
        }
        if let Some(confirm) = &self.confirm {
            node.append(confirm.mount(host));
        }
        self.listen(&node);
        node
    }
}
