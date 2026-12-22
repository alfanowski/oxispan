use std::cell::RefCell;
use std::rc::Rc;

use ferrux_core::{Effect, Signal};
use ferrux_protocol::{Drawing, Event, Kind, Op, Prop};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A canvas for drawing, kept equal to a signal.
#[derive(Clone)]
pub struct Canvas {
    description: Dynamic<String>,
    drawing: Signal<Drawing>,
}

/// A canvas that shows `drawing` and edits it in place. Only iOS has one.
///
/// The drawing is opaque to the core: it stores what the canvas sends when a
/// stroke ends and gives it back.
pub fn drawing(
    description: impl Into<Dynamic<String>>,
    drawing: &Signal<Drawing>,
) -> OnlyOn<Canvas> {
    OnlyOn::new(Canvas {
        description: description.into(),
        drawing: drawing.clone(),
    })
}

/// What the core knows the renderer to be showing.
struct Shown {
    drawing: Drawing,
    revision: u64,
}

impl Describe for Canvas {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Drawing);
        node.bind(&self.description, Prop::Title);

        let shown = Rc::new(RefCell::new(Shown {
            drawing: Drawing::empty(),
            revision: 0,
        }));
        node.listen({
            let (shown, drawing) = (Rc::clone(&shown), self.drawing.clone());
            move |event| {
                let Event::Drawn {
                    drawing: value,
                    revision,
                    ..
                } = event
                else {
                    return;
                };
                shown.replace(Shown {
                    drawing: value.clone(),
                    revision: *revision,
                });
                drawing.set(value.clone());
            }
        });

        let (host, id, drawing) = (Rc::clone(host), node.id, self.drawing.clone());
        node.keep(Effect::new(move || {
            let mut shown = shown.borrow_mut();
            drawing.with(|value| {
                if *value != shown.drawing {
                    shown.drawing = value.clone();
                    host.push(Op::Set {
                        id,
                        prop: Prop::Drawing {
                            value: value.clone(),
                            revision: shown.revision,
                        },
                    });
                }
            });
        }));
        node
    }
}
