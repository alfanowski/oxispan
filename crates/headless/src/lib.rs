//! A renderer without a screen.
//!
//! [`Headless`] keeps the tree a native renderer would keep and holds the core
//! to the protocol: any batch that breaks a rule is a [`Violation`]. It backs
//! the tests, the examples, and anyone writing a renderer who wants a
//! reference to compare with.

mod outline;
mod violation;

use std::collections::{BTreeMap, BTreeSet};

use oxispan_protocol::{Batch, Event, Kind, NodeId, Op, Prop, PropKey};

pub use violation::Violation;

/// A node as a renderer knows it.
#[derive(Clone, Debug)]
pub struct View {
    kind: Kind,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    props: BTreeMap<PropKey, Prop>,
    /// The node's own edit count.
    revision: u64,
}

impl View {
    const fn new(kind: Kind) -> Self {
        Self {
            kind,
            parent: None,
            children: Vec::new(),
            props: BTreeMap::new(),
            revision: 0,
        }
    }

    /// What it is.
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// What is under it, in order.
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    /// What it says for `key`.
    pub fn prop(&self, key: PropKey) -> Option<&Prop> {
        self.props.get(&key)
    }

    /// Its title, or nothing.
    pub fn title(&self) -> &str {
        match self.prop(PropKey::Title) {
            Some(Prop::Title(title)) => title,
            _ => "",
        }
    }

    /// A field's text, or nothing.
    pub fn text(&self) -> &str {
        match self.prop(PropKey::Text) {
            Some(Prop::Text { value, .. }) => value,
            _ => "",
        }
    }
}

/// The tree, as of the last batch applied.
#[derive(Clone, Debug)]
pub struct Headless {
    views: BTreeMap<NodeId, View>,
    used: BTreeSet<NodeId>,
    sequence: u64,
}

impl Default for Headless {
    fn default() -> Self {
        Self::new()
    }
}

impl Headless {
    /// A renderer that has only the root.
    pub fn new() -> Self {
        Self {
            views: BTreeMap::from([(NodeId::ROOT, View::new(Kind::App))]),
            used: BTreeSet::from([NodeId::ROOT]),
            sequence: 0,
        }
    }

    /// Applies `batch`.
    ///
    /// # Errors
    ///
    /// When the batch breaks a rule of the protocol. That is a bug in the
    /// core, and the tree is no longer meaningful.
    pub fn apply(&mut self, batch: &Batch) -> Result<(), Violation> {
        let expected = self.sequence + 1;
        if batch.sequence != expected {
            return Err(Violation::Sequence {
                expected,
                found: batch.sequence,
            });
        }
        self.sequence = expected;
        batch.ops.iter().try_for_each(|op| self.apply_op(op))
    }

    fn apply_op(&mut self, op: &Op) -> Result<(), Violation> {
        match op {
            Op::Create { id, kind } => {
                if !self.used.insert(*id) {
                    return Err(Violation::Duplicate(*id));
                }
                self.views.insert(*id, View::new(*kind));
            }
            Op::Set { id, prop } => {
                let view = self.view_mut(*id)?;
                // The text or drawing being edited belongs to the renderer.
                let outdated = matches!(
                    prop,
                    Prop::Text { revision, .. } | Prop::Drawing { revision, .. }
                        if *revision < view.revision
                );
                if !outdated {
                    view.props.insert(prop.key(), prop.clone());
                }
            }
            Op::Clear { id, key } => {
                let view = self.view_mut(*id)?;
                if !key.clearable() {
                    return Err(Violation::NeverCleared(*id, *key));
                }
                if view.props.remove(key).is_none() {
                    return Err(Violation::NothingToClear(*id, *key));
                }
            }
            Op::Place {
                parent,
                child,
                after,
            } => self.place(*parent, *child, *after)?,
            Op::Remove { id } => {
                movable(*id)?;
                self.detach(*id)?;
                self.forget(*id);
            }
        }
        Ok(())
    }

