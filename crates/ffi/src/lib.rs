//! The boundary between an app and its renderer: four C functions, and one
//! more for each piece of geometry of a custom component.
//!
//! An app calls [`export!`] once, and [`component!`] for each component of its
//! own. The functions of the first are declared for
//! C and Swift in `platforms/ios/Sources/COxispan/oxispan.h`. On Android they are
//! JNI methods as well, declared in `platforms/android/src/main/kotlin/dev/oxispan/Core.kt`.

#[cfg(target_os = "android")]
pub mod android;
#[cfg(target_os = "android")]
#[doc(hidden)]
pub use jni;

mod component;
#[doc(hidden)]
pub mod geometry;
#[cfg(all(feature = "loader", unix))]
pub mod loader;

use std::ffi::c_void;
use std::time::Duration;

/// How long a save waits for the core thread.
pub const SAVE_PATIENCE: Duration = Duration::from_secs(1);

#[doc(hidden)]
pub use component::contains;
#[doc(hidden)]
pub use oxispan;
use oxispan::{App, Batch, Runtime};
use oxispan_protocol::Event;

/// Receives a batch as `length` bytes, valid until it returns.
///
/// It is called on the core thread. The last call has no bytes: from then on
/// `context` is not used any more.
pub type Show = unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize);

/// Receives the kept bytes as `length` bytes, valid during the call.
///
/// It is called at most once, on the thread that called [`save`].
pub type Take = unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize);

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
/// `kept` is the kept state to start from, copied before this returns. A null
/// `kept` or a zero `length` starts fresh.
///
/// # Safety
///
/// `show` must accept `context` from another thread, until its last call. When
/// `kept` is not null, it must point to `length` readable bytes.
pub unsafe fn start(
    launch: fn() -> App,
    context: *mut c_void,
    show: Show,
    kept: *const u8,
    length: usize,
) -> *mut Runtime {
    let screen = Screen { context, show };
    let show = move |batch| screen.show(&batch);
    let runtime = if kept.is_null() || length == 0 {
        Runtime::start(launch, show)
    } else {
        // SAFETY: the caller promises `kept` points to `length` readable bytes.
        let bytes = unsafe { std::slice::from_raw_parts(kept, length) }.to_vec();
        Runtime::start_from(bytes, launch, show)
    };
    Box::into_raw(Box::new(runtime))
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

/// The kept bytes, or `None` when the core is gone or late.
///
/// # Safety
///
/// `runtime` comes from [`start`] and was not stopped, and `stop` is not
/// called for it during this call.
unsafe fn save_bytes(runtime: *const Runtime) -> Option<Vec<u8>> {
    // SAFETY: the caller promises the runtime is live.
    unsafe { (&*runtime).save(SAVE_PATIENCE) }
}

/// Asks the core for the bytes of the kept values and hands them to `take` on
/// the calling thread before returning. `take` runs at most once; when the
/// core is gone or late, it does not run. A null `take` does nothing and
/// touches no handle.
///
/// # Safety
///
/// `runtime` comes from [`start`] and was not stopped, and `stop` is not
/// called for it during this call. Never call from `show`: a save waits for
/// the core and would panic on its own thread. A `take` that is not null
/// accepts `context` and the bytes during this call.
pub unsafe fn save(runtime: *const Runtime, context: *mut c_void, take: Option<Take>) {
    let Some(take) = take else { return };
    // SAFETY: the caller promises the runtime is live and not stopped.
    if let Some(bytes) = unsafe { save_bytes(runtime) } {
        // SAFETY: `bytes` lives through this call, and `take` accepts `context` on this thread.
        unsafe { take(context, bytes.as_ptr(), bytes.len()) };
    }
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
        pub unsafe extern "C" fn oxispan_start(
            context: *mut ::std::ffi::c_void,
            show: $crate::Show,
            kept: *const u8,
            length: usize,
        ) -> *mut $crate::Handle {
            // SAFETY: the caller promises `show` accepts `context` from another
            // thread until its last call, and `kept` points to `length` readable bytes.
            unsafe { $crate::start($launch, context, show, kept, length) }
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn oxispan_dispatch(
            runtime: *const $crate::Handle,
            bytes: *const u8,
            length: usize,
        ) {
            // SAFETY: the caller promises a live runtime and readable bytes.
            unsafe { $crate::dispatch(runtime, bytes, length) }
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn oxispan_save(
            runtime: *const $crate::Handle,
            context: *mut ::std::ffi::c_void,
            take: Option<$crate::Take>,
        ) {
            // SAFETY: the caller promises a live runtime, not stopped, and not
            // called from `show`; `take` accepts `context` during the call.
            unsafe { $crate::save(runtime, context, take) }
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn oxispan_stop(runtime: *mut $crate::Handle) {
            // SAFETY: the caller promises this is the only owner and it is not used again.
            unsafe { $crate::stop(runtime) }
        }
    };
}

/// What the renderer holds: opaque on its side.
pub type Handle = Runtime;
