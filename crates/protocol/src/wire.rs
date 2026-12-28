//! The bytes: LEB128 integers, length-prefixed UTF-8, one-byte tags.

use std::fmt;

use crate::{
    Color, Coordinate, Date, DateTime, Moment, NodeId, Prop, PropKey, Purpose, Range, Request,
    Role, Source, Span, Symbol, Time, Value, WIRE_VERSION,
};

/// Why some bytes are not a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The message was written by another version of the format.
    Version(u8),
    /// The bytes end before the message does.
    Truncated,
    /// The message ends before the bytes do.
    TrailingBytes(usize),
    /// A tag that belongs to no known member.
    UnknownTag {
        /// The set it was looked up in.
        what: &'static str,
        /// The tag.
        tag: u8,
    },
    /// An integer larger than its type.
    Overflow,
    /// An integer written in more bytes than it needs.
    Overlong,
    /// A string that is not UTF-8.
    Text,
    /// A number that is not finite.
    Number,
    /// A day or a time that does not exist.
    Moment,
    /// A point that is not on the Earth.
    Coordinate,
    /// A value outside what its meaning allows.
    Value,
    /// Lists inside lists, deeper than any contract goes.
    Depth,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(found) => {
                write!(f, "wire version {found}, expected {WIRE_VERSION}")
            }
            Self::Truncated => f.write_str("the message is cut short"),
            Self::TrailingBytes(count) => write!(f, "{count} bytes after the message"),
            Self::UnknownTag { what, tag } => write!(f, "unknown {what} tag {tag}"),
            Self::Overflow => f.write_str("an integer is out of range"),
            Self::Overlong => f.write_str("an integer is written in more bytes than it needs"),
            Self::Text => f.write_str("a string is not UTF-8"),
            Self::Number => f.write_str("a number is not finite"),
            Self::Moment => f.write_str("there is no such day or time"),
            Self::Coordinate => f.write_str("there is no such coordinate"),
            Self::Value => f.write_str("a value is outside its meaning"),
            Self::Depth => f.write_str("a value is nested too deep"),
        }
    }
}

impl std::error::Error for DecodeError {}

pub(crate) struct Writer(Vec<u8>);

impl Writer {
    pub(crate) fn new() -> Self {
        Self(vec![WIRE_VERSION])
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.0
    }

    pub(crate) fn byte(&mut self, byte: u8) {
        self.0.push(byte);
    }

    pub(crate) fn flag(&mut self, flag: bool) {
        self.byte(u8::from(flag));
    }

    pub(crate) fn event(&mut self, tag: u8, id: NodeId) {
        self.byte(tag);
        self.id(id);
    }

