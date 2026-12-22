# Android renderer

Not started. It belongs to the [first milestone](../../docs/roadmap.md).

A Kotlin library that turns the [protocol](../../docs/spec/protocol.md) into Jetpack
Compose with Material 3.

- **Each node is a state holder** with observable properties, so an op recomposes only what
  reads it. Rebuilding a tree on every batch would throw away the core's precision.
- **Lists** are `LazyColumn`, keyed by node id.
- **A batch** is applied inside one snapshot, so no frame sees half of it.
- **`Left`** is sent when a predictive back gesture commits, never while it is previewed.
- **Text** follows the revision rule. A field is never written to during composition by the
  input method.

It is Material, not a copy of the iOS app: same meaning, its own voice.

`ferrux-headless` defines correct behaviour: given the same batches, the two trees must be
equal.
