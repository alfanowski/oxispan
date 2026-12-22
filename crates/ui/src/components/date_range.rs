use std::rc::Rc;

use ferrux_core::Signal;
use ferrux_protocol::{Date, Event, Kind, Prop, PropKey};

use crate::dynamic::Dynamic;
use crate::elsewhere::OnlyOn;
use crate::host::{Describe, Host, Mounted};

/// A first and a last day, kept equal to a signal.
#[derive(Clone)]
pub struct DateRange {
    title: Dynamic<String>,
    period: Signal<(Date, Date)>,
}

/// A date range called `title` that edits `period`.
///
/// Only Android has a native date range picker; say with
/// [`OnlyOn::elsewhere`] or [`OnlyOn::nowhere_else`] what iOS shows instead.
pub fn date_range(
    title: impl Into<Dynamic<String>>,
    period: &Signal<(Date, Date)>,
) -> OnlyOn<DateRange> {
    OnlyOn::new(DateRange {
        title: title.into(),
        period: period.clone(),
    })
}

impl Describe for DateRange {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::DateRange);
        node.bind(&self.title, Prop::Title);
        node.mirror(
            &self.period,
            PropKey::Period,
            |(from, to)| {
                Some(Prop::Period {
                    from: *from.min(to),
                    to: *from.max(to),
                })
            },
            |event| match event {
                Event::PeriodPicked { from, to, .. } if from <= to => Some((*from, *to)),
                _ => None,
            },
        );
        node
    }
}
