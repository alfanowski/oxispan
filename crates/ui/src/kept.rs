//! Declarative [`Kept`](ferrux_core::Kept) for an app's own structs and enums.
//!
//! A plain `struct` with named fields and a plain `enum` whose variants are
//! unit or carry fields are declared once with `kept!`; the type and its
//! saved-bytes codec are written together, without a proc macro.

/// Implements [`Kept`](ferrux_core::Kept) for a struct or enum, declaring it
/// as ordinary Rust does.
///
/// ```
/// ferrux::kept! {
///     /// A note.
///     pub struct Note {
///         pub id: u32,
///         pub name: String,
///     }
/// }
///
/// ferrux::kept! {
///     pub enum Mode {
///         Off,
///         On,
///         Named { label: String },
///         Pair(u32, String),
///     }
/// }
/// ```
#[macro_export]
macro_rules! kept {
    (
        $(#[$meta:meta])*
        $visibility:vis struct $name:ident {
            $($(#[$field_meta:meta])* $field_visibility:vis $field:ident: $type:ty),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq)]
        $visibility struct $name {
            $($(#[$field_meta])* $field_visibility $field: $type,)*
        }

        impl $crate::Kept for $name {
            fn write(&self, out: &mut ::std::vec::Vec<u8>) {
                $( $crate::Kept::write(&self.$field, out); )*
            }

            fn read(
                input: &mut $crate::CodecInput<'_>,
            ) -> ::core::option::Option<Self> {
                ::core::option::Option::Some(Self {
                    $($field: <$type as $crate::Kept>::read(input)?,)*
                })
            }

            fn shape(shape: &mut $crate::Shape) {
                shape.user(::core::any::type_name::<Self>(), |shape| {
                    $( shape.field(::core::stringify!($field));
                       <$type as $crate::Kept>::shape(shape); )*
                });
            }
        }
    };
    (
        $(#[$meta:meta])*
        $visibility:vis enum $name:ident {
            $($variants:tt)*
        }
    ) => {
        $crate::kept!(
            @variants
            []
            []
            [$(#[$meta])*]
            $visibility
            $name
            { $($variants)* , }
        );
    };
    (
        @variants
        [$($declaration:tt)*]
        [$($descriptor:tt)*]
        [$($meta:tt)*]
        $visibility:vis
        $name:ident
        { }
    ) => {
        $($meta)*
        #[derive(Clone, PartialEq)]
        $visibility enum $name {
            $($declaration)*
        }

        impl $crate::Kept for $name {
            fn write(&self, out: &mut ::std::vec::Vec<u8>) {
                $crate::__kept_write!(self, out, $name; $($descriptor)*);
            }

            fn read(
                input: &mut $crate::CodecInput<'_>,
            ) -> ::core::option::Option<Self> {
                let tag = $crate::CodecInput::read_str(input)?;
                $crate::__kept_read!(input, tag, $name; $($descriptor)*)
            }

            fn shape(shape: &mut $crate::Shape) {
                shape.user(::core::any::type_name::<Self>(), |shape| {
                    $crate::__kept_shape!(shape; $($descriptor)*);
                });
            }
        }
    };
    (
        @variants
        [$($declaration:tt)*]
        [$($descriptor:tt)*]
        [$($meta:tt)*]
        $visibility:vis
        $name:ident
        { , $($rest:tt)* }
    ) => {
        $crate::kept!(
            @variants
            [$($declaration)*]
            [$($descriptor)*]
            [$($meta)*]
            $visibility
            $name
            { $($rest)* }
        );
    };
    (
        @variants
        [$($declaration:tt)*]
        [$($descriptor:tt)*]
        [$($meta:tt)*]
        $visibility:vis
        $name:ident
        { $(#[$variant_meta:meta])* $variant:ident, $($rest:tt)* }
    ) => {
        $crate::kept!(
            @variants
            [$($declaration)* $(#[$variant_meta])* $variant,]
            [$($descriptor)* [$variant]]
            [$($meta)*]
            $visibility
            $name
            { $($rest)* }
        );
    };
    (
        @variants
        [$($declaration:tt)*]
        [$($descriptor:tt)*]
        [$($meta:tt)*]
        $visibility:vis
        $name:ident
        {
            $(#[$variant_meta:meta])* $variant:ident
            ($($(#[$field_meta:meta])* $type:ty),* $(,)?),
            $($rest:tt)*
        }
    ) => {
        $crate::kept!(
            @variants
            [$($declaration)* $(#[$variant_meta])* $variant($($(#[$field_meta])* $type),*),]
            [$($descriptor)* [$variant ($($type),*)]]
            [$($meta)*]
            $visibility
            $name
            { $($rest)* }
        );
    };
    (
        @variants
        [$($declaration:tt)*]
        [$($descriptor:tt)*]
        [$($meta:tt)*]
        $visibility:vis
        $name:ident
        {
            $(#[$variant_meta:meta])* $variant:ident
            {
                $($(#[$field_meta:meta])* $field:ident: $type:ty),* $(,)?
            }
            ,
            $($rest:tt)*
        }
    ) => {
        $crate::kept!(
            @variants
            [
                $($declaration)* $(#[$variant_meta])* $variant {
                    $($(#[$field_meta])* $field: $type),*
                },
            ]
            [$($descriptor)* [$variant { $($field: $type),* }]]
            [$($meta)*]
            $visibility
            $name
            { $($rest)* }
        );
    };
}

/// Writes the matching enum variant as a string tag and its fields.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_write {
    ($this:expr, $out:expr, $name:ident;) => {};
    ($this:expr, $out:expr, $name:ident; [$variant:ident] $($rest:tt)*) => {
        if let $name::$variant = $this {
            $crate::write_str($out, ::core::stringify!($variant));
        }
        $crate::__kept_write!($this, $out, $name; $($rest)*);
    };
    ($this:expr, $out:expr, $name:ident; [$variant:ident ($($type:ty),*)] $($rest:tt)*) => {
        $crate::__kept_tuple_write!(
            $this, $out, $name, $variant;
            [a b c d e f g h i j k l];
            [];
            [$($type),*];
            []
        );
        $crate::__kept_write!($this, $out, $name; $($rest)*);
    };
    ($this:expr, $out:expr, $name:ident; [$variant:ident { $($field:ident: $type:ty),* }] $($rest:tt)*) => {
        if let $name::$variant { $($field),* } = $this {
            $crate::write_str($out, ::core::stringify!($variant));
            $(<$type as $crate::Kept>::write($field, $out);)*
        }
        $crate::__kept_write!($this, $out, $name; $($rest)*);
    };
}

/// Writes a tuple variant's field pattern from a pool of binding names.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_tuple_write {
    (
        $this:expr, $out:expr, $name:ident, $variant:ident;
        [$binding:ident $($bindings:ident)*];
        [$($pattern:ident,)*];
        [$type:ty $(, $rest:ty)*];
        [$($write:tt)*]
    ) => {
        $crate::__kept_tuple_write!(
            $this, $out, $name, $variant;
            [$($bindings)*];
            [$($pattern,)* $binding,];
            [$($rest),*];
            [$($write)* <$type as $crate::Kept>::write($binding, $out);]
        );
    };
    (
        $this:expr, $out:expr, $name:ident, $variant:ident;
        [$($bindings:ident)*];
        [$($pattern:ident,)*];
        [];
        [$($write:tt)*]
    ) => {
        if let $name::$variant($($pattern),*) = $this {
            $crate::write_str($out, ::core::stringify!($variant));
            $($write)*
        }
    };
}

/// Reads the matching enum variant, comparing the borrowed tag.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_read {
    ($input:expr, $tag:expr, $name:ident;) => {
        ::core::option::Option::None
    };
    ($input:expr, $tag:expr, $name:ident; [$variant:ident] $($rest:tt)*) => {
        if $tag == ::core::stringify!($variant) {
            ::core::option::Option::Some($name::$variant)
        } else {
            $crate::__kept_read!($input, $tag, $name; $($rest)*)
        }
    };
    ($input:expr, $tag:expr, $name:ident; [$variant:ident ($($type:ty),*)] $($rest:tt)*) => {
        if $tag == ::core::stringify!($variant) {
            ::core::option::Option::Some($name::$variant(
                $(<$type as $crate::Kept>::read($input)?,)*
            ))
        } else {
            $crate::__kept_read!($input, $tag, $name; $($rest)*)
        }
    };
    ($input:expr, $tag:expr, $name:ident; [$variant:ident { $($field:ident: $type:ty),* }] $($rest:tt)*) => {
        if $tag == ::core::stringify!($variant) {
            ::core::option::Option::Some($name::$variant {
                $($field: <$type as $crate::Kept>::read($input)?,)*
            })
        } else {
            $crate::__kept_read!($input, $tag, $name; $($rest)*)
        }
    };
}

/// Describes every enum variant and its fields.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_shape {
    ($shape:expr;) => {};
    ($shape:expr; [$variant:ident] $($rest:tt)*) => {
        $shape.variant(::core::stringify!($variant));
        $crate::__kept_shape!($shape; $($rest)*);
    };
    ($shape:expr; [$variant:ident ($($type:ty),*)] $($rest:tt)*) => {
        $shape.variant(::core::stringify!($variant));
        $(<$type as $crate::Kept>::shape($shape);)*
        $crate::__kept_shape!($shape; $($rest)*);
    };
    ($shape:expr; [$variant:ident { $($field:ident: $type:ty),* }] $($rest:tt)*) => {
        $shape.variant(::core::stringify!($variant));
        $( $shape.field(::core::stringify!($field));
           <$type as $crate::Kept>::shape($shape); )*
        $crate::__kept_shape!($shape; $($rest)*);
    };
}
