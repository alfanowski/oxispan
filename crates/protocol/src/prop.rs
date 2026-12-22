//! What a node says about itself.

use crate::{Color, Coordinate, Date, Moment, Purpose, Request, Role, Symbol, Value};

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
    Range {
        /// The lowest value.
        min: f64,
        /// The highest value.
        max: f64,
        /// The distance between two values, if they are not all allowed.
        step: Option<f64>,
    },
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
    Span {
        /// Where it starts.
        from: f64,
        /// Where it ends.
        to: f64,
    },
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

/// Which property a [`Prop`] sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum PropKey {
    /// [`Prop::Title`].
    Title = 0,
    /// [`Prop::Detail`].
    Detail = 1,
    /// [`Prop::Symbol`].
    Symbol = 2,
    /// [`Prop::Role`].
    Role = 3,
    /// [`Prop::Enabled`].
    Enabled = 4,
    /// [`Prop::Opens`].
    Opens = 5,
    /// [`Prop::Purpose`].
    Purpose = 6,
    /// [`Prop::Text`].
    Text = 7,
    /// [`Prop::On`].
    On = 8,
    /// [`Prop::Options`].
    Options = 9,
    /// [`Prop::Selected`].
    Selected = 10,
    /// [`Prop::Moment`].
    Moment = 11,
    /// [`Prop::Range`].
    Range = 12,
    /// [`Prop::Amount`].
    Amount = 13,
    /// [`Prop::Source`].
    Source = 14,
    /// [`Prop::Badge`].
    Badge = 15,
    /// [`Prop::Refreshing`].
    Refreshing = 16,
    /// [`Prop::Tip`].
    Tip = 17,
    /// [`Prop::Span`].
    Span = 18,
    /// [`Prop::Period`].
    Period = 19,
    /// [`Prop::Marked`].
    Marked = 20,
    /// [`Prop::Color`].
    Color = 21,
    /// [`Prop::Font`].
    Font = 22,
    /// [`Prop::Chosen`].
    Chosen = 23,
    /// [`Prop::Tokens`].
    Tokens = 40,
    /// [`Prop::Address`].
    Address = 70,
    /// [`Prop::Hosts`].
    Hosts = 71,
    /// [`Prop::Persistent`].
    Persistent = 72,
    /// [`Prop::Playing`].
    Playing = 73,
    /// [`Prop::Coordinate`].
    Coordinate = 74,
    /// [`Prop::Drawing`].
    Drawing = 75,
    /// [`Prop::Request`].
    Request = 50,
    /// [`Prop::Component`].
    Component = 90,
    /// [`Prop::Data`].
    Data = 91,
}

impl PropKey {
    /// The key's stable tag on the wire.
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// The key with this tag, if there is one.
    pub const fn from_tag(tag: u8) -> Option<Self> {
        Some(match tag {
            0 => Self::Title,
            1 => Self::Detail,
            2 => Self::Symbol,
            3 => Self::Role,
            4 => Self::Enabled,
            5 => Self::Opens,
            6 => Self::Purpose,
            7 => Self::Text,
            8 => Self::On,
            9 => Self::Options,
            10 => Self::Selected,
            11 => Self::Moment,
            12 => Self::Range,
            13 => Self::Amount,
            14 => Self::Source,
            15 => Self::Badge,
            16 => Self::Refreshing,
            17 => Self::Tip,
            18 => Self::Span,
            19 => Self::Period,
            20 => Self::Marked,
            21 => Self::Color,
            22 => Self::Font,
            23 => Self::Chosen,
            40 => Self::Tokens,
            70 => Self::Address,
            71 => Self::Hosts,
            72 => Self::Persistent,
            73 => Self::Playing,
            74 => Self::Coordinate,
            75 => Self::Drawing,
            50 => Self::Request,
            90 => Self::Component,
            91 => Self::Data,
            _ => return None,
        })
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
            Self::Range { .. } => PropKey::Range,
            Self::Amount(_) => PropKey::Amount,
            Self::Source(_) => PropKey::Source,
            Self::Badge(_) => PropKey::Badge,
            Self::Refreshing(_) => PropKey::Refreshing,
            Self::Tip(_) => PropKey::Tip,
            Self::Span { .. } => PropKey::Span,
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
