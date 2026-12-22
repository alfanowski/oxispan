use std::rc::Rc;

use ferrux_protocol::{Event, Kind, Op, Prop, Symbol};

use crate::host::{Describe, Host, Mounted};

/// One item of a list or a section.
///
/// A row is a plain value, described from its item alone. When the item
/// changes the row is described again, and only the difference is sent.
#[derive(Clone)]
pub struct Row {
    title: String,
    detail: Option<String>,
    symbol: Option<Symbol>,
    open: Option<Rc<dyn Fn()>>,
}

/// A row called `title`.
pub fn row(title: impl Into<String>) -> Row {
    Row {
        title: title.into(),
        detail: None,
        symbol: None,
        open: None,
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

    /// Where it leads.
    #[must_use]
    pub fn on_open(mut self, open: impl Fn() + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }

    /// What it says, in key order.
    fn props(&self) -> impl Iterator<Item = Prop> {
        [
            Some(Prop::Title(self.title.clone())),
            self.detail.clone().map(Prop::Detail),
            self.symbol.map(Prop::Symbol),
            self.open.is_some().then_some(Prop::Opens(true)),
        ]
        .into_iter()
        .flatten()
    }

    fn listen(&self, node: &Mounted) {
        let open = self.open.clone();
        node.listen(move |event| {
            if let (Event::Activated { .. }, Some(open)) = (event, &open) {
                open();
            }
        });
    }

    /// Turns `node`, which shows `previous`, into this row.
    pub(crate) fn update(&self, node: &Mounted, previous: &Self) {
        let old: Vec<Prop> = previous.props().collect();
        let new: Vec<Prop> = self.props().collect();
        for prop in &old {
            let key = prop.key();
            if new.iter().all(|prop| prop.key() != key) {
                node.host().push(Op::Clear { id: node.id, key });
            }
        }
        for prop in new {
            if !old.contains(&prop) {
                node.set(prop);
            }
        }
        // Two closures cannot be compared, and swapping one costs no op.
        self.listen(node);
    }
}

impl Describe for Row {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let node = host.create(Kind::Row);
        self.props().for_each(|prop| node.set(prop));
        self.listen(&node);
        node
    }
}