    pub(crate) fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.byte(value.to_le_bytes()[0] | 0x80);
            value >>= 7;
        }
        self.byte(value.to_le_bytes()[0]);
    }

    pub(crate) fn length(&mut self, length: usize) {
        self.varint(length as u64);
    }

    pub(crate) fn id(&mut self, id: NodeId) {
        self.varint(u64::from(id.0));
    }

    pub(crate) fn text(&mut self, text: &str) {
        self.length(text.len());
        self.0.extend_from_slice(text.as_bytes());
    }

    pub(crate) fn number(&mut self, number: f64) {
        assert!(number.is_finite(), "a wire number must be finite");
        self.0.extend_from_slice(&number.to_le_bytes());
    }

    pub(crate) fn coordinate(&mut self, coordinate: Coordinate) {
        self.number(coordinate.latitude());
        self.number(coordinate.longitude());
    }

    pub(crate) fn drawing(&mut self, drawing: &[u8]) {
        self.length(drawing.len());
        self.0.extend_from_slice(drawing);
    }

    pub(crate) fn date(&mut self, date: Date) {
        self.varint(u64::from(date.year()));
        self.byte(date.month());
        self.byte(date.day());
    }

    pub(crate) fn datetime(&mut self, datetime: DateTime) {
        self.date(datetime.date());
        self.time(datetime.time());
    }

    fn time(&mut self, time: Time) {
        self.byte(time.hour());
        self.byte(time.minute());
    }

    pub(crate) fn optional_text(&mut self, text: Option<&str>) {
        self.flag(text.is_some());
        if let Some(text) = text {
            self.text(text);
        }
    }

    pub(crate) fn color(&mut self, color: Color) {
        self.0
            .extend_from_slice(&[color.red, color.green, color.blue]);
    }

    pub(crate) fn texts(&mut self, texts: &[String]) {
        self.length(texts.len());
        for text in texts {
            self.text(text);
        }
    }

    pub(crate) fn indexes(&mut self, indexes: &[u32]) {
        self.length(indexes.len());
        for index in indexes {
            self.varint(u64::from(*index));
        }
    }

    pub(crate) fn moment(&mut self, moment: Moment) {
        match moment {
            Moment::Date(date) => {
                self.byte(0);
                self.date(date);
            }
            Moment::Time(time) => {
                self.byte(1);
                self.byte(time.hour());
                self.byte(time.minute());
            }
        }
    }

    pub(crate) fn prop(&mut self, prop: &Prop) {
        self.byte(prop.key().tag());
        match prop {
            Prop::Title(text)
            | Prop::Detail(text)
            | Prop::Tip(text)
            | Prop::Font(text)
            | Prop::Address(text) => {
                self.text(text);
            }
            Prop::Symbol(symbol) => self.byte(symbol.tag()),
            Prop::Role(role) => self.byte(role.tag()),
            Prop::Purpose(purpose) => self.byte(purpose.tag()),
            Prop::Enabled(flag)
            | Prop::Opens(flag)
            | Prop::On(flag)
            | Prop::Refreshing(flag)
            | Prop::Persistent(flag)
            | Prop::Playing(flag) => {
                self.flag(*flag);
            }
            Prop::Text { value, revision } => {
                self.text(value);
                self.varint(*revision);
            }
            Prop::Options(options) => self.texts(options),
            Prop::Selected(number) | Prop::Badge(number) => self.varint(u64::from(*number)),
            Prop::Moment(moment) => self.moment(*moment),
            Prop::Range(range) => {
                self.number(range.min());
                self.number(range.max());
                self.flag(range.step().is_some());
                if let Some(step) = range.step() {
                    self.number(step);
                }
            }
            Prop::Amount(amount) => self.number(*amount),
            Prop::Source(source) => {
                let (tag, name) = match source {
                    Source::Asset(name) => (0, name),
                    Source::Url(address) => (1, address),
                };
                self.byte(tag);
                self.text(name);
            }
            Prop::Span(span) => {
                self.number(span.from());
                self.number(span.to());
            }
            Prop::Period { from, to } => {
                self.date(*from);
                self.date(*to);
            }
            Prop::Marked(days) => {
                self.length(days.len());
                for day in days {
                    self.date(*day);
                }
            }
            Prop::Color(color) => self.color(*color),
            Prop::Chosen(indexes) => self.indexes(indexes),
            Prop::Hosts(hosts) => self.texts(hosts),
            Prop::Coordinate(coordinate) => self.coordinate(*coordinate),
            Prop::Drawing { value, revision } => {
                self.drawing(value);
                self.varint(*revision);
            }
            Prop::Tokens(tokens) => self.texts(tokens),
            Prop::Request(request) => request.write(self),
            Prop::Component(name) => self.text(name),
            Prop::Data(value) => self.value(value),
        }
    }

    pub(crate) fn value(&mut self, value: &Value) {
        self.byte(value.tag());
        match value {
            Value::Flag(flag) => self.flag(*flag),
            Value::Number(number) => self.number(*number),
            Value::Text(text) => self.text(text),
            Value::Numbers(numbers) => {
                self.length(numbers.len());
                for number in numbers {
                    self.number(*number);
                }
            }
            Value::List(values) => self.values(values),
        }
    }

    pub(crate) fn values(&mut self, values: &[Value]) {
        self.length(values.len());
        for value in values {
            self.value(value);
        }
    }
}

