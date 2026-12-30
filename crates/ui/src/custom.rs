//! Components of the app's own: Rust thinks, native draws.
//!
//! `oxispan_ffi::component!` declares one. What it declares is described here
//! as plain data, from which the Swift protocol and the Kotlin interface are
//! written.

pub use oxispan_protocol::Value;

/// A component drawn by native code of its own. The type is what it shows.
///
/// Do not implement it by hand: `oxispan_ffi::component!` does, and makes sure
/// that both systems draw it.
pub trait Component: Datum + Clone + PartialEq + 'static {
    /// What it reports.
    type Event: Report;

    /// What Rust, Swift and Kotlin agree on.
    const CONTRACT: Contract;
}

/// Something that can cross to native code as part of a component's data.
pub trait Datum: Sized {
    /// What it looks like from the other side.
    const SHAPE: Shape;

    /// As it crosses.
    fn value(&self) -> Value;

    /// As it was, if `value` has this shape.
    fn read(value: Value) -> Option<Self>;

    /// Many of them, as they cross.
    fn values(items: &[Self]) -> Value {
        Value::List(items.iter().map(Self::value).collect())
    }

    /// Many of them, as they were.
    fn read_all(value: Value) -> Option<Vec<Self>> {
        match value {
            Value::List(values) => values.into_iter().map(Self::read).collect(),
            _ => None,
        }
    }
}

/// The types that are one kind of [`Value`] by themselves.
macro_rules! plain {
    ($($type:ty = $kind:ident),+) => {$(
        impl Datum for $type {
            const SHAPE: Shape = Shape::$kind;

            fn value(&self) -> Value {
                Value::$kind(self.clone())
            }

            fn read(value: Value) -> Option<Self> {
                match value {
                    Value::$kind(plain) => Some(plain),
                    _ => None,
                }
            }
        }
    )+};
}

plain!(bool = Flag, String = Text);

/// Always finite: anything else has no place on a screen, and a renderer
/// refuses it.
///
/// # Panics
///
/// Crossing panics with a number that is not finite.
impl Datum for f64 {
    const SHAPE: Shape = Shape::Number;

    fn value(&self) -> Value {
        Value::Number(finite(*self))
    }

    fn read(value: Value) -> Option<Self> {
        match value {
            Value::Number(number) => Some(number),
            _ => None,
        }
    }

    fn values(items: &[Self]) -> Value {
        Value::Numbers(items.iter().copied().map(finite).collect())
    }

    fn read_all(value: Value) -> Option<Vec<Self>> {
        match value {
            Value::Numbers(numbers) => Some(numbers),
            _ => None,
        }
    }
}

fn finite(number: f64) -> f64 {
    assert!(number.is_finite(), "a component shows finite numbers");
    number
}

impl Datum for u32 {
    const SHAPE: Shape = Shape::Index;

    fn value(&self) -> Value {
        Value::Number(f64::from(*self))
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::float_cmp,
        reason = "the comparison refuses whatever the cast changed"
    )]
    fn read(value: Value) -> Option<Self> {
        let number = f64::read(value)?;
        Some(number as Self).filter(|index| f64::from(*index) == number)
    }
}

impl<T: Datum> Datum for Vec<T> {
    const SHAPE: Shape = Shape::List(&T::SHAPE);

    fn value(&self) -> Value {
        T::values(self)
    }

    fn read(value: Value) -> Option<Self> {
        T::read_all(value)
    }
}

impl<T: Datum> Datum for Option<T> {
    const SHAPE: Shape = Shape::Optional(&T::SHAPE);

    fn value(&self) -> Value {
        Value::List(self.iter().map(T::value).collect())
    }

    fn read(value: Value) -> Option<Self> {
        match value {
            Value::List(mut values) if values.len() < 2 => match values.pop() {
                Some(value) => T::read(value).map(Some),
                None => Some(None),
            },
            _ => None,
        }
    }
}

/// What a component reports: an `enum` whose cases have named fields.
pub trait Report: Sized + 'static {
    /// The cases, in order. Each is a record of what it carries.
    const CASES: &'static [Record];

    /// The event numbered `case`, if `values` are what it carries.
    fn read(case: u8, values: Vec<Value>) -> Option<Self>;
}

/// Everything Rust, Swift and Kotlin agree on about a component.
#[derive(Clone, Copy, Debug)]
pub struct Contract {
    /// What it shows. Its name is the component's.
    pub data: Record,
    /// What it reports.
    pub events: &'static [Record],
    /// How it is read aloud.
    pub spoken: Spoken,
    /// What there is to say about each thing read aloud.
    pub spoken_doc: &'static str,
    /// What its geometry gives back, when that is more than a number.
    pub places: &'static [Record],
    /// The mathematics that native code may ask for, on every frame if needed.
    pub geometry: &'static [Function],
    /// The Kotlin source that draws it, where its package is written.
    pub kotlin: &'static str,
}

/// How a component is read aloud.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spoken {
    /// As several things, each found by touch and each able to do something:
    /// the seats of a room.
    Parts,
    /// As one thing with many values, which a swipe up or down goes through:
    /// the points of a line.
    Values,
}

/// Some fields under one name.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    /// Its name.
    pub name: &'static str,
    /// What it is.
    pub doc: &'static str,
    /// Its fields, in the order they cross.
    pub fields: &'static [Field],
}

/// A named value.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// Its name.
    pub name: &'static str,
    /// What it means.
    pub doc: &'static str,
    /// What it holds.
    pub shape: Shape,
}

