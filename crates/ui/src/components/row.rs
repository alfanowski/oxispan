use std::rc::Rc;

use ferrux_core::untracked;
use ferrux_protocol::{Event, Kind, Prop, Source, Symbol};

use super::Action;
use crate::host::{Describe, Host, Mounted};
use crate::keyed::{Value, update_props};

/// One item of a list or a section.
///
/// A row is a plain value, described from its item alone. When the item
/// changes the row is described again, and only the difference is sent.
#[derive(Clone)]
pub struct Row {
    title: String,
    detail: Option<String>,
    symbol: Option<Symbol>,
    picture: Option<Source>,
    badge: Option<u32>,
    open: Option<Rc<dyn Fn()>>,
    actions: Vec<Action>,
}

/// A row called `title`.
pub fn row(title: impl Into<String>) -> Row {
    Row {
        title: title.into(),
        detail: None,
        symbol: None,
        picture: None,
        badge: None,
        open: None,
        actions: Vec::new(),
    }
}

impl Row {
    /// What completes the title.
    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The idea its icon stands for.
    #[must_use]
    pub fn symbol(mut self, symbol: Symbol) -> Self {
        self.symbol = Some(symbol);
        self
    }

    /// Where its picture comes from, shown as a grid or carousel cell and at
    /// the start of a list row.
    #[must_use]
    pub fn picture(mut self, source: Source) -> Self {
        self.picture = Some(source);
        self
    }

    /// How many things wait inside; zero shows nothing.
    #[must_use]
    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }

    /// Where it leads.
    #[must_use]
    pub fn on_open(mut self, open: impl Fn() + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }

    /// Adds one of the row's own actions, given by swiping and to `VoiceOver`.
    #[must_use]
    pub fn action(mut self, action: Action) -> Self {
        self.actions.push(action);
        self
    }

    /// What it says, in key order.
    pub(crate) fn props(&self) -> impl Iterator<Item = Prop> {
        [
            Some(Prop::Title(self.title.clone())),
            self.detail.clone().map(Prop::Detail),
            self.symbol.map(Prop::Symbol),
            self.picture.clone().map(Prop::Source),
            self.badge.map(Prop::Badge),
            self.open.is_some().then_some(Prop::Opens(true)),
        ]
        .into_iter()
        .flatten()
    }

    pub(crate) fn listen(&self, node: &Mounted) {
        let open = self.open.clone();
        node.listen(move |event| {
            if let (Event::Activated { .. }, Some(open)) = (event, &open) {
                open();
            }
        });
    }

    /// Keeps the row's action children equal to `self.actions`, keeping and
    /// listening again to the ones whose words did not change.
    fn sync_actions(&self, node: &mut Mounted, previous: &Self) {
        let host = Rc::clone(node.host());
        let parent = node.id;
        let mut old_children = std::mem::take(node.children_mut()).into_iter();
        let mut children = Vec::with_capacity(self.actions.len());
        let mut above = None;
        for (index, action) in self.actions.iter().enumerate() {
            let existing = old_children.next();
            let child = match (previous.actions.get(index), existing) {
                (Some(old), Some(mut existing)) if old.says_same(action) => {
                    action.listen(&mut existing);
                    existing
                }
                (_, existing) => {
                    if let Some(old) = existing {
                        old.remove();
                    }
                    let fresh = untracked(|| action.mount(&host));
                    fresh.place(parent, above);
                    fresh
                }
            };
            above = Some(child.id);
            children.push(child);
        }
        for gone in old_children {
            gone.remove();
        }
        *node.children_mut() = children;
    }
}

impl Describe for Row {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Row);
        self.props().for_each(|prop| node.set(prop));
        for action in &self.actions {
            node.append(action.mount(host));
        }
        self.listen(&node);
        node
    }
}

impl Value for Row {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        <Self as Describe>::mount(self, host)
    }

    fn update(&self, node: &mut Mounted, previous: &Self) {
        let old: Vec<Prop> = previous.props().collect();
        let new: Vec<Prop> = self.props().collect();
        update_props(node, &old, &new);
        self.sync_actions(node, previous);
        // Two closures cannot be compared, and swapping one costs no op.
        self.listen(node);
    }
}
