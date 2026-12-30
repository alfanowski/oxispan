# oxispan-bindings

Writes the Swift and Kotlin sides of a [custom component](../../docs/spec/custom-components.md)
from its Rust declaration.

An app calls the library from a small binary, as
[the theatre](../../examples/theatre/src/bin/bindings.rs) does. With `--check` the binary only
says whether the files are up to date.
