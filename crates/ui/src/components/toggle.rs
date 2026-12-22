use std::cell::Cell;
use std::rc::Rc;

use ferrux_core::{Effect, Signal};
use ferrux_protocol::{Event, Kind, Op, Prop};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// A setting that is on or off, kept equal to a signal.
#[derive(Clone)]
pub struct Toggle {
    title: Dynamic<String>,
    on: Signal<bool>,
}

/// A toggle called `title` that switches `on`.
pub fn toggle(title: impl Into<Dynamic<String>>, on: &Signal<bool>) -> Toggle {
    Toggle {
        title: title.into(),
        on: on.clone(),
    }
}

impl Describe for Toggle {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Toggle);
        node.bind(&self.title, Prop::Title);

        // What the renderer shows: a switch the user moved is already there.
        let shown = Rc::new(Cell::new(None));
        node.listen({
            let (shown, signal) = (Rc::clone(&shown), self.on.clone());
            move |event| {
                if let Event::Toggled { on, .. } = event {
                    shown.set(Some(*on));
                    signal.set(*on);
                }
            }
        });

        let (host, id, signal) = (Rc::clone(host), node.id, self.on.clone());
        node.keep(Effect::new(move || {
            let on = signal.get();
            if shown.replace(Some(on)) != Some(on) {
                host.push(Op::Set {
                    id,
                    prop: Prop::On(on),
                });
            }
        }));
        node
    }
}