    fn place(
        &mut self,
        parent: NodeId,
        child: NodeId,
        after: Option<NodeId>,
    ) -> Result<(), Violation> {
        movable(child)?;
        let mut above = Some(parent);
        while let Some(id) = above {
            if id == child {
                return Err(Violation::Cycle(child));
            }
            above = self.known(id)?.parent;
        }
        self.detach(child)?;
        let siblings = &mut self.view_mut(parent)?.children;
        let position = match after {
            None => 0,
            // Searched from the end, where appending finds it at once.
            Some(sibling) => {
                1 + siblings
                    .iter()
                    .rposition(|id| *id == sibling)
                    .ok_or(Violation::NotASibling { child, sibling })?
            }
        };
        siblings.insert(position, child);
        self.view_mut(child)?.parent = Some(parent);
        Ok(())
    }

    fn detach(&mut self, id: NodeId) -> Result<(), Violation> {
        if let Some(parent) = self.view_mut(id)?.parent.take() {
            self.view_mut(parent)?.children.retain(|child| *child != id);
        }
        Ok(())
    }

    fn forget(&mut self, id: NodeId) {
        for child in self
            .views
            .remove(&id)
            .map_or(Vec::new(), |view| view.children)
        {
            self.forget(child);
        }
    }

    fn known(&self, id: NodeId) -> Result<&View, Violation> {
        self.views.get(&id).ok_or(Violation::Unknown(id))
    }

    fn view_mut(&mut self, id: NodeId) -> Result<&mut View, Violation> {
        self.views.get_mut(&id).ok_or(Violation::Unknown(id))
    }

    /// The view of `id`, if it is in the tree.
    pub fn view(&self, id: NodeId) -> Option<&View> {
        self.views.get(&id)
    }

    /// How many nodes there are, the root and any unattached one included.
    pub fn len(&self) -> usize {
        self.views.len()
    }

    /// Whether there is nothing but the root.
    pub fn is_empty(&self) -> bool {
        self.len() == 1
    }

    /// The first node of this kind and title, in creation order.
    pub fn find(&self, kind: Kind, title: &str) -> Option<NodeId> {
        self.views
            .iter()
            .find(|(_, view)| view.kind == kind && view.title() == title)
            .map(|(id, _)| *id)
    }

    /// The titles of the rows under `list`, in order.
    pub fn titles(&self, list: NodeId) -> Vec<&str> {
        self.view(list)
            .into_iter()
            .flat_map(View::children)
            .filter_map(|id| self.view(*id))
            .map(View::title)
            .collect()
    }

    /// Draws `drawing` on a canvas, as a user would, and returns what the
    /// renderer reports.
    ///
    /// # Panics
    ///
    /// When there is no such node.
    pub fn type_drawing(&mut self, canvas: NodeId, drawing: &[u8]) -> Event {
        let view = self
            .views
            .get_mut(&canvas)
            .expect("the canvas is in the tree");
        view.revision += 1;
        let revision = view.revision;
        let value = drawing.to_vec();
        view.props.insert(
            PropKey::Drawing,
            Prop::Drawing {
                value: value.clone(),
                revision,
            },
        );
        Event::Drawn {
            id: canvas,
            drawing: value,
            revision,
        }
    }

    /// Types `text` into a field, as a user would, and returns what the
    /// renderer reports.
    ///
    /// # Panics
    ///
    /// When there is no such node.
    pub fn type_text(&mut self, field: NodeId, text: &str) -> Event {
        let view = self
            .views
            .get_mut(&field)
            .expect("the field is in the tree");
        view.revision += 1;
        let revision = view.revision;
        let value = text.to_owned();
        view.props
            .insert(PropKey::Text, Prop::Text { value, revision });
        Event::TextEdited {
            id: field,
            text: text.to_owned(),
            revision,
        }
    }
}

/// Refuses any removal or placement of the root.
fn movable(id: NodeId) -> Result<(), Violation> {
    if id == NodeId::ROOT {
        Err(Violation::Root(id))
    } else {
        Ok(())
    }
}
