use std::rc::Rc;

use ferrux_protocol::{Event, Kind};

use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// What a paste control takes from the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accepts {
    /// Plain text.
    Text,
}

/// A paste control that hands what the user pasted to `run`.
#[derive(Clone)]
pub struct Paste {
    accepts: Accepts,
    run: Rc<dyn Fn(String)>,
}

/// A paste control that accepts `accepts` and does `run` with the text.
///
/// Only iOS has a native paste control; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what Android shows instead.
pub fn paste(accepts: Accepts, run: impl Fn(String) + 'static) -> OnlyOn<Paste> {
    OnlyOn::new(Paste {
        accepts,
        run: Rc::new(run),
    })
}

impl Describe for Paste {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        // Text is the only thing the wire carries for a paste today.
        debug_assert_eq!(self.accepts, Accepts::Text);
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
