//! The bytes: LEB128 integers, length-prefixed UTF-8, one-byte tags.

use std::fmt;

use crate::{NodeId, Prop, PropKey, Purpose, Role, Symbol, WIRE_VERSION};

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
    /// A string that is not UTF-8.
    Text,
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
            Self::Text => f.write_str("a string is not UTF-8"),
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

    pub(crate) fn prop(&mut self, prop: &Prop) {
        self.byte(prop.key().tag());
        match prop {
            Prop::Title(text) | Prop::Detail(text) => self.text(text),
            Prop::Symbol(symbol) => self.byte(symbol.tag()),
            Prop::Role(role) => self.byte(role.tag()),
            Prop::Purpose(purpose) => self.byte(purpose.tag()),
            Prop::Enabled(flag) | Prop::Opens(flag) | Prop::On(flag) => self.flag(*flag),
            Prop::Text { value, revision } => {
                self.text(value);
                self.varint(*revision);
            }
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
                return Ok(value);
            }
        }
        Err(DecodeError::Overflow)
    }

    pub(crate) fn length(&mut self) -> Result<usize, DecodeError> {
        usize::try_from(self.varint()?).map_err(|_| DecodeError::Overflow)
    }

    pub(crate) fn id(&mut self) -> Result<NodeId, DecodeError> {
        u32::try_from(self.varint()?)
            .map(NodeId)
            .map_err(|_| DecodeError::Overflow)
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
        })
    }
}
