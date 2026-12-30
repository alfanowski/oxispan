//! One declaration of a custom component, for three languages.

/// Declares a component that native code draws, and what the three languages
/// agree on about it.
///
/// ```ignore
/// oxispan_ffi::component! {
///     /// A room seen from above.
///     pub struct SeatingPlan {
///         /// The seats, row by row.
///         pub seats: Vec<Seat>,
///     }
///
///     drawn {
///         ios: "../ios/App/SeatingPlanView.swift",
///         android: "../android/SeatingPlanView.kt",
///     }
///
///     /// Every seat: its name, and whether it is free.
///     spoken: parts,
///
///     /// What the user did.
///     pub enum SeatingPlanEvent {
///         /// A free seat was touched.
///         Chosen { seat: u32 },
///     }
///
///     places {
///         /// Where a seat goes.
///         pub struct Place { left: f64, top: f64, side: f64 }
///     }
///
///     geometry {
///         /// Where `seat` goes in a room this wide.
///         fn place(seat: u32, columns: u32, width: f64) -> Place;
///     }
/// }
/// ```
///
/// - The `struct` is what the component shows. Its fields are `bool`, `f64`,
///   `u32`, `String`, a [`record!`](oxispan::record), or a `Vec` or `Option` of
///   these.
/// - `drawn` names the two sources that draw it, relative to this file. In
///   both, `SeatingPlanView` has to be a `SeatingPlanDrawing`: otherwise the
///   Rust side does not compile, whichever system is being built.
/// - `spoken` is `parts` or `values`: see [`Spoken`](oxispan::custom::Spoken).
/// - Each function in `geometry` is a `const fn` of the same name, in scope
///   here. That is what makes it safe to call on every frame: the compiler
///   refuses a `const fn` that allocates, locks, or reads a clock. It takes
///   `f64`, `u32`, `&[f64]` and `&mut [f64]`, gives back `f64`, `u32` or one of
///   the `places`, and its name is a single word.
///
/// Drawing it on one system only does not compile:
///
/// ```compile_fail
/// oxispan_ffi::component! {
///     /// A dial.
///     pub struct Dial { pub amount: f64 }
///     drawn { ios: "DialView.swift" }
///     /// The amount.
///     spoken: values,
///     pub enum DialEvent {}
/// }
/// ```
#[macro_export]
macro_rules! component {
    (
        $(#[doc = $doc:literal])*
        $visibility:vis struct $name:ident { $($data:tt)* }

        drawn { $($drawn:tt)* }

        $(#[doc = $spoken_doc:literal])*
        spoken: $spoken:ident,

        $(#[doc = $event_doc:literal])*
        $event_visibility:vis enum $event:ident {
            $(
                $(#[doc = $case_doc:literal])*
                $case:ident {
                    $($(#[doc = $carried_doc:literal])* $carried:ident: $carried_type:ty),* $(,)?
                }
            ),* $(,)?
        }

        $(places {
            $(
                $(#[doc = $place_doc:literal])*
                $place_visibility:vis struct $place:ident {
                    $($(#[doc = $side_doc:literal])* $side:ident: f64),+ $(,)?
                }
            )*
        })?

        $(geometry {
            $(
                $(#[doc = $function_doc:literal])*
                fn $function:ident($($takes:tt)*) -> $gives:ident;
            )*
        })?
    ) => {
        $crate::oxispan::record! {
            $(#[doc = $doc])*
            #[derive(Debug)]
            $visibility struct $name { $($data)* }
        }

        $(#[doc = $event_doc])*
        #[derive(Clone, Debug, PartialEq)]
        $event_visibility enum $event {
            $(
                $(#[doc = $case_doc])*
                $case { $($(#[doc = $carried_doc])* $carried: $carried_type,)* },
            )*
        }

        impl $crate::oxispan::custom::Report for $event {
            const CASES: &'static [$crate::oxispan::custom::Record] = &[$(
                $crate::oxispan::describe!([$($case_doc)*] $case {
                    $([$($carried_doc)*] $carried: $carried_type,)*
                }),
            )*];

            fn read(
                case: u8,
                values: ::std::vec::Vec<$crate::oxispan::custom::Value>,
            ) -> ::core::option::Option<Self> {
                let name = Self::CASES.get(usize::from(case))?.name;
                $(
                    if name == ::core::stringify!($case) {
                        return $crate::oxispan::fields!(values => Self::$case { $($carried)* });
                    }
                )*
                ::core::option::Option::None
            }
        }

        $($(
            $(#[doc = $place_doc])*
            #[derive(Clone, Copy, Debug, PartialEq)]
            #[repr(C)]
            $place_visibility struct $place {
                $($(#[doc = $side_doc])* pub $side: f64,)+
            }
        )*)?

        impl $crate::oxispan::custom::Component for $name {
            type Event = $event;

            const CONTRACT: $crate::oxispan::custom::Contract = $crate::oxispan::custom::Contract {
                data: Self::RECORD,
                events: <$event as $crate::oxispan::custom::Report>::CASES,
                spoken: $crate::spoken!($spoken),
                spoken_doc: ::core::concat!($($spoken_doc, "\n",)*),
                places: &[$($(
                    $crate::oxispan::describe!([$($place_doc)*] $place {
                        $([$($side_doc)*] $side: f64,)+
                    }),
                )*)?],
                geometry: &[$($(
                    $crate::oxispan::custom::Function {
                        name: ::core::stringify!($function),
                        doc: ::core::concat!($($function_doc, "\n",)*),
                        takes: $crate::takes!($($takes)*),
                        gives: ::core::stringify!($gives),
                    },
                )*)?],
                kotlin: $crate::drawn!($name $($drawn)*),
            };
        }

        $crate::fingerprint!($name);

        $($(
            $crate::geometry!($name $function -> $gives { $($takes)* });
        )*)?
    };
}

/// Makes sure that both systems draw `$name`, and is its Kotlin source.
#[doc(hidden)]
#[macro_export]
macro_rules! drawn {
    ($name:ident ios: $ios:literal, android: $android:literal $(,)?) => {{
        const SWIFT: &str = ::core::include_str!($ios);
        const KOTLIN: &str = ::core::include_str!($android);
        const DRAWING: &str = ::core::concat!(::core::stringify!($name), "Drawing");
        const _: () = ::core::assert!(
            $crate::contains(SWIFT, DRAWING),
            ::core::concat!(
                "iOS does not draw `",
                ::core::stringify!($name),
                "`: nothing in ",
                $ios,
                " is a `",
                ::core::stringify!($name),
                "Drawing`",
            )
        );
        const _: () = ::core::assert!(
            $crate::contains(KOTLIN, DRAWING),
            ::core::concat!(
                "Android does not draw `",
                ::core::stringify!($name),
                "`: nothing in ",
                $android,
                " is a `",
                ::core::stringify!($name),
                "Drawing`",
            )
        );
        KOTLIN
    }};
    ($name:ident ios: $ios:literal $(,)?) => {
        ::core::compile_error!(::core::concat!(
            "Android does not draw `",
            ::core::stringify!($name),
            "`: a component is drawn on both systems, so add `android: \"…\"`",
        ))
    };
    ($name:ident android: $android:literal $(,)?) => {
        ::core::compile_error!(::core::concat!(
            "iOS does not draw `",
            ::core::stringify!($name),
            "`: a component is drawn on both systems, so add `ios: \"…\"`",
        ))
    };
}

/// Exports the fingerprint of `$name`'s contract, for a renderer to compare
/// with the one in its bindings before it calls anything else.
#[doc(hidden)]
#[macro_export]
macro_rules! fingerprint {
    ($name:ident) => {
        const _: () = {
            const FINGERPRINT: u64 =
                <$name as $crate::oxispan::custom::Component>::CONTRACT.fingerprint();

            #[unsafe(export_name = ::core::concat!("oxispan_contract_", ::core::stringify!($name)))]
            extern "C" fn exported() -> u64 {
                FINGERPRINT
            }

            #[cfg(target_os = "android")]
            #[unsafe(export_name = ::core::concat!(
                        "Java_dev_oxispan_custom_", ::core::stringify!($name), "Contract_fingerprint"
                    ))]
            extern "C" fn exported_to_java(
                _env: $crate::geometry::jni::Env,
                _contract: $crate::geometry::jni::Object,
            ) -> i64 {
                FINGERPRINT.cast_signed()
            }
        };
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! spoken {
    (parts) => {
        $crate::oxispan::custom::Spoken::Parts
    };
    (values) => {
        $crate::oxispan::custom::Spoken::Values
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! takes {
    ($($argument:ident: $type:ty),* $(,)?) => {
        &[$((::core::stringify!($argument), <$type as $crate::geometry::Argument>::PASSED)),*]
    };
}

/// Whether `text` mentions `word`, in time proportional to the text.
#[doc(hidden)]
#[must_use]
pub const fn contains(text: &str, word: &str) -> bool {
    let (text, word) = (text.as_bytes(), word.as_bytes());
    let mut start = 0;
    while start + word.len() <= text.len() {
        let mut same = 0;
        while same < word.len() && text[start + same] == word[same] {
            same += 1;
        }
        if same == word.len() {
            return true;
        }
        start += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::contains;

    #[test]
    fn a_word_is_found_wherever_it_is() {
        for text in ["Dial", "a Dial", "DiDial"] {
            assert!(contains(text, "Dial"));
        }
        for text in ["", "Dia", "dial", "DiaDia"] {
            assert!(!contains(text, "Dial"));
        }
    }
}
