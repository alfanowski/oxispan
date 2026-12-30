//! Pure functions, called by native code on its own frame clock.
//!
//! They are called only after the renderer has found that its bindings have
//! the fingerprint of this library: nothing here can tell a wrong parameter.
//!
//! Each gets a C function of its own, `oxispan_<Component>_<function>`, and on
//! Android a JNI one besides. The two differ only in how numbers arrive, which
//! is what `c` and `jni` say.

use oxispan::custom::Passed;

/// A type that a geometry function can take.
pub trait Argument {
    /// How it is passed.
    const PASSED: Passed;
}

impl Argument for f64 {
    const PASSED: Passed = Passed::Number;
}

impl Argument for u32 {
    const PASSED: Passed = Passed::Index;
}

impl Argument for &[f64] {
    const PASSED: Passed = Passed::Input;
}

impl Argument for &mut [f64] {
    const PASSED: Passed = Passed::Output;
}

/// Exports `$function`, a `const fn` in scope, for `$component`.
///
/// The C function is itself a `const fn`, so `$function` has to be one: that
/// is the proof that it neither allocates nor locks.
#[doc(hidden)]
#[macro_export]
macro_rules! geometry {
    ($component:ident $function:ident -> $gives:ident { $($takes:tt)* }) => {
        const _: () = ::core::assert!(
            !$crate::contains(::core::stringify!($function), "_"),
            "the name of a geometry function is one word: JNI spells `_` in another way"
        );
        const _: () = {
            $crate::geometry!(@ c () [const] [::core::concat!(
                "oxispan_", ::core::stringify!($component), "_", ::core::stringify!($function)
            )] $function -> $gives [] [] $($takes)*,);
        };
        #[cfg(target_os = "android")]
        const _: () = {
            $crate::geometry!(@ jni env [] [::core::concat!(
                "Java_dev_oxispan_custom_", ::core::stringify!($component), "Geometry_",
                ::core::stringify!($function)
            )] $function -> $gives
                [env: $crate::geometry::jni::Env, _class: $crate::geometry::jni::Object,] []
                $($takes)*,);
        };
    };

    // One argument at a time: how it is declared, and how it is handed on.
    // Every `count` is a name of its own, by hygiene.
    (@ $abi:ident $env:tt $const:tt $symbol:tt $function:ident -> $gives:ident
        [$($takes:tt)*] [$($hands:tt)*] $name:ident: f64, $($rest:tt)*) => {
        $crate::geometry!(@ $abi $env $const $symbol $function -> $gives
            [$($takes)* $name: f64,] [$($hands)* $name,] $($rest)*);
    };
    (@ $abi:ident $env:tt $const:tt $symbol:tt $function:ident -> $gives:ident
        [$($takes:tt)*] [$($hands:tt)*] $name:ident: u32, $($rest:tt)*) => {
        $crate::geometry!(@ $abi $env $const $symbol $function -> $gives
            [$($takes)* $name: $crate::geometry::$abi::Index,]
            [$($hands)* $crate::geometry::$abi::index($name),] $($rest)*);
    };
    (@ $abi:ident $env:tt $const:tt $symbol:tt $function:ident -> $gives:ident
        [$($takes:tt)*] [$($hands:tt)*] $name:ident: &[f64], $($rest:tt)*) => {
        $crate::geometry!(@ $abi $env $const $symbol $function -> $gives
            [$($takes)* $name: $crate::geometry::$abi::Input, count: $crate::geometry::$abi::Index,]
            [$($hands)* unsafe { $crate::geometry::$abi::input($env, $name, count) },] $($rest)*);
    };
    (@ $abi:ident $env:tt $const:tt $symbol:tt $function:ident -> $gives:ident
        [$($takes:tt)*] [$($hands:tt)*] $name:ident: &mut [f64], $($rest:tt)*) => {
        $crate::geometry!(@ $abi $env $const $symbol $function -> $gives
            [$($takes)* $name: $crate::geometry::$abi::Output, count: $crate::geometry::$abi::Index,]
            [$($hands)* unsafe { $crate::geometry::$abi::output($env, $name, count) },] $($rest)*);
    };

    // Then what it gives back. A place goes into a buffer of the caller's.
    (@ $abi:ident $env:tt [$($const:tt)?] [$symbol:expr] $function:ident -> f64
        [$($takes:tt)*] [$($hands:tt)*] $(,)?) => {
        #[unsafe(export_name = $symbol)]
        $($const)? unsafe extern "C" fn exported($($takes)*) -> f64 {
            $function($($hands)*)
        }
    };
    (@ $abi:ident $env:tt [$($const:tt)?] [$symbol:expr] $function:ident -> u32
        [$($takes:tt)*] [$($hands:tt)*] $(,)?) => {
        #[unsafe(export_name = $symbol)]
        $($const)? unsafe extern "C" fn exported($($takes)*) -> $crate::geometry::$abi::Index {
            $crate::geometry::$abi::from_index($function($($hands)*))
        }
    };
    (@ $abi:ident $env:tt [$($const:tt)?] [$symbol:expr] $function:ident -> $place:ident
        [$($takes:tt)*] [$($hands:tt)*] $(,)?) => {
        #[unsafe(export_name = $symbol)]
        $($const)? unsafe extern "C" fn exported(
            $($takes)* place: $crate::geometry::$abi::Output,
        ) {
            let given = $function($($hands)*);
            let place: *mut $place = unsafe { $crate::geometry::$abi::place($env, place) };
            unsafe { place.write(given) }
        }
    };
}

