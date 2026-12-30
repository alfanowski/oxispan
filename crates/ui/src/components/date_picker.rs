use std::rc::Rc;

use oxispan_core::Signal;
use oxispan_protocol::{Date, Event, Kind, Moment, Prop, PropKey, Time};

use crate::dynamic::Dynamic;
use crate::host::{Describe, Host, Mounted};

/// A day or a time of day, kept equal to a signal.
#[derive(Clone)]
pub struct DatePicker {
    title: Dynamic<String>,
    value: Value,
}

#[derive(Clone)]
enum Value {
    Date(Signal<Date>),
    Time(Signal<Time>),
}

/// A picker called `title` for a day.
pub fn date_picker(title: impl Into<Dynamic<String>>, date: &Signal<Date>) -> DatePicker {
    DatePicker {
        title: title.into(),
        value: Value::Date(date.clone()),
    }
}

/// A picker called `title` for a time of day.
pub fn time_picker(title: impl Into<Dynamic<String>>, time: &Signal<Time>) -> DatePicker {
    DatePicker {
        title: title.into(),
        value: Value::Time(time.clone()),
    }
}

impl Describe for DatePicker {
    fn mount(&self, host: &Rc<Host>) -> Mounted {
        let mut node = host.create(Kind::DatePicker);
        node.bind(&self.title, Prop::Title);
        match &self.value {
            Value::Date(date) => node.mirror(
                date,
                PropKey::Moment,
                |date| Some(Prop::Moment(Moment::Date(*date))),
                |event| match event {
                    Event::Picked {
                        moment: Moment::Date(date),
                        ..
                    } => Some(*date),
                    _ => None,
                },
            ),
            Value::Time(time) => node.mirror(
                time,
                PropKey::Moment,
                |time| Some(Prop::Moment(Moment::Time(*time))),
                |event| match event {
                    Event::Picked {
                        moment: Moment::Time(time),
                        ..
                    } => Some(*time),
                    _ => None,
                },
            ),
        }
        node
    }
}
