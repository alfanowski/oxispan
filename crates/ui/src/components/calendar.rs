use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Date, Event, Kind, Moment, Prop, PropKey};

use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A month of days, some marked, one chosen.
#[derive(Clone)]
pub struct Calendar {
    day: Signal<Date>,
    marked: Option<Vec<Date>>,
}

/// A calendar that chooses `day`.
///
/// Only iOS has a native calendar; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what Android shows instead. Every day is Gregorian,
/// whatever calendar the user reads.
pub fn calendar(day: &Signal<Date>) -> OnlyOn<Calendar> {
    OnlyOn::new(Calendar {
        day: day.clone(),
        marked: None,
    })
}

impl OnlyOn<Calendar> {
    /// Marks the days that have something in them.
    pub fn marked(self, days: impl AsRef<[Date]>) -> Self {
        let mut marked = days.as_ref().to_vec();
        marked.sort_unstable();
        marked.dedup();
        self.map(|calendar| Calendar {
            marked: Some(marked),
            ..calendar
        })
    }
}

impl Describe for Calendar {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Calendar);
        if let Some(marked) = &self.marked {
            node.set(Prop::Marked(marked.clone()));
        }
        node.mirror(
            &self.day,
            PropKey::Moment,
            |day| Some(Prop::Moment(Moment::Date(*day))),
            |event| match event {
                Event::Picked {
                    moment: Moment::Date(day),
                    ..
                } => Some(*day),
                _ => None,
            },
        );
        node
    }
}
