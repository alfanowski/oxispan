use std::rc::Rc;

use oxispan_core::{Effect, Signal, untracked};
use oxispan_protocol::{Event, Kind, Prop};

use super::page::{Body, Page};
use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mount, Mounted};

/// A navigation stack: a first page, and the ones on top of it.
pub struct Stack {
    mount: Box<Mount>,
    badge: Option<Dynamic<u32>>,
}

/// A stack that starts on `first` and shows a page for each step of `path`.
///
/// The path is ordinary state: push a route to open its page, truncate it to
/// go back. When the user goes back by hand, the path follows.
pub fn stack<R, S, T>(
    first: Page<S>,
    path: &Signal<Vec<R>>,
    page: impl Fn(&R) -> Page<T> + 'static,
) -> Stack
where
    R: Clone + PartialEq + 'static,
    S: Body + 'static,
    T: Body + 'static,
{
    let path = path.clone();
    let page = Rc::new(page);
    Stack {
        mount: Box::new(move |host| {
            let mut node = host.create(Kind::Stack);
            let first = first.mount(host);
            let first_id = first.id;
            node.append(first);

            let (host, id) = (Rc::clone(host), node.id);
            let (path, page) = (path.clone(), Rc::clone(&page));
            let mut open: Vec<(R, Mounted)> = Vec::new();
            node.keep(Effect::new(move || {
                let routes = path.get();
                let kept = open
                    .iter()
                    .zip(&routes)
                    .take_while(|((shown, _), route)| shown == *route)
                    .count();
                while open.len() > kept {
                    if let Some((_, top)) = open.pop() {
                        top.remove();
                    }
                }
                for (depth, route) in routes.into_iter().enumerate().skip(kept) {
                    let below = open.last().map_or(first_id, |(_, page)| page.id);
                    let mounted = untracked(|| page(&route)).mount(&host);
                    mounted.listen({
                        let path = path.clone();
                        move |event| {
                            if matches!(event, Event::Left { .. }) {
                                path.update(|path| path.truncate(depth));
                            }
                        }
                    });
                    mounted.place(id, Some(below));
                    open.push((route, mounted));
                }
            }));
            node
        }),
        badge: None,
    }
}

impl Stack {
    /// How many things wait inside the tab this stack belongs to; zero shows
    /// nothing. It follows the state like any other value.
    #[must_use]
    pub fn badge(mut self, count: impl Into<Dynamic<u32>>) -> Self {
        self.badge = Some(count.into());
        self
    }
}

impl Describe for Stack {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = (self.mount)(host);
        if let Some(badge) = &self.badge {
            node.bind(badge, Prop::Badge);
        }
        node
    }
}