/// What a value looks like from the other side.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// `bool`.
    Flag,
    /// `f64`.
    Number,
    /// `u32`.
    Index,
    /// `String`.
    Text,
    /// `Vec`.
    List(&'static Shape),
    /// `Option`.
    Optional(&'static Shape),
    /// A [`record!`](crate::record).
    Record(Record),
}

/// A pure function that native code may call.
#[derive(Clone, Copy, Debug)]
pub struct Function {
    /// Its name.
    pub name: &'static str,
    /// What it answers.
    pub doc: &'static str,
    /// What it asks for: a name, and how it is passed.
    pub takes: &'static [(&'static str, Passed)],
    /// The type it gives back: `f64`, `u32`, or the name of a place.
    pub gives: &'static str,
}

/// How an argument is passed: plain numbers, or buffers that are the caller's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passed {
    /// `f64`.
    Number,
    /// `u32`.
    Index,
    /// `&[f64]`.
    Input,
    /// `&mut [f64]`.
    Output,
}

/// Declares a `struct` that a component can hold, or hold many of.
///
/// ```
/// oxispan::record! {
///     /// One place to sit.
///     #[derive(Debug)]
///     pub struct Seat {
///         /// What is written on it.
///         pub name: String,
///         /// Whether somebody has it.
///         pub taken: bool,
///     }
/// }
/// ```
#[macro_export]
macro_rules! record {
    (
        $(#[doc = $doc:literal])*
        $(#[derive($($derive:path),+ $(,)?)])?
        $visibility:vis struct $name:ident {
            $($(#[doc = $field_doc:literal])* $field_visibility:vis $field:ident: $type:ty),+ $(,)?
        }
    ) => {
        $(#[doc = $doc])*
        #[derive(Clone, PartialEq, $($($derive),+)?)]
        $visibility struct $name {
            $($(#[doc = $field_doc])* $field_visibility $field: $type,)+
        }

        impl $name {
            /// The record, as the other side sees it.
            const RECORD: $crate::custom::Record =
                $crate::describe!([$($doc)*] $name { $([$($field_doc)*] $field: $type,)+ });
        }

        impl $crate::custom::Datum for $name {
            const SHAPE: $crate::custom::Shape = $crate::custom::Shape::Record(Self::RECORD);

            fn value(&self) -> $crate::custom::Value {
                $crate::custom::Value::List(::std::vec![
                    $($crate::custom::Datum::value(&self.$field),)+
                ])
            }

            fn read(value: $crate::custom::Value) -> ::core::option::Option<Self> {
                let $crate::custom::Value::List(values) = value else {
                    return ::core::option::Option::None;
                };
                $crate::fields!(values => Self { $($field)+ })
            }
        }
    };
}

/// A [`Record`] from its documentation, name and fields.
#[doc(hidden)]
#[macro_export]
macro_rules! describe {
    ([$($doc:literal)*] $name:ident { $([$($field_doc:literal)*] $field:ident: $type:ty,)* }) => {
        $crate::custom::Record {
            name: ::core::stringify!($name),
            doc: ::core::concat!($($doc, "\n",)*),
            fields: &[$($crate::custom::Field {
                name: ::core::stringify!($field),
                doc: ::core::concat!($($field_doc, "\n",)*),
                shape: <$type as $crate::custom::Datum>::SHAPE,
            },)*],
        }
    };
}

/// Reads exactly these fields, no fewer and no more, out of `$values`.
#[doc(hidden)]
#[macro_export]
macro_rules! fields {
    ($values:expr => $($name:ident)::+ { $($field:ident)* }) => {{
        #[allow(unused_mut, reason = "there may be no fields")]
        let mut values = $values.into_iter();
        let read = $($name)::+ {
            $($field: $crate::custom::Datum::read(values.next()?)?,)*
        };
        values.next().is_none().then_some(read)
    }};
}

#[cfg(test)]
mod tests {
    use super::{Datum, Value};

    crate::record! {
        /// One place to sit.
        #[derive(Debug)]
        struct Seat {
            /// What is written on it.
            name: String,
            taken: bool,
            /// Who sits near.
            near: Vec<u32>,
            price: Option<f64>,
        }
    }

    fn seat(price: Option<f64>) -> Seat {
        Seat {
            name: "A1".into(),
            taken: true,
            near: vec![1, 7],
            price,
        }
    }

    #[test]
    fn a_record_survives_the_trip() {
        let seats = vec![seat(None), seat(Some(12.5))];
        assert_eq!(Vec::read(seats.value()), Some(seats));
    }

    #[test]
    fn many_numbers_cross_packed() {
        let numbers = vec![1.0, 2.0];
        assert_eq!(numbers.value(), Value::Numbers(numbers));
    }

    #[test]
    fn another_shape_is_refused() {
        let Value::List(mut fields) = seat(None).value() else {
            panic!("a record is a list");
        };
        fields.push(Value::Flag(true));
        assert_eq!(Seat::read(Value::List(fields.clone())), None);
        fields.truncate(2);
        assert_eq!(Seat::read(Value::List(fields)), None);
        assert_eq!(u32::read(Value::Number(1.5)), None);
        assert_eq!(u32::read(Value::Number(-1.0)), None);
        let two = Value::List(vec![Value::Number(1.0), Value::Number(2.0)]);
        assert_eq!(Option::<f64>::read(two), None);
    }

    #[test]
    #[should_panic(expected = "finite numbers")]
    fn a_number_that_is_none_does_not_leave() {
        let _ = vec![1.0, f64::NAN].value();
    }

    #[test]
    fn a_record_describes_itself() {
        let record = Seat::RECORD;
        assert_eq!((record.name, record.doc), ("Seat", " One place to sit.\n"));
        let names: Vec<_> = record.fields.iter().map(|field| field.name).collect();
        assert_eq!(names, ["name", "taken", "near", "price"]);
    }
}
