use std::rc::Rc;

use oxispan_core::{Effect, Signal, untracked};
use oxispan_protocol::{Event, Kind};

use super::Empty;
use super::page::{Body, Page};
use crate::host::{Describe, Host, Mount, Mounted};

/// A page, and what it opens beside it.
pub struct Split(Box<Mount>);

/// A split screen that starts on `first`, opens a page for the value of
/// `open` beside it, and shows `empty` there while nothing is open.
///
/// When the user goes back by hand, `open` follows.
pub fn split<T, S, P>(
    first: Page<S>,
    open: &Signal<Option<T>>,
    page: impl Fn(&T) -> Page<P> + 'static,
    empty: Empty,
) -> Split
where
    T: Clone + PartialEq + 'static,
    S: Body + 'static,
    P: Body + 'static,
{
    let open = open.clone();
    let page = Rc::new(page);
    Split(Box::new(move |host| {
        let mut node = host.create(Kind::Split);
        let first = first.mount(host);
        let first_id = first.id;
        node.append(first);

        let (host, id) = (Rc::clone(host), node.id);
        let (open, page, empty) = (open.clone(), Rc::clone(&page), empty.clone());
        let mut shown: Option<(Option<T>, Mounted)> = None;
        node.keep(Effect::new(move || {
            let wanted = open.get();
            if shown.as_ref().map(|(value, _)| value) == Some(&wanted) {
                return;
            }
            if let Some((_, gone)) = shown.take() {
                gone.remove();
            }
            let detail = match &wanted {
                Some(value) => {
                    let detail = untracked(|| page(value)).mount(&host);
                    let open = open.clone();
                    detail.listen(move |event| {
                        if matches!(event, Event::Left { .. }) {
                            open.set(None);
                        }
                    });
                    detail
                }
                None => untracked(|| empty.mount(&host)),
            };
            detail.place(id, Some(first_id));
            shown = Some((wanted, detail));
        }));
        node
    }))
}

impl Describe for Split {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        self.0(host)
    }
}
