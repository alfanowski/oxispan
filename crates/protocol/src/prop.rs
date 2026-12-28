//! What a node says about itself.

use crate::{Color, Coordinate, Date, Moment, PropKey, Purpose, Request, Role, Symbol, Value};

/// One property of a node: always a meaning, never an appearance.
///
/// There is no colour, font, spacing or position here, by rule
/// (`docs/decisions/0002-no-graphic-parameters.md`).
#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    /// The node's name: what a screen reader says first.
    Title(String),
    /// What completes the title.
    Detail(String),
    /// The idea its icon stands for.
    Symbol(Symbol),
    /// How much it matters.
    Role(Role),
    /// Whether it answers to the user now.
    Enabled(bool),
    /// Whether activating it leads somewhere.
    Opens(bool),
    /// What a field is for.
    Purpose(Purpose),
    /// A field's text, and the last edit the core had seen when it wrote it.
    ///
    /// The renderer owns the text being typed: it drops a write whose
    /// `revision` is older than its own.
    Text {
        /// The new text.
        value: String,
        /// The revision of the last [`TextEdited`](crate::Event::TextEdited)
        /// the core had received; `0` before any.
        revision: u64,
    },
    /// Whether a toggle is on.
    On(bool),
    /// The names of what can be chosen, in order.
    Options(Vec<String>),
    /// Which option, or which tab, counting from 0.
    Selected(u32),
    /// The date or the time a picker holds.
    Moment(Moment),
    /// What a slider goes between, and by how much if not freely.
    Range(Range),
    /// Where a slider is.
    Amount(f64),
    /// Where a picture comes from.
    Source(Source),
    /// How many things wait inside. `0` shows nothing.
    Badge(u32),
    /// A collection can be asked for again, and whether that is under way.
    Refreshing(bool),
    /// What is worth knowing about an action, for whoever has not used it.
    Tip(String),
    /// The part of a range that was chosen.
    Span(Span),
    /// The days that were chosen, first and last included.
    Period {
        /// The first day.
        from: Date,
        /// The last day.
        to: Date,
    },
    /// The days that have something in them, sorted and without repeats.
    Marked(Vec<Date>),
    /// The colour a picker holds.
    Color(Color),
    /// The typeface a picker holds, by family name.
    Font(String),
    /// Which options, counting from 0 and in order.
    Chosen(Vec<u32>),
    /// The short texts a token field holds, in order.
    Tokens(Vec<String>),
    /// Where a web view or a link preview goes.
    Address(String),
    /// The hosts a web view keeps inside; everything else opens in the browser.
    Hosts(Vec<String>),
    /// Whether a web view's cookies and data outlast its page.
    Persistent(bool),
    /// Whether a video is playing.
    Playing(bool),
    /// Where a place stands on a map.
    Coordinate(Coordinate),
    /// A drawing, as opaque bytes, and the last edit the core had seen when
    /// it wrote it.
    ///
    /// The renderer owns the canvas while a stroke is under way: it drops a
    /// write whose `revision` is older than its own.
    Drawing {
        /// The new drawing.
        value: Vec<u8>,
        /// The revision of the last [`Drawn`](crate::Event::Drawn) the core had
        /// received; `0` before any.
        revision: u64,
    },
    /// What an [`Ask`](crate::Kind::Ask) asks the system to show.
    Request(Request),
    /// Which custom component this is: the name in its contract.
    Component(String),
    /// What a custom component shows, in the shape its contract gives.
    Data(Value),
}

/// Where a picture comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The app's own resources, by name.
    Asset(String),
    /// The network, by address.
    Url(String),
}

/// What a slider goes between, and by how much if not freely.
///
/// The range is finite, not empty and not reversed, and its step, if any, is
/// positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    min: f64,
    max: f64,
    step: Option<f64>,
}

