//! What crosses for a component the vocabulary does not know.

use std::fmt;

/// A value of a custom component's contract.
///
/// It says what it is, so that a renderer can read it, and a test print it,
/// without knowing the contract.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// Yes or no.
    Flag(bool),
    /// A number, always finite.
    Number(f64),
    /// Words.
    Text(String),
    /// Many numbers, packed: the points of a line.
    Numbers(Vec<f64>),
    /// Several values: a list, the fields of a record in order, or an optional
    /// value, as a list of none or one.
    List(Vec<Value>),
}

impl Value {
    /// How many lists can be inside one another.
    pub const DEEPEST: u8 = 16;

    pub(crate) const FLAG: u8 = 0;
    pub(crate) const NUMBER: u8 = 1;
    pub(crate) const TEXT: u8 = 2;
    pub(crate) const NUMBERS: u8 = 3;
    pub(crate) const LIST: u8 = 4;

    pub(crate) const fn tag(&self) -> u8 {
        match self {
            Self::Flag(_) => Self::FLAG,
            Self::Number(_) => Self::NUMBER,
            Self::Text(_) => Self::TEXT,
            Self::Numbers(_) => Self::NUMBERS,
            Self::List(_) => Self::LIST,
        }
    }
}

/// How many items of a list are worth printing.
const SHOWN: usize = 8;

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn all<T>(
            f: &mut fmt::Formatter<'_>,
            items: &[T],
            show: impl Fn(&T, &mut fmt::Formatter<'_>) -> fmt::Result,
        ) -> fmt::Result {
            f.write_str("[")?;
            for (index, item) in items.iter().take(SHOWN).enumerate() {
                if index > 0 {
                    f.write_str(", ")?;
                }
                show(item, f)?;
            }
            if items.len() > SHOWN {
                write!(f, ", … {} in all", items.len())?;
            }
            f.write_str("]")
        }
        match self {
            Self::Flag(flag) => f.write_str(if *flag { "yes" } else { "no" }),
            Self::Number(number) => write!(f, "{number}"),
            Self::Text(text) => write!(f, "{text:?}"),
            Self::Numbers(numbers) => all(f, numbers, fmt::Display::fmt),
            Self::List(values) => all(f, values, fmt::Display::fmt),
        }
    }
}
