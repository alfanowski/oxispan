# 9. One declaration, by a macro and a generator

**Status:** accepted, December 2026. Carries out [decision 5](0005-custom-components.md).

## Context

A custom component is written in three languages that have to agree on its data, its events and its
geometry. The author's condition is that it exists on both systems, in the same way.

| | For | Against |
| --- | --- | --- |
| By hand, three times | No tools | Nothing says when they disagree |
| A `proc macro` that also writes files | One step | Two dependencies and a crate of its own. A macro that writes files is not supported, and breaks incremental builds |
| A generator that reads Rust source | Rust stays plain | A Rust parser, and types it cannot resolve |
| A `macro_rules!` that leaves the contract in a constant, and a program that prints it | No dependencies. The types are the compiler's own | Two steps, and a dense macro |

## Decision

The last one.

- `ferrux_ffi::component!` declares the component. It makes the Rust types, the C and JNI functions
  of its geometry, and a `CONTRACT` that describes it all.
- `ferrux-bindings` writes a C header, a Swift file and a Kotlin file from that constant. They are
  kept in the repository, and `--check` fails when they are old.
- **Each contract has a fingerprint**, a hash of its names, its types and their order. The library
  exports it and the bindings hold the one they were written from. A renderer compares the two when
  a drawing is registered, before it uses any geometry or data, and stops with the name of the
  component and the command to run. C would not notice: it reads whatever is where a parameter
  should be.
- **Both drawings are named in the declaration**, and the Rust side does not compile unless both
  are there. Rust is the one compiler that runs for either system.
- **Geometry is `const fn`.** The compiler proves what a comment would only ask for: no
  allocation, no locks, no clock.
- Data and events cross as values that describe themselves, in the byte format of
  [decision 6](0006-byte-boundary.md). Only geometry has C functions of its own.
- The chart is a crate and a Swift library apart, made with the same macro as an app's component.
  An app without charts does not carry it.

## Costs

- The bindings are a step that a build has to run. One that does not is found out when the app
  starts, not when it compiles.
- The fingerprint is of the contract, not of how numbers are passed. If the macro or the generator
  ever passes them in another way, the seed of the hash has to change with it.
- Changing a drawing compiles its Rust crate again, because the crate looks at the file.
- Looking for a name in a file is not proof that it is drawn. Swift and Kotlin give that, each
  for its own system.
- An app for one system only cannot have custom components.
- A `const fn` has no iterators, no `for` and no trigonometry: geometry reads like C, and an arc
  needs its sine from native code.
- The data crosses whole. A long line that gains a point is sent again from the start.

## What would change our mind

- If sending a live line whole shows up in the second milestone, a component gets a way to say
  what was added.
- If geometry needs functions that `const fn` does not have, the proof becomes a promise and a
  test that counts allocations.
