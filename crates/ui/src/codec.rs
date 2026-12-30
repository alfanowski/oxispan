//! The shapes and values that `kept!` writes and reads.

use std::any::TypeId;

use ferrux_protocol::{Color, Coordinate, Date, DateTime, Moment, Time};

use crate::fingerprint::Hash;

pub(crate) const MAX_DEPTH: usize = 128;

/// Describes a value's shape, so a changed layout is detected.
#[doc(hidden)]
pub struct Shape {
    hash: Hash,
    open: Vec<TypeId>,
}

impl Shape {
    /// An empty description.
    pub fn new() -> Self {
        Self {
            hash: Hash::NEW,
            open: Vec::new(),
        }
    }

    /// The hash of everything described.
    pub fn hash(self) -> u64 {
        self.hash.finish()
    }

    fn token(&mut self, tag: u8, text: &'static str) {
        self.hash = self.hash.byte(tag).name(text);
    }

    /// Describes a user-defined type; a type containing itself ends with how
    /// many levels up the open type it repeats.
    pub fn user<T: 'static>(&mut self, name: &'static str, body: impl FnOnce(&mut Self)) {
        let id = TypeId::of::<T>();
        if let Some(index) = self.open.iter().rposition(|open| *open == id) {
            let up = self.open.len() - index;
            self.hash = self.hash.byte(3).bytes(&(up as u64).to_le_bytes());
            return;
        }
        self.token(1, name);
        self.open.push(id);
        body(self);
        self.open.pop();
        self.token(2, "");
    }

    /// Describes one named struct field or variant field.
    pub fn field(&mut self, name: &'static str) {
        self.token(4, name);
    }

    /// Describes one enum variant.
    pub fn variant(&mut self, name: &'static str) {
        self.token(5, name);
    }

    fn leaf(&mut self, name: &'static str) {
        self.token(6, name);
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a value was not written whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The value nests deeper than [`MAX_DEPTH`].
    Deep,
    /// The value would take the message over its size limit.
    Big,
}

/// Writes a value into the output while counting nesting and staying within a limit.
///
/// Once the limit is reached, nothing more is appended, but the bytes the value
/// would still have taken are counted, so a debug build can name the total.
#[doc(hidden)]
pub struct Out<'a> {
    bytes: &'a mut Vec<u8>,
    depth: usize,
    limit: usize,
    failure: Option<Failure>,
    beyond: usize,
}

impl<'a> Out<'a> {
    pub(crate) fn new(bytes: &'a mut Vec<u8>, limit: usize) -> Self {
        Self {
            bytes,
            depth: 0,
            limit,
            failure: None,
            beyond: 0,
        }
    }

    pub(crate) fn failure(&self) -> Option<Failure> {
        self.failure
    }

    pub(crate) fn len(&self) -> usize {
        self.bytes.len()
    }

    /// The length the output would have if the limit were not there.
    pub(crate) fn projected_len(&self) -> usize {
        self.bytes.len() + self.beyond
    }

    pub(crate) fn write_len(&mut self, length: usize) {
        let mut buffer = [0_u8; 10];
        self.extend(encode_len(length, &mut buffer));
    }

    fn push(&mut self, byte: u8) {
        match self.failure {
            Some(Failure::Deep) => {}
            Some(Failure::Big) => self.beyond += 1,
            None => {
                if self.bytes.len() < self.limit {
                    self.bytes.push(byte);
                } else {
                    self.failure = Some(Failure::Big);
                    self.beyond += 1;
                }
            }
        }
    }

    pub(crate) fn extend(&mut self, bytes: &[u8]) {
        match self.failure {
            Some(Failure::Deep) => {}
            Some(Failure::Big) => self.beyond += bytes.len(),
            None => {
                if bytes.len() <= self.limit.saturating_sub(self.bytes.len()) {
                    self.bytes.extend_from_slice(bytes);
                } else {
                    self.failure = Some(Failure::Big);
                    self.beyond += bytes.len();
                }
            }
        }
    }

    fn nested(&mut self, write: impl FnOnce(&mut Self)) {
        if self.failure == Some(Failure::Deep) {
            return;
        }
        if self.depth == MAX_DEPTH {
            if self.failure.is_none() {
                self.failure = Some(Failure::Deep);
            }
            return;
        }
        self.depth += 1;
        write(self);
        self.depth -= 1;
    }
}

