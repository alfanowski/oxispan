//! Declarative [`Kept`](crate::__kept::Kept) for an app's own structs and enums.
//!
//! The type and its saved-bytes codec are written together, without a proc
//! macro. No derive is added to the type.

/// Implements [`Kept`](crate::__kept::Kept) for a struct or enum.
///
/// ```
/// ferrux::kept! { #[derive(Clone, PartialEq)] pub struct Note { pub id: u32, pub name: String } }
/// ferrux::kept! { #[derive(Clone, Copy, PartialEq)] pub struct Meters(pub u32); }
/// ferrux::kept! { #[derive(Clone, PartialEq)] pub enum Mode { Off, Named { label: String }, Pair(u32, String) } }
/// ```
#[macro_export]
#[rustfmt::skip]
macro_rules! kept {
    ($(#[$m:meta])* $v:vis struct $n:ident { $($(#[$fm:meta])* $fv:vis $f:ident: $t:ty),* $(,)? }) => {
        $(#[$m])* $v struct $n { $($(#[$fm])* $fv $f: $t,)* }
        impl $crate::__kept::Kept for $n {
            fn write(&self, out: &mut $crate::__kept::Out<'_>) { $( <$t as $crate::__kept::Kept>::write(&self.$f, out); )* }
            fn read(input: &mut $crate::__kept::Input<'_>) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self { $($f: <$t as $crate::__kept::Kept>::read(input)?,)* }) }
            fn shape(shape: &mut $crate::__kept::Shape) { shape.user(::core::stringify!($n), |shape| { $( shape.field(::core::stringify!($f)); <$t as $crate::__kept::Kept>::shape(shape); )* }); }
        }
    };
    ($(#[$m:meta])* $v:vis struct $n:ident($fv:vis $t:ty $(,)?);) => {
        $(#[$m])* $v struct $n($fv $t);
        impl $crate::__kept::Kept for $n {
            fn write(&self, out: &mut $crate::__kept::Out<'_>) { <$t as $crate::__kept::Kept>::write(&self.0, out); }
            fn read(input: &mut $crate::__kept::Input<'_>) -> ::core::option::Option<Self> { ::core::option::Option::Some(Self(<$t as $crate::__kept::Kept>::read(input)?)) }
            fn shape(shape: &mut $crate::__kept::Shape) { shape.user(::core::stringify!($n), |shape| { <$t as $crate::__kept::Kept>::shape(shape); }); }
        }
    };
    ($(#[$m:meta])* $v:vis enum $n:ident { $($body:tt)* }) => {
        $crate::__kept_enum! { [$v $n [$($m)*] out input shape] [] [] [] [] { $($body)* , } }
    };
}

/// One accumulator over an enum's variants: declaration, write, read and shape.
#[doc(hidden)]
#[macro_export]
#[rustfmt::skip]
macro_rules! __kept_enum {
    ([$v:vis $n:ident [$($m:meta)*] $o:ident $i:ident $s:ident] [$($d:tt)*] [$($w:tt)*] [$($r:tt)*] [$($q:tt)*] {}) => {
        $(#[$m])* $v enum $n { $($d)* }
        impl $crate::__kept::Kept for $n {
            fn write(&self, $o: &mut $crate::__kept::Out<'_>) { match self { $($w)* } }
            fn read($i: &mut $crate::__kept::Input<'_>) -> ::core::option::Option<Self> {
                let tag = $crate::__kept::read_str($i)?;
                match tag { $($r)* _ => ::core::option::Option::None }
            }
            fn shape($s: &mut $crate::__kept::Shape) { $s.user(::core::stringify!($n), |$s| { $($q)* }); }
        }
    };
    ([$v:vis $n:ident [$($m:meta)*] $o:ident $i:ident $s:ident] [$($d:tt)*] [$($w:tt)*] [$($r:tt)*] [$($q:tt)*] { , $($rest:tt)* }) => {
        $crate::__kept_enum!([$v $n [$($m)*] $o $i $s] [$($d)*] [$($w)*] [$($r)*] [$($q)*] { $($rest)* });
    };
    ([$v:vis $n:ident [$($m:meta)*] $o:ident $i:ident $s:ident] [$($d:tt)*] [$($w:tt)*] [$($r:tt)*] [$($q:tt)*] { $(#[$vm:meta])* $var:ident , $($rest:tt)* }) => {
        $crate::__kept_enum!([$v $n [$($m)*] $o $i $s]
            [$($d)* $(#[$vm])* $var,]
            [$($w)* Self::$var => { $crate::__kept::write_str($o, ::core::stringify!($var)); },]
            [$($r)* ::core::stringify!($var) => ::core::option::Option::Some(Self::$var),]
            [$($q)* $s.variant(::core::stringify!($var));]
            { $($rest)* });
    };
    ([$v:vis $n:ident [$($m:meta)*] $o:ident $i:ident $s:ident] [$($d:tt)*] [$($w:tt)*] [$($r:tt)*] [$($q:tt)*] { $(#[$vm:meta])* $var:ident { $($(#[$fm:meta])* $f:ident: $t:ty),* $(,)? } , $($rest:tt)* }) => {
        $crate::__kept_enum!([$v $n [$($m)*] $o $i $s]
            [$($d)* $(#[$vm])* $var { $($(#[$fm])* $f: $t),* },]
            [$($w)* Self::$var { $($f),* } => {
                $crate::__kept::write_str($o, ::core::stringify!($var));
                $(<$t as $crate::__kept::Kept>::write($f, $o);)*
            },]
            [$($r)* ::core::stringify!($var) => ::core::option::Option::Some(Self::$var { $($f: <$t as $crate::__kept::Kept>::read($i)?),* }),]
            [$($q)* $s.variant(::core::stringify!($var)); $( $s.field(::core::stringify!($f)); <$t as $crate::__kept::Kept>::shape($s);)*]
            { $($rest)* });
    };
    ([$v:vis $n:ident [$($m:meta)*] $o:ident $i:ident $s:ident] [$($d:tt)*] [$($w:tt)*] [$($r:tt)*] [$($q:tt)*] { $(#[$vm:meta])* $var:ident ( $($(#[$fm:meta])* $t:ty),* $(,)? ) , $($rest:tt)* }) => {
        $crate::__kept_binds!([$v $n [$($m)*] $o $i $s] { $($rest)* }
            [$($d)* $(#[$vm])* $var ( $($(#[$fm])* $t),* ),]
            [$($w)*]
            [$($r)* ::core::stringify!($var) => ::core::option::Option::Some(Self::$var( $(<$t as $crate::__kept::Kept>::read($i)?),* )),]
            [$($q)* $s.variant(::core::stringify!($var)); $(<$t as $crate::__kept::Kept>::shape($s);)*]
            $var [a b c d e f g h i j k l] [] [$($t),*]);
    };
}

/// Pairs a tuple variant's fields with pattern bindings for its write arm.
#[doc(hidden)]
#[macro_export]
#[rustfmt::skip]
macro_rules! __kept_binds {
    ([$v:vis $n:ident [$($m:meta)*] $o:ident $i:ident $s:ident] { $($rest:tt)* } [$($d:tt)*] [$($w:tt)*] [$($r:tt)*] [$($q:tt)*] $var:ident [$b:ident $($pool:ident)*] [$($pat:ident,)*] [$t:ty $(, $more:ty)*]) => {
        $crate::__kept_binds!([$v $n [$($m)*] $o $i $s] { $($rest)* } [$($d)*] [$($w)*] [$($r)*] [$($q)*]
            $var [$($pool)*] [$($pat,)* $b,] [$($more),*]);
    };
    ([$v:vis $n:ident [$($m:meta)*] $o:ident $i:ident $s:ident] { $($rest:tt)* } [$($d:tt)*] [$($w:tt)*] [$($r:tt)*] [$($q:tt)*] $var:ident [$($pool:ident)*] [$($pat:ident,)*] []) => {
        $crate::__kept_enum!([$v $n [$($m)*] $o $i $s]
            [$($d)*]
            [$($w)* Self::$var($($pat),*) => { $crate::__kept::write_str($o, ::core::stringify!($var)); $($crate::__kept::Kept::write($pat, $o);)* },]
            [$($r)*] [$($q)*] { $($rest)* });
    };
}