pub(crate) struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let mut reader = Self(bytes);
        match reader.byte()? {
            WIRE_VERSION => Ok(reader),
            other => Err(DecodeError::Version(other)),
        }
    }

    pub(crate) fn finish(self) -> Result<(), DecodeError> {
        match self.0.len() {
            0 => Ok(()),
            count => Err(DecodeError::TrailingBytes(count)),
        }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], DecodeError> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or(DecodeError::Truncated)?;
        self.0 = rest;
        Ok(taken)
    }

    pub(crate) fn byte(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn tagged<T>(
        &mut self,
        what: &'static str,
        from_tag: impl Fn(u8) -> Option<T>,
    ) -> Result<T, DecodeError> {
        let tag = self.byte()?;
        from_tag(tag).ok_or(DecodeError::UnknownTag { what, tag })
    }

    pub(crate) fn flag(&mut self) -> Result<bool, DecodeError> {
        self.tagged("flag", |tag| match tag {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    pub(crate) fn varint(&mut self) -> Result<u64, DecodeError> {
        let mut value = 0_u64;
        for shift in (0..u64::BITS).step_by(7) {
            let byte = self.byte()?;
            let bits = u64::from(byte & 0x7f);
            if bits << shift >> shift != bits {
                return Err(DecodeError::Overflow);
            }
            value |= bits << shift;
            if byte & 0x80 == 0 {
                if byte == 0 && shift != 0 {
                    return Err(DecodeError::Overlong);
                }
                return Ok(value);
            }
        }
        Err(DecodeError::Overflow)
    }

    pub(crate) fn length(&mut self) -> Result<usize, DecodeError> {
        usize::try_from(self.varint()?).map_err(|_| DecodeError::Overflow)
    }

    pub(crate) fn index(&mut self) -> Result<u32, DecodeError> {
        u32::try_from(self.varint()?).map_err(|_| DecodeError::Overflow)
    }

    pub(crate) fn id(&mut self) -> Result<NodeId, DecodeError> {
        self.index().map(NodeId)
    }

    pub(crate) fn number(&mut self) -> Result<f64, DecodeError> {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(self.take(8)?);
        Some(f64::from_le_bytes(bytes))
            .filter(|number| number.is_finite())
            .ok_or(DecodeError::Number)
    }

    pub(crate) fn coordinate(&mut self) -> Result<Coordinate, DecodeError> {
        Coordinate::new(self.number()?, self.number()?).ok_or(DecodeError::Coordinate)
    }

    pub(crate) fn drawing(&mut self) -> Result<Vec<u8>, DecodeError> {
        let length = self.length()?;
        Ok(self.take(length)?.to_vec())
    }

    pub(crate) fn moment(&mut self) -> Result<Moment, DecodeError> {
        if self.flag()? {
            let time = Time::new(self.byte()?, self.byte()?);
            time.map(Moment::Time).ok_or(DecodeError::Moment)
        } else {
            self.date().map(Moment::Date)
        }
    }

    pub(crate) fn date(&mut self) -> Result<Date, DecodeError> {
        let year = u16::try_from(self.varint()?).map_err(|_| DecodeError::Overflow)?;
        Date::new(year, self.byte()?, self.byte()?).ok_or(DecodeError::Moment)
    }

    /// A first and a last day, in this order.
    pub(crate) fn period(&mut self) -> Result<(Date, Date), DecodeError> {
        let (from, to) = (self.date()?, self.date()?);
        if from > to {
            return Err(DecodeError::Value);
        }
        Ok((from, to))
    }

    pub(crate) fn datetime(&mut self) -> Result<DateTime, DecodeError> {
        let date = self.date()?;
        let time = Time::new(self.byte()?, self.byte()?).ok_or(DecodeError::Moment)?;
        Ok(DateTime::new(date, time))
    }

    pub(crate) fn optional_text(&mut self) -> Result<Option<String>, DecodeError> {
        self.flag()?.then(|| self.text()).transpose()
    }

    pub(crate) fn color(&mut self) -> Result<Color, DecodeError> {
        Ok(Color {
            red: self.byte()?,
            green: self.byte()?,
            blue: self.byte()?,
        })
    }

    /// As many as the message says, each read by `read`.
    fn several<T>(
        &mut self,
        read: impl Fn(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        let count = self.length()?;
        (0..count).map(|_| read(self)).collect()
    }

    pub(crate) fn texts(&mut self) -> Result<Vec<String>, DecodeError> {
        self.several(Self::text)
    }

    pub(crate) fn indexes(&mut self) -> Result<Vec<u32>, DecodeError> {
        self.several(Self::index)
    }

    pub(crate) fn text(&mut self) -> Result<String, DecodeError> {
        let length = self.length()?;
        std::str::from_utf8(self.take(length)?)
            .map(str::to_owned)
            .map_err(|_| DecodeError::Text)
    }

    pub(crate) fn prop(&mut self) -> Result<Prop, DecodeError> {
        Ok(match self.tagged("property", PropKey::from_tag)? {
            PropKey::Title => Prop::Title(self.text()?),
            PropKey::Detail => Prop::Detail(self.text()?),
            PropKey::Symbol => Prop::Symbol(self.tagged("symbol", Symbol::from_tag)?),
            PropKey::Role => Prop::Role(self.tagged("role", Role::from_tag)?),
            PropKey::Enabled => Prop::Enabled(self.flag()?),
            PropKey::Opens => Prop::Opens(self.flag()?),
            PropKey::Purpose => Prop::Purpose(self.tagged("purpose", Purpose::from_tag)?),
            PropKey::Text => Prop::Text {
                value: self.text()?,
                revision: self.varint()?,
            },
            PropKey::On => Prop::On(self.flag()?),
            PropKey::Options => Prop::Options(self.texts()?),
            PropKey::Selected => Prop::Selected(self.index()?),
            PropKey::Moment => Prop::Moment(self.moment()?),
            PropKey::Range => {
                let min = self.number()?;
                let max = self.number()?;
                let step = self.flag()?.then(|| self.number()).transpose()?;
                Prop::Range(Range::new(min, max, step).ok_or(DecodeError::Value)?)
            }
            PropKey::Amount => Prop::Amount(self.number()?),
            PropKey::Source => {
                let source = if self.flag()? {
                    Source::Url
                } else {
                    Source::Asset
                };
                Prop::Source(source(self.text()?))
            }
            PropKey::Badge => Prop::Badge(self.index()?),
            PropKey::Refreshing => Prop::Refreshing(self.flag()?),
            PropKey::Tip => Prop::Tip(self.text()?),
            PropKey::Span => {
                let from = self.number()?;
                let to = self.number()?;
                Prop::Span(Span::new(from, to).ok_or(DecodeError::Value)?)
            }
            PropKey::Period => {
                let (from, to) = self.period()?;
                Prop::Period { from, to }
            }
            PropKey::Marked => Prop::Marked(self.several(Self::date)?),
            PropKey::Color => Prop::Color(self.color()?),
            PropKey::Font => Prop::Font(self.text()?),
            PropKey::Chosen => Prop::Chosen(self.indexes()?),
            PropKey::Tokens => Prop::Tokens(self.texts()?),
            PropKey::Address => Prop::Address(self.text()?),
            PropKey::Hosts => Prop::Hosts(self.texts()?),
            PropKey::Persistent => Prop::Persistent(self.flag()?),
            PropKey::Playing => Prop::Playing(self.flag()?),
            PropKey::Coordinate => Prop::Coordinate(self.coordinate()?),
            PropKey::Drawing => Prop::Drawing {
                value: self.drawing()?,
                revision: self.varint()?,
            },
            PropKey::Request => Prop::Request(Request::read(self)?),
            PropKey::Component => Prop::Component(self.text()?),
            PropKey::Data => Prop::Data(self.value(0)?),
        })
    }

    pub(crate) fn values(&mut self) -> Result<Vec<Value>, DecodeError> {
        self.list(0)
    }

    fn list(&mut self, depth: u8) -> Result<Vec<Value>, DecodeError> {
        let count = self.length()?;
        (0..count).map(|_| self.value(depth)).collect()
    }

    fn value(&mut self, depth: u8) -> Result<Value, DecodeError> {
        Ok(match self.byte()? {
            Value::FLAG => Value::Flag(self.flag()?),
            Value::NUMBER => Value::Number(self.number()?),
            Value::TEXT => Value::Text(self.text()?),
            Value::NUMBERS => {
                let count = self.length()?;
                Value::Numbers(
                    (0..count)
                        .map(|_| self.number())
                        .collect::<Result<_, _>>()?,
                )
            }
            Value::LIST => {
                // The bytes choose how deep this recursion goes.
                if depth >= Value::DEEPEST {
                    return Err(DecodeError::Depth);
                }
                Value::List(self.list(depth + 1)?)
            }
            tag => return Err(DecodeError::UnknownTag { what: "value", tag }),
        })
    }
}