/// The cursor a value is read from.
#[doc(hidden)]
pub struct Input<'a> {
    bytes: &'a [u8],
    at: usize,
    depth: usize,
}

impl<'a> Input<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            depth: 0,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.at == self.bytes.len()
    }

    pub(crate) fn read_u8(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    pub(crate) fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let bytes = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    fn read_len(&mut self) -> Option<usize> {
        let mut result = 0_u64;
        let mut shift = 0_u32;
        loop {
            let byte = self.read_u8()?;
            let bits = u64::from(byte & 0x7f);
            if shift == 63 && bits > 1 {
                return None;
            }
            result |= bits << shift;
            if byte & 0x80 == 0 {
                return usize::try_from(result).ok();
            }
            if shift == 63 {
                return None;
            }
            shift += 7;
        }
    }

    pub(crate) fn bytes(&mut self) -> Option<&'a [u8]> {
        let length = self.read_len()?;
        self.take(length)
    }

    fn nested<R>(&mut self, read: impl FnOnce(&mut Self) -> Option<R>) -> Option<R> {
        if self.depth == MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let result = read(self);
        self.depth -= 1;
        result
    }
}

/// Reads an enum variant tag borrowed from the input.
#[doc(hidden)]
pub fn read_str<'a>(input: &mut Input<'a>) -> Option<&'a str> {
    input
        .bytes()
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
}

/// Writes a length-prefixed string.
#[doc(hidden)]
pub fn write_str(out: &mut Out<'_>, text: &str) {
    out.write_len(text.len());
    out.extend(text.as_bytes());
}

fn encode_len(mut length: usize, buffer: &mut [u8; 10]) -> &[u8] {
    let mut at = 0;
    loop {
        let byte = length.to_le_bytes()[0] & 0x7f;
        length >>= 7;
        if length == 0 {
            buffer[at] = byte;
            return &buffer[..=at];
        }
        buffer[at] = byte | 0x80;
        at += 1;
    }
}

