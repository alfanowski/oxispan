# 6. Bytes across a small C boundary

**Status:** proposed. To be accepted or replaced in the first milestone.

## Context

Rust has to talk to Swift and Kotlin. Generated bindings such as
[UniFFI](https://mozilla.github.io/uniffi-rs/) make a rich Rust interface callable from
both. They fit well when the interface is large and changes often.

Here it is the opposite: a few functions that move a batch one way and an event the other.
UniFFI also documents
[partial support for Swift 6](https://mozilla.github.io/uniffi-rs/next/swift/overview.html).

## Decision

A few C functions carry encoded bytes. The format is written by hand in Rust, Swift and
Kotlin, and held together by shared test vectors.

`unsafe` code is forbidden in the whole workspace. The crate that implements this boundary
will be the only exception, and will do nothing else.

Kotlin reaches the same functions through JNI. There the boundary stands on the
[`jni`](https://docs.rs/jni) crate, and not on JNI by hand: attaching the core thread, freeing
local references, looking for a pending exception after each call and keeping a panic from
crossing into Java are rules that nothing checks in raw JNI, and that the crate turns into
types. Only Android builds depend on it.

## Costs

- Three implementations of one format. It is small, but it can still diverge.
- Encoding and decoding take time that direct calls would not.
- Typed geometry for custom components needs its own functions.

## What would change our mind

If encoding shows up in a profile, or if keeping the three implementations aligned costs
more than a generator would.
