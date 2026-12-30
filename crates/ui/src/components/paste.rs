use std::rc::Rc;

use oxispan_protocol::{Event, Kind};

use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A paste control that hands what the user pasted to `run`.
#[derive(Clone)]
pub struct Paste {
    run: Rc<dyn Fn(String)>,
}

/// A paste control that does `run` with the text.
///
/// Only iOS has a native paste control; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what Android shows instead.
pub fn paste(run: impl Fn(String) + 'static) -> OnlyOn<Paste> {
    OnlyOn::new(Paste { run: Rc::new(run) })
}

impl Describe for Paste {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let node = host.create(Kind::Paste);
        let run = Rc::clone(&self.run);
        node.listen(move |event| {
            if let Event::Pasted { text, .. } = event {
                run(text.clone());
            }
        });
        node
    }
}
