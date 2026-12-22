# ferrux-bindings

Writes the Swift and Kotlin sides of a [custom component](../../docs/spec/custom-components.md)
from its Rust declaration. By itself it does so for the framework's own:

```sh
cargo run -p ferrux-bindings            # write what is out of date
cargo run -p ferrux-bindings -- --check # only say it, and fail
```

An app calls the library from a small binary, as
[the theatre](../../examples/theatre/src/bin/bindings.rs) does.
