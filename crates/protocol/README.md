# oxispan-protocol

> **Early.** The first versions hold the name and show the shape. Nothing here is stable, and an app also needs the
> renderers, which are only in [the repository](https://github.com/alfanowski/oxispan).

What crosses the boundary between the core and a renderer: batches of changes one way,
events the other, both as bytes. Depends on nothing.

Start from [`Batch`](src/op.rs) and [`Event`](src/event.rs). The rules are in the
[specification](../../docs/spec/protocol.md).
