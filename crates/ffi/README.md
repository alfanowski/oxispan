# oxispan-ffi

The boundary between an app and its renderer: four functions, in C for Swift and in JNI for
Kotlin, and the only `unsafe` code in the workspace. An app exports itself with one line:

```rust
oxispan_ffi::export!(launch);
```

`component!` declares a [custom component](../../docs/spec/custom-components.md), and exports each
of its geometry functions as a C function of its own, with the fingerprint of the whole contract.

The JNI side, with the `jni` crate under it, is built for Android only. The reasoning is in
[decision 6](../../docs/decisions/0006-byte-boundary.md).

The `loader` feature is off for every app: it is the child process of `oxispan-dev`,
which loads a cdylib and speaks framed messages over its standard input and output.