/// Numbers as C passes them: a pointer and a count.
pub mod c {
    /// A count, or a position.
    pub type Index = u32;
    /// Numbers to read.
    pub type Input = *const f64;
    /// Numbers to write.
    pub type Output = *mut f64;

    /// The index itself.
    #[must_use]
    pub const fn index(index: Index) -> u32 {
        index
    }

    /// The index itself.
    #[must_use]
    pub const fn from_index(index: u32) -> Index {
        index
    }

    /// The numbers to read. None may come with any pointer, null included.
    ///
    /// # Safety
    ///
    /// `start` points to `count` numbers, which nobody writes meanwhile.
    #[must_use]
    pub const unsafe fn input<'a>((): (), start: Input, count: Index) -> &'a [f64] {
        if count == 0 {
            return &[];
        }
        // SAFETY: the caller promises it.
        unsafe { std::slice::from_raw_parts(start, count as usize) }
    }

    /// The numbers to write. None may come with any pointer, null included.
    ///
    /// # Safety
    ///
    /// `start` points to `count` numbers, which nobody else uses meanwhile.
    #[must_use]
    pub const unsafe fn output<'a>((): (), start: Output, count: Index) -> &'a mut [f64] {
        if count == 0 {
            return &mut [];
        }
        // SAFETY: the caller promises it.
        unsafe { std::slice::from_raw_parts_mut(start, count as usize) }
    }

    /// Where a place made of numbers goes.
    ///
    /// # Safety
    ///
    /// `start` points to a `T`.
    #[must_use]
    pub const unsafe fn place<T>((): (), start: Output) -> *mut T {
        start.cast()
    }
}

/// Numbers as JNI passes them: a direct `DoubleBuffer` and a count.
///
/// The buffer itself crosses, not its address, so that it cannot be collected
/// during the call and its size can be checked. A wrong one is a mistake in
/// the generated Kotlin, and stops the app.
///
/// Of the `jni` crate this uses the table of functions, not `Env`. That one
/// enters an attachment and catches panics once for each call, and asks for a
/// pending exception before each function: more calls into the virtual machine
/// than the geometry itself needs, on every frame, for functions that never
/// throw. It also reads the size of a `ByteBuffer` only.
#[cfg(target_os = "android")]
pub mod jni {
    use ::jni::sys;

    /// Any object.
    pub type Object = sys::jobject;
    /// What the virtual machine hands to each call.
    pub type Env = *mut sys::JNIEnv;
    /// A count, or a position.
    pub type Index = sys::jint;
    /// Numbers to read.
    pub type Input = Object;
    /// Numbers to write.
    pub type Output = Object;

    /// The index, which Kotlin has no unsigned type to say in Java.
    ///
    /// # Panics
    ///
    /// When it is negative.
    #[must_use]
    pub fn index(index: Index) -> u32 {
        u32::try_from(index).expect("an index is not negative")
    }

    /// The index as Kotlin reads it.
    ///
    /// # Panics
    ///
    /// When it is larger than an `Int`.
    #[must_use]
    pub fn from_index(index: u32) -> Index {
        Index::try_from(index).expect("an index fits in an `Int`")
    }

    /// The first of at least `count` numbers in `buffer`.
    ///
    /// # Safety
    ///
    /// `env` belongs to this thread, and `buffer` is a `DoubleBuffer` alive
    /// for the whole call.
    unsafe fn start(env: Env, buffer: Object, count: usize) -> *mut f64 {
        // SAFETY: the caller promises `env` and `buffer`, and every Android has
        // the functions of JNI 1.4.
        let (address, capacity) = unsafe {
            let table = &(**env).v1_4;
            (
                (table.GetDirectBufferAddress)(env, buffer),
                (table.GetDirectBufferCapacity)(env, buffer),
            )
        };
        let start = address.cast::<f64>();
        assert!(
            !start.is_null() && start.is_aligned(),
            "geometry takes direct buffers of native doubles"
        );
        assert!(
            usize::try_from(capacity).is_ok_and(|capacity| count <= capacity),
            "a buffer of {capacity} numbers does not hold {count}"
        );
        start
    }

    /// The numbers to read.
    ///
    /// # Safety
    ///
    /// `env` belongs to this thread, `buffer` is a `DoubleBuffer` alive for
    /// the whole call, and nobody writes the buffer meanwhile.
    #[must_use]
    pub unsafe fn input<'a>(env: Env, buffer: Input, count: Index) -> &'a [f64] {
        let count = index(count) as usize;
        if count == 0 {
            return &[];
        }
        // SAFETY: the caller promises the buffer, `start` checks its size.
        unsafe { std::slice::from_raw_parts(start(env, buffer, count), count) }
    }

    /// The numbers to write.
    ///
    /// # Safety
    ///
    /// `env` belongs to this thread, `buffer` is a `DoubleBuffer` alive for
    /// the whole call, and nobody else uses the buffer meanwhile.
    #[must_use]
    pub unsafe fn output<'a>(env: Env, buffer: Output, count: Index) -> &'a mut [f64] {
        let count = index(count) as usize;
        if count == 0 {
            return &mut [];
        }
        // SAFETY: the caller promises the buffer, `start` checks its size.
        unsafe { std::slice::from_raw_parts_mut(start(env, buffer, count), count) }
    }

    /// Where a place made of numbers goes.
    ///
    /// # Safety
    ///
    /// As for [`output`], and `T` is made of `f64` alone.
    #[must_use]
    pub unsafe fn place<T>(env: Env, buffer: Output) -> *mut T {
        // SAFETY: the caller promises the buffer, `start` checks its size.
        unsafe { start(env, buffer, size_of::<T>() / size_of::<f64>()) }.cast()
    }
}
