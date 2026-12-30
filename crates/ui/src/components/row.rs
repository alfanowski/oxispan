use std::rc::Rc;

use oxispan_core::untracked;
use oxispan_protocol::{Event, Kind, Prop, Source, Symbol};

use super::Action;
use crate::host::{Describe, Host, Mounted};
use crate::keyed::Value;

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

    /// Says what the row is onto `node`, compared with `previous` when it is
    /// an update. One description serves both paths.
    fn describe(&self, node: &Mounted, previous: Option<Self>) {
        let (title, detail, symbol, picture, badge, open) = match previous {
            Some(Row {
                title,
                detail,
                symbol,
                picture,
                badge,
                open,
                ..
            }) => (Some(title), detail, symbol, picture, badge, open),
            None => (None, None, None, None, None, None),
        };
        node.say(title, &self.title, Prop::Title);
        node.say(detail, self.detail.as_ref(), Prop::Detail);
        node.say(symbol, self.symbol.as_ref(), Prop::Symbol);
        node.say(picture, self.picture.as_ref(), Prop::Source);
        node.say(badge, self.badge.as_ref(), Prop::Badge);
        node.say(
            open.map(|_| true),
            self.open.is_some().then_some(&true),
            Prop::Opens,
        );
    }

    /// Listens only when the row leads somewhere: a list has thousands.
    fn listen(&self, node: &Mounted) {
        if let Some(open) = self.open.clone() {
            node.listen(move |event| {
                if let Event::Activated { .. } = event {
                    open();
                }
            });
        }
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
        self.describe(&node, None);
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

    fn update(&self, node: &mut Mounted, previous: Self) {
        self.sync_actions(node, &previous);
        if previous.open.is_some() && self.open.is_none() {
            node.ignore();
        }
        self.describe(node, Some(previous));
        // Two closures cannot be compared, and swapping one costs no op.
        self.listen(node);
    }
}
