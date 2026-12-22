use std::rc::Rc;

use ferrux_protocol::{Kind, Prop};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// How much of something is done, from none to all.
#[derive(Clone)]
pub struct Progress {
    title: Dynamic<String>,
    fraction: Dynamic<f64>,
}

/// A progress called `title`, filled by `fraction` from 0 to 1.
///
/// Values outside 0 to 1 are pinned to the nearest end, as the system does;
/// a value that is not a number shows nothing done.
pub fn progress(title: impl Into<Dynamic<String>>, fraction: impl Into<Dynamic<f64>>) -> Progress {
    Progress {
        title: title.into(),
        fraction: fraction.into(),
    }
}

/// Keeps a fraction within 0 and 1, where the wire can carry it.
fn pin(fraction: f64) -> f64 {
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
}

impl Describe for Progress {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Progress);
        node.bind(&self.title, Prop::Title);
        let fraction = match &self.fraction {
            Dynamic::Fixed(value) => Dynamic::Fixed(pin(*value)),
            Dynamic::Live(compute) => {
                let compute = Rc::clone(compute);
                Dynamic::Live(Rc::new(move || pin(compute())))
            }
        };
        node.bind(&fraction, Prop::Amount);
        node
    }
}
