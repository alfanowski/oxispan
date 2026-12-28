//! The boundary between an app and its renderer: three C functions, and one
//! more for each piece of geometry of a custom component.
//!
//! An app calls [`export!`] once, and [`component!`] for each component of its
//! own. The functions of the first are declared for
//! C and Swift in `platforms/ios/Sources/CFerrux/ferrux.h`. On Android they are
//! JNI methods as well, declared in `platforms/android/src/main/kotlin/dev/ferrux/Core.kt`.

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
#[doc(hidden)]
pub use jni;

mod component;
#[doc(hidden)]
pub mod geometry;

use std::ffi::c_void;

#[doc(hidden)]
pub use component::contains;
#[doc(hidden)]
pub use ferrux;
use ferrux::{App, Batch, Runtime};
use ferrux_protocol::Event;

/// Receives a batch as `length` bytes, valid until it returns.
///
/// It is called on the core thread. The last call has no bytes: from then on
/// `context` is not used any more.
pub type Show = unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize);

/// The renderer, as seen from the core thread.
struct Screen {
    context: *mut c_void,
    show: Show,
}

// SAFETY: `start` asks for a context that may be used from another thread.
unsafe impl Send for Screen {}

impl Screen {
    fn show(&self, batch: &Batch) {
        let bytes = batch.encode();
        // SAFETY: `start` asks for a `show` that can be called until the last
        // call, and `bytes` lives through this one.
        unsafe { (self.show)(self.context, bytes.as_ptr(), bytes.len()) }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: as in `show`. This is the last call.
        unsafe { (self.show)(self.context, std::ptr::null(), 0) }
    }
}

/// Starts the app, and returns the handle to speak to it.
///
/// # Safety
///
/// `show` must accept `context` from another thread, until its last call.
pub unsafe fn start(launch: fn() -> App, context: *mut c_void, show: Show) -> *mut Runtime {
    let screen = Screen { context, show };
    Box::into_raw(Box::new(Runtime::start(launch, move |batch| {
        screen.show(&batch);
    })))
}

/// Hands over an event, and returns at once.
///
/// # Panics
///
/// When the bytes are not an event: the renderer and the core disagree on the
/// protocol, and nothing good can follow.
///
/// # Safety
///
/// `runtime` comes from [`start`] and was not stopped. `bytes` points to
/// `length` readable bytes.
pub unsafe fn dispatch(runtime: *const Runtime, bytes: *const u8, length: usize) {
    // SAFETY: the caller promises both.
    let (runtime, bytes) = unsafe { (&*runtime, std::slice::from_raw_parts(bytes, length)) };
    runtime.dispatch(Event::decode(bytes).expect("the renderer speaks this protocol"));
}

/// Stops the app. The core thread ends by itself, after one last call to
/// `show`.
///
/// # Safety
///
/// `runtime` comes from [`start`], is only used on the main thread, and is
/// not used again.
pub unsafe fn stop(runtime: *mut Runtime) {
    // SAFETY: the caller promises that this is the only owner.
    drop(unsafe { Box::from_raw(runtime) });
}

/// Exports an app to its renderer. `$launch` is a `fn() -> App`, called on the
/// core thread.
#[macro_export]
macro_rules! export {
    ($launch:path) => {
        #[cfg(target_os = "android")]
        $crate::export_android!($launch);

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn ferrux_start(
            context: *mut ::std::ffi::c_void,
            show: $crate::Show,
        ) -> *mut $crate::Handle {
            unsafe { $crate::start($launch, context, show) }
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn ferrux_dispatch(
            runtime: *const $crate::Handle,
            bytes: *const u8,
            length: usize,
        ) {
            unsafe { $crate::dispatch(runtime, bytes, length) }
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn ferrux_stop(runtime: *mut $crate::Handle) {
            unsafe { $crate::stop(runtime) }
        }
    };
}

/// What the renderer holds: opaque on its side.
pub type Handle = Runtime;
