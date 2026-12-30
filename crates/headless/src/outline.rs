//! The tree as text.

use std::fmt;

use oxispan_protocol::{Date, Moment, NodeId, Prop, Source};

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
                Prop::Moment(Moment::Date(date)) => write!(f, " {}", day(*date))?,
                Prop::Moment(Moment::Time(time)) => {
                    write!(f, " {:02}:{:02}", time.hour(), time.minute())?;
                }
                Prop::Range(range) => write!(f, " {}..{}", range.min(), range.max())?,
                Prop::Amount(amount) => write!(f, " = {amount}")?,
                Prop::Source(Source::Asset(name) | Source::Url(name)) => write!(f, " from {name}")?,
                Prop::Badge(count @ 1..) => write!(f, " ({count})")?,
                Prop::Refreshing(true) => f.write_str(" refreshing")?,
                Prop::Tip(tip) => write!(f, " ? {tip}")?,
                Prop::Span(span) => write!(f, " = {}..{}", span.from(), span.to())?,
                Prop::Period { from, to } => write!(f, " {}..{}", day(*from), day(*to))?,
                Prop::Marked(days) => {
                    for marked in days {
                        write!(f, " *{}", day(*marked))?;
                    }
                }
                Prop::Color(color) => write!(
                    f,
                    " #{:02x}{:02x}{:02x}",
                    color.red, color.green, color.blue
                )?,
                Prop::Font(family) => write!(f, " = {family}")?,
                Prop::Chosen(indexes) => {
                    for index in indexes {
                        write!(f, " #{index}")?;
                    }
                }
                Prop::Tokens(tokens) => write!(f, " {tokens:?}")?,
                Prop::Address(address) => write!(f, " at {address}")?,
                Prop::Hosts(hosts) => write!(f, " inside {hosts:?}")?,
                Prop::Persistent(true) => f.write_str(" persistent")?,
                Prop::Playing(true) => f.write_str(" playing")?,
                Prop::Coordinate(coordinate) => {
                    write!(f, " @{},{}", coordinate.latitude(), coordinate.longitude())?;
                }
                Prop::Drawing { value, .. } => write!(f, " ({} bytes)", value.len())?,
                Prop::Request(request) => write!(f, " ask#{}", request.tag())?,
                Prop::Opens(false)
                | Prop::Enabled(true)
                | Prop::Badge(0)
                | Prop::Refreshing(false)
                | Prop::Persistent(false)
                | Prop::Playing(false) => {}
                Prop::Component(name) => write!(f, " {name}")?,
                Prop::Data(value) => write!(f, " {value}")?,
            }
        }
        writeln!(f)?;
        for child in view.children() {
            self.write_node(f, *child, depth + 1)?;
        }
        Ok(())
    }
}

fn day(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}
