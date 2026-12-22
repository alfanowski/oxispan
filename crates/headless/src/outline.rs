//! The tree as text.

use std::fmt;

use ferrux_protocol::{Moment, NodeId, Prop, Source};

use crate::Headless;

/// One line per node, children indented under their parent.
impl fmt::Display for Headless {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_node(f, NodeId::ROOT, 0)
    }
}

impl Headless {
    fn write_node(&self, f: &mut fmt::Formatter<'_>, id: NodeId, depth: usize) -> fmt::Result {
        let Some(view) = self.view(id) else {
            return Ok(());
        };
        write!(f, "{:indent$}{:?}", "", view.kind(), indent = depth * 2)?;
        for prop in view.props.values() {
            match prop {
                Prop::Title(title) => write!(f, " {title:?}")?,
                Prop::Detail(detail) => write!(f, " · {detail}")?,
                Prop::Symbol(symbol) => write!(f, " [{symbol:?}]")?,
                Prop::Role(role) => write!(f, " ({role:?})")?,
                Prop::Purpose(purpose) => write!(f, " <{purpose:?}>")?,
                Prop::Text { value, .. } => write!(f, " = {value:?}")?,
                Prop::Opens(true) => f.write_str(" ›")?,
                Prop::Enabled(false) => f.write_str(" disabled")?,
                Prop::On(on) => f.write_str(if *on { " on" } else { " off" })?,
                Prop::Options(options) => write!(f, " {options:?}")?,
                Prop::Selected(index) => write!(f, " #{index}")?,
                Prop::Moment(Moment::Date(date)) => {
                    write!(
                        f,
                        " {:04}-{:02}-{:02}",
                        date.year(),
                        date.month(),
                        date.day()
                    )?;
                }
                Prop::Moment(Moment::Time(time)) => {
                    write!(f, " {:02}:{:02}", time.hour(), time.minute())?;
                }
                Prop::Range { min, max, .. } => write!(f, " {min}..{max}")?,
                Prop::Amount(amount) => write!(f, " = {amount}")?,
                Prop::Source(Source::Asset(name) | Source::Url(name)) => write!(f, " from {name}")?,
                Prop::Component(name) => write!(f, " {name}")?,
                Prop::Data(value) => write!(f, " {value}")?,
                Prop::Opens(false) | Prop::Enabled(true) => {}
            }
        }
        writeln!(f)?;
        for child in view.children() {
            self.write_node(f, *child, depth + 1)?;
        }
        Ok(())
    }
}
