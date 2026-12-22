# 5. In custom components, Rust thinks and native draws

**Status:** accepted, December 2026

## Context

Some components exist in neither system. Four ways to write them were considered:

| | For | Against |
| --- | --- | --- |
| All in Swift and Kotlin | The best feel on each platform | The same mathematics written and fixed twice |
| All in Rust, drawing pixels | Written once | Text, accessibility, scrolling and system materials all have to be rebuilt |
| Rust emits drawing commands | Shared drawing | The command set grows into a graphics library |
| Rust computes, native draws | Shared mathematics, native feel | The drawing is still written twice |

## Decision

The last one. Mathematics, state and timing are pure Rust functions with typed results,
one contract per component. Drawing, text, gestures and accessibility are native.

Native code may call such a function on every frame. Rust never pushes frames.

## Costs

- Whoever writes a custom component needs Rust, Swift and Kotlin.
- The two drawings can drift apart. Shared geometry limits this, but does not prevent it.

## What would change our mind

If the second milestone shows that the shared part of a chart is too small to be worth
the boundary, custom components become fully native.
