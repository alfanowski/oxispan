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
            const MIN_BYTES: usize = 0 $(+ <$type as $crate::Kept>::MIN_BYTES)*;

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
            const MIN_BYTES: usize = 1;

            fn write(&self, out: &mut ::std::vec::Vec<u8>) {
                let __kept_this = self;
                let __kept_out = out;
                $crate::__kept_enum_write!(
                    __kept_this, __kept_out, $name;
                    $($descriptor)*
                );
            }

            fn read(
                input: &mut $crate::CodecInput<'_>,
            ) -> ::core::option::Option<Self> {
                let __kept_input = input;
                let tag = $crate::__kept_read_tag!(&mut *__kept_input)?;
                $crate::__kept_enum_read!(
                    &mut *__kept_input, tag, $name;
                    $($descriptor)*
                )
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

/// Writes every variant of an enum.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_enum_write {
    ($this:expr, $out:expr, $name:ident;) => {};
    ($this:expr, $out:expr, $name:ident; [$variant:ident] $($rest:tt)*) => {
        $crate::__kept_variant_write!($this, $out, $name, $variant);
        $crate::__kept_enum_write!($this, $out, $name; $($rest)*);
    };
    ($this:expr, $out:expr, $name:ident; [$variant:ident ($($type:ty),*)] $($rest:tt)*) => {
        $crate::__kept_variant_write!($this, $out, $name, $variant ($($type),*));
        $crate::__kept_enum_write!($this, $out, $name; $($rest)*);
    };
    ($this:expr, $out:expr, $name:ident; [$variant:ident { $($field:ident: $type:ty),* }] $($rest:tt)*) => {
        $crate::__kept_variant_write!($this, $out, $name, $variant { $($field: $type),* });
        $crate::__kept_enum_write!($this, $out, $name; $($rest)*);
    };
}

/// Reads every variant of an enum as one match expression.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_enum_read {
    ($input:expr, $tag:expr, $name:ident; $($descriptor:tt)*) => {
        $crate::__kept_enum_read_arms!(
            $input, $tag, $name;
            []
            $($descriptor)*
        )
    };
}

/// Collects the read arms, then emits the whole match expression.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_enum_read_arms {
    ($input:expr, $tag:expr, $name:ident; [$($arms:tt)*]) => {
        match $tag.as_str() {
            $($arms)*
            _ => ::core::option::Option::None,
        }
    };
    ($input:expr, $tag:expr, $name:ident; [$($arms:tt)*] [$variant:ident] $($rest:tt)*) => {
        $crate::__kept_enum_read_arms!(
            $input, $tag, $name;
            [$($arms)* ::core::stringify!($variant) => $crate::__kept_variant_read!($input, $name, $variant),]
            $($rest)*
        );
    };
    ($input:expr, $tag:expr, $name:ident; [$($arms:tt)*] [$variant:ident ($($type:ty),*)] $($rest:tt)*) => {
        $crate::__kept_enum_read_arms!(
            $input, $tag, $name;
            [$($arms)* ::core::stringify!($variant) => $crate::__kept_variant_read!($input, $name, $variant ($($type),*)),]
            $($rest)*
        );
    };
    ($input:expr, $tag:expr, $name:ident; [$($arms:tt)*] [$variant:ident { $($field:ident: $type:ty),* }] $($rest:tt)*) => {
        $crate::__kept_enum_read_arms!(
            $input, $tag, $name;
            [$($arms)* ::core::stringify!($variant) => $crate::__kept_variant_read!($input, $name, $variant { $($field: $type),*}),]
            $($rest)*
        );
    };
}

/// Writes one enum variant after its name.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_variant_write {
    ($this:expr, $out:expr, $name:ident, $variant:ident) => {{
        if let $name::$variant = $this {
            $crate::__kept_write_tag!($out, ::core::stringify!($variant));
        }
    }};
    ($this:expr, $out:expr, $name:ident, $variant:ident ($($type:ty),* $(,)?)) => {{
        $crate::__kept_tuple_write!(
            $this, $out, $name, $variant;
            [f0 f1 f2 f3 f4 f5 f6 f7];
            [];
            [$($type),*];
            []
        );
    }};
    ($this:expr, $out:expr, $name:ident, $variant:ident { $($field:ident: $type:ty),* $(,)? }) => {{
        if let $name::$variant { $($field),* } = $this {
            $crate::__kept_write_tag!($out, ::core::stringify!($variant));
            $(<$type as $crate::Kept>::write($field, $out);)*
        }
    }};
}

/// Writes a tuple variant's fields with distinct binding names from a pool.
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
            $crate::__kept_write_tag!($out, ::core::stringify!($variant));
            $($write)*
        }
    };
}

/// Reads one enum variant's fields after its name.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_variant_read {
    ($input:expr, $type_name:ident, $variant:ident) => {
        ::core::option::Option::Some($type_name::$variant)
    };
    ($input:expr, $type_name:ident, $variant:ident ($($type:ty),* $(,)?)) => {
        ::core::option::Option::Some($type_name::$variant(
            $(<$type as $crate::Kept>::read($input)?,)*
        ))
    };
    ($input:expr, $type_name:ident, $variant:ident { $($field:ident: $type:ty),* $(,)? }) => {
        ::core::option::Option::Some($type_name::$variant {
            $($field: <$type as $crate::Kept>::read($input)?,)*
        })
    };
}

/// Writes a variant name with its length.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_write_tag {
    ($out:expr, $tag:expr) => {{
        let tag: &str = $tag;
        $crate::__kept_write_len($out, tag.len());
        $out.extend_from_slice(tag.as_bytes());
    }};
}

/// Reads a variant name.
#[doc(hidden)]
#[macro_export]
macro_rules! __kept_read_tag {
    ($input:expr) => {
        $crate::__kept_read_string($input)
    };
}
