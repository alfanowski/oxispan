use std::rc::Rc;

use ferrux_core::{Effect, Signal, untracked};
use ferrux_protocol::{Event, Kind};

use super::Page;
use crate::host::{Describe, Host, Mount, Mounted};

/// A navigation stack: a first page, and the ones on top of it.
pub struct Stack(Box<Mount>);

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
    S: 'static,
    T: 'static,
{
    let path = path.clone();
    let page = Rc::new(page);
    Stack(Box::new(move |host| {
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
    }))
}

impl Describe for Stack {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}