/// A value that can be written to saved bytes and read back.
#[doc(hidden)]
pub trait Kept: Sized + 'static {
    /// Writes the value at the end of `out`.
    fn write(&self, out: &mut Out<'_>);

    /// Reads a value, or `None` if the bytes do not encode one.
    fn read(input: &mut Input<'_>) -> Option<Self>;

    /// Describes this type's shape.
    fn shape(shape: &mut Shape);
}

macro_rules! integers {
    ($($type:ty),+ $(,)?) => {$(
        impl Kept for $type {
            fn write(&self, out: &mut Out<'_>) {
                out.extend(&self.to_le_bytes());
            }

            fn read(input: &mut Input<'_>) -> Option<Self> {
                let mut buffer = [0_u8; size_of::<$type>()];
                buffer.copy_from_slice(input.take(size_of::<$type>())?);
                Some(<$type>::from_le_bytes(buffer))
            }

            fn shape(shape: &mut Shape) {
                shape.leaf(::core::stringify!($type));
            }
        }
    )+};
}

integers!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

macro_rules! leaf {
    ($type:ty, $leaf:literal, |$this:ident, $out:ident| $write:expr, |$input:ident| $read:expr) => {
        impl Kept for $type {
            fn write(&self, out: &mut Out<'_>) {
                let $this = self;
                let $out = out;
                $write
            }

            fn read(input: &mut Input<'_>) -> Option<Self> {
                let $input = input;
                $read
            }

            fn shape(shape: &mut Shape) {
                shape.leaf($leaf);
            }
        }
    };
}

leaf!(
    usize,
    "usize",
    |value, out| out.extend(&u64::try_from(*value).unwrap_or(u64::MAX).to_le_bytes()),
    |input| usize::try_from(<u64 as Kept>::read(input)?).ok()
);
leaf!(
    isize,
    "isize",
    |value, out| out.extend(&(*value as i64).to_le_bytes()),
    |input| isize::try_from(<i64 as Kept>::read(input)?).ok()
);
leaf!(
    bool,
    "bool",
    |value, out| out.push(u8::from(*value)),
    |input| match input.read_u8()? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
);
leaf!(
    f64,
    "f64",
    |value, out| <u64 as Kept>::write(&value.to_bits(), out),
    |input| <u64 as Kept>::read(input).map(f64::from_bits)
);
leaf!(
    String,
    "String",
    |value, out| write_str(out, value),
    |input| read_str(input).map(str::to_owned)
);
leaf!((), "()", |_this, _out| {}, |_input| Some(()));

impl<T: Kept> Kept for Option<T> {
    fn write(&self, out: &mut Out<'_>) {
        match self {
            None => out.push(0),
            Some(value) => {
                out.push(1);
                out.nested(|out| value.write(out));
            }
        }
    }

    fn read(input: &mut Input<'_>) -> Option<Self> {
        match input.read_u8()? {
            0 => Some(None),
            1 => input.nested(|input| T::read(input)).map(Some),
            _ => None,
        }
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("Option");
        T::shape(shape);
    }
}

impl<T: Kept> Kept for Vec<T> {
    fn write(&self, out: &mut Out<'_>) {
        out.nested(|out| {
            out.write_len(self.len());
            for value in self {
                value.write(out);
            }
        });
    }

    fn read(input: &mut Input<'_>) -> Option<Self> {
        input.nested(|input| {
            let length = input.read_len()?;
            let mut values = Vec::new();
            for _ in 0..length {
                values.push(T::read(input)?);
            }
            Some(values)
        })
    }

    fn shape(shape: &mut Shape) {
        shape.leaf("Vec");
        T::shape(shape);
    }
}

macro_rules! tuple {
    ($arity:literal; $($name:ident : $index:tt),+) => {
        impl<$($name: Kept),+> Kept for ($($name,)+) {
            fn write(&self, out: &mut Out<'_>) {
                out.nested(|out| { $( self.$index.write(out); )+ });
            }

            fn read(input: &mut Input<'_>) -> Option<Self> {
                input.nested(|input| Some(($(<$name as Kept>::read(input)?,)+)))
            }

            fn shape(shape: &mut Shape) {
                shape.leaf(::core::concat!("tuple", $arity));
                $( <$name as Kept>::shape(shape); )+
            }
        }
    };
}

tuple!(1; A:0);
tuple!(2; A:0, B:1);
tuple!(3; A:0, B:1, C:2);
tuple!(4; A:0, B:1, C:2, D:3);

macro_rules! from_fields {
    ($type:ty, $name:literal, ($($field:literal : $fty:ty),+), |$this:ident| $fields:expr, |$values:pat_param| $read:expr) => {
        impl Kept for $type {
            fn write(&self, out: &mut Out<'_>) {
                let $this = self;
                <($($fty,)+) as Kept>::write(&$fields, out);
            }

            fn read(input: &mut Input<'_>) -> Option<Self> {
                let $values = <($($fty,)+) as Kept>::read(input)?;
                $read
            }

            fn shape(shape: &mut Shape) {
                shape.user::<$type>($name, |shape| {
                    $( shape.field($field); <$fty as Kept>::shape(shape); )+
                });
            }
        }
    };
}

from_fields!(
    Date,
    "Date",
    ("year": u16, "month": u8, "day": u8),
    |date| (date.year(), date.month(), date.day()),
    |(year, month, day)| Self::new(year, month, day)
);
from_fields!(
    Time,
    "Time",
    ("hour": u8, "minute": u8),
    |time| (time.hour(), time.minute()),
    |(hour, minute)| Self::new(hour, minute)
);
from_fields!(
    DateTime,
    "DateTime",
    ("date": Date, "time": Time),
    |dt| (dt.date(), dt.time()),
    |(date, time)| Some(Self::new(date, time))
);
from_fields!(
    Color,
    "Color",
    ("red": u8, "green": u8, "blue": u8),
    |c| (c.red, c.green, c.blue),
    |(red, green, blue)| Some(Self { red, green, blue })
);
from_fields!(
    Coordinate,
    "Coordinate",
    ("latitude": f64, "longitude": f64),
    |c| (c.latitude(), c.longitude()),
    |(latitude, longitude)| Self::new(latitude, longitude)
);

impl Kept for Moment {
    fn write(&self, out: &mut Out<'_>) {
        match self {
            Self::Date(date) => {
                out.push(0);
                date.write(out);
            }
            Self::Time(time) => {
                out.push(1);
                time.write(out);
            }
        }
    }

    fn read(input: &mut Input<'_>) -> Option<Self> {
        Some(match input.read_u8()? {
            0 => Self::Date(Date::read(input)?),
            1 => Self::Time(Time::read(input)?),
            _ => return None,
        })
    }

    fn shape(shape: &mut Shape) {
        shape.user::<Self>("Moment", |shape| {
            shape.variant("Date");
            Date::shape(shape);
            shape.variant("Time");
            Time::shape(shape);
        });
    }
}
