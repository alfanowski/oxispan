# ferrux-ffi

The boundary between an app and its renderer: three C functions, and the only `unsafe` code in
the workspace. An app exports itself with one line:

```rust
ferrux_ffi::export!(launch);
```

The reasoning is in [decision 6](../../docs/decisions/0006-byte-boundary.md).

`component!` declares a [custom component](../../docs/spec/custom-components.md), and exports each
of its geometry functions as a C function of its own.
