//! The same boundary for Kotlin: the three operations, as the methods of
//! `dev.ferrux.Native`.
//!
//! It stands on the `jni` crate. In raw JNI, detaching a thread, freeing local
//! references and looking for an exception after each call are rules that
//! nothing checks; here they are types. Only Android builds pay for it.

use ferrux::{App, Batch, Runtime};
use jni::errors::{Result, ThrowRuntimeExAndDefault};
use jni::objects::{Global, JByteArray, JObject};
use jni::sys::jlong;
use jni::{EnvUnowned, JavaVM, jni_sig, jni_str};

/// The renderer, as seen from the core thread: a `Consumer<ByteArray>`.
///
/// Dropped when the core thread ends, still attached: that releases the
/// consumer, and all it holds.
struct Screen {
    vm: JavaVM,
    show: Global<JObject<'static>>,
}

impl Screen {
    fn show(&self, batch: &Batch) {
        let bytes = batch.encode();
        // The first call attaches the thread, until it ends.
        self.vm
            .attach_current_thread(|env| -> Result<()> {
                let shown = env.byte_array_from_slice(&bytes).and_then(|bytes| {
                    env.call_method(
                        &self.show,
                        jni_str!("accept"),
                        jni_sig!("(Ljava/lang/Object;)V"),
                        &[(&bytes).into()],
                    )
                });
                if shown.is_err() {
                    // Without this batch every later one is wrong. The log
                    // gets the Kotlin exception, then the process ends.
                    env.exception_describe();
                    env.fatal_error(jni_str!("Ferrux: the renderer could not take a batch"));
                }
                Ok(())
            })
            .expect("a running app can attach a thread");
    }
}

/// Starts the app, and returns the handle to speak to it. `show` receives each
/// batch, on the core thread.
pub fn start(launch: fn() -> App, mut env: EnvUnowned<'_>, show: &JObject<'_>) -> jlong {
    env.with_env(|env| -> Result<jlong> {
        let screen = Screen {
            vm: env.get_java_vm()?,
            show: env.new_global_ref(show)?,
        };
        let runtime = Runtime::start(launch, move |batch| screen.show(&batch));
        Ok(Box::into_raw(Box::new(runtime)) as jlong)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// Hands over an event, and returns at once. Bytes that are not an event throw.
///
/// # Safety
///
/// `runtime` comes from [`start`] and was not stopped.
pub unsafe fn dispatch(mut env: EnvUnowned<'_>, runtime: jlong, event: &JByteArray<'_>) {
    env.with_env(|env| -> Result<()> {
        let event = env.convert_byte_array(event)?;
        // SAFETY: the caller promises the runtime, and `event` is right here.
        unsafe { crate::dispatch(runtime as *const Runtime, event.as_ptr(), event.len()) };
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// Stops the app. The core thread ends by itself, and releases `show`.
///
/// # Safety
///
/// `runtime` comes from [`start`] and is not used again.
pub unsafe fn stop(runtime: jlong) {
    // SAFETY: the caller promises that this is the only owner.
    unsafe { crate::stop(runtime as *mut Runtime) }
}

#[doc(hidden)]
#[macro_export]
macro_rules! export_android {
    ($launch:path) => {
        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub extern "system" fn Java_dev_ferrux_Native_start(
            env: $crate::jni::EnvUnowned<'_>,
            _native: $crate::jni::objects::JObject<'_>,
            show: $crate::jni::objects::JObject<'_>,
        ) -> $crate::jni::sys::jlong {
            $crate::android::start($launch, env, &show)
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn Java_dev_ferrux_Native_dispatch(
            env: $crate::jni::EnvUnowned<'_>,
            _native: $crate::jni::objects::JObject<'_>,
            runtime: $crate::jni::sys::jlong,
            event: $crate::jni::objects::JByteArray<'_>,
        ) {
            unsafe { $crate::android::dispatch(env, runtime, &event) }
        }

        #[doc(hidden)]
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn Java_dev_ferrux_Native_stop(
            _env: $crate::jni::EnvUnowned<'_>,
            _native: $crate::jni::objects::JObject<'_>,
            runtime: $crate::jni::sys::jlong,
        ) {
            unsafe { $crate::android::stop(runtime) }
        }
    };
}