impl Range {
    /// The range from `min` to `max`, stepping by `step` when allowed, or
    /// `None` if it is empty, reversed, or has no usable step.
    pub fn new(min: f64, max: f64, step: Option<f64>) -> Option<Self> {
        (min.is_finite()
            && max.is_finite()
            && min < max
            && step.is_none_or(|step| step.is_finite() && step > 0.0))
        .then_some(Self { min, max, step })
    }

    /// The lowest value.
    pub const fn min(self) -> f64 {
        self.min
    }

    /// The highest value.
    pub const fn max(self) -> f64 {
        self.max
    }

    /// The distance between two values, if they are not all allowed.
    pub const fn step(self) -> Option<f64> {
        self.step
    }
}

/// The part of a range that was chosen.
///
/// Both ends are finite and the span is not reversed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    from: f64,
    to: f64,
}

impl Span {
    /// The span from `from` to `to`, or `None` if it is reversed or not
    /// finite.
    pub fn new(from: f64, to: f64) -> Option<Self> {
        (from.is_finite() && to.is_finite() && from <= to).then_some(Self { from, to })
    }

    /// Where it starts.
    pub const fn from(self) -> f64 {
        self.from
    }

    /// Where it ends.
    pub const fn to(self) -> f64 {
        self.to
    }
}

impl PropKey {
    /// Whether the core ever clears this property.
    pub const fn clearable(self) -> bool {
        match self {
            Self::Detail
            | Self::Symbol
            | Self::Opens
            | Self::Selected
            | Self::Amount
            | Self::Source
            | Self::Badge
            | Self::Span => true,
            Self::Title
            | Self::Role
            | Self::Enabled
            | Self::Purpose
            | Self::Text
            | Self::On
            | Self::Options
            | Self::Moment
            | Self::Range
            | Self::Refreshing
            | Self::Tip
            | Self::Period
            | Self::Marked
            | Self::Color
            | Self::Font
            | Self::Chosen
            | Self::Tokens
            | Self::Address
            | Self::Hosts
            | Self::Persistent
            | Self::Playing
            | Self::Coordinate
            | Self::Drawing
            | Self::Request
            | Self::Component
            | Self::Data => false,
        }
    }
}

impl Prop {
    /// Which property this is.
    pub const fn key(&self) -> PropKey {
        match self {
            Self::Title(_) => PropKey::Title,
            Self::Detail(_) => PropKey::Detail,
            Self::Symbol(_) => PropKey::Symbol,
            Self::Role(_) => PropKey::Role,
            Self::Enabled(_) => PropKey::Enabled,
            Self::Opens(_) => PropKey::Opens,
            Self::Purpose(_) => PropKey::Purpose,
            Self::Text { .. } => PropKey::Text,
            Self::On(_) => PropKey::On,
            Self::Options(_) => PropKey::Options,
            Self::Selected(_) => PropKey::Selected,
            Self::Moment(_) => PropKey::Moment,
            Self::Range(_) => PropKey::Range,
            Self::Amount(_) => PropKey::Amount,
            Self::Source(_) => PropKey::Source,
            Self::Badge(_) => PropKey::Badge,
            Self::Refreshing(_) => PropKey::Refreshing,
            Self::Tip(_) => PropKey::Tip,
            Self::Span(_) => PropKey::Span,
            Self::Period { .. } => PropKey::Period,
            Self::Marked(_) => PropKey::Marked,
            Self::Color(_) => PropKey::Color,
            Self::Font(_) => PropKey::Font,
            Self::Chosen(_) => PropKey::Chosen,
            Self::Tokens(_) => PropKey::Tokens,
            Self::Address(_) => PropKey::Address,
            Self::Hosts(_) => PropKey::Hosts,
            Self::Persistent(_) => PropKey::Persistent,
            Self::Playing(_) => PropKey::Playing,
            Self::Coordinate(_) => PropKey::Coordinate,
            Self::Drawing { .. } => PropKey::Drawing,
            Self::Request(_) => PropKey::Request,
            Self::Component(_) => PropKey::Component,
            Self::Data(_) => PropKey::Data,
        }
    }
}
