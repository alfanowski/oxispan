use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Date, Event, Kind, Moment, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A month of days, some marked, one chosen.
#[derive(Clone)]
pub struct Calendar {
    day: Signal<Date>,
    marked: Dynamic<Vec<Date>>,
}

/// A calendar that chooses `day`.
///
/// Only iOS has a native calendar; say with [`OnlyOn::elsewhere`] or
/// [`OnlyOn::nowhere_else`] what Android shows instead. Every day is Gregorian,
/// whatever calendar the user reads.
pub fn calendar(day: &Signal<Date>) -> OnlyOn<Calendar> {
    OnlyOn::new(Calendar {
        day: day.clone(),
        marked: Dynamic::Fixed(Vec::new()),
    })
}

impl OnlyOn<Calendar> {
    /// Marks the days that have something in them.
    ///
    /// The days may be fixed, a [`Signal`] or a computation; they are sorted
    /// and without repeats when sent.
    pub fn marked(self, days: impl Into<Dynamic<Vec<Date>>>) -> Self {
        let days = days.into();
        self.map(|calendar| Calendar {
            marked: days,
            ..calendar
        })
    }
}

impl Describe for Calendar {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::Calendar);
        let marked = self.marked.map(|mut days| {
            days.sort_unstable();
            days.dedup();
            days
        });
        node.bind(&marked, Prop::Marked);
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
