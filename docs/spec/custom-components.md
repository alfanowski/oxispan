# Custom components

Designed, not implemented. A narrow chart is the
[second milestone](../roadmap.md), and it will correct this page.

**Rust thinks. Native draws.**

## Where does it go?

Ask in this order:

1. **Does the system already have it?** Use the vocabulary.
2. **Is it mathematics, state or time?** Rust.
3. **Is it seen, touched or read aloud?** Swift and Kotlin.

| | Rust | Swift and Kotlin |
| --- | --- | --- |
| Chart | Scales, domains, visible window, runs | Axes, labels, scrubbing, audio description |
| Gauge | Range, sweep, marker position | Arc, text, colours, fill animation |
| Waveform | Peaks, visible window, playhead position | Strokes, scrubbing, haptics |
| Seating plan | Seats, what each one means | Zoom, hit testing, VoiceOver and TalkBack |

## The contract

Each component has a contract of its own, with types that name its parts:

```rust
// A sketch.
pub struct ArcGeometry {
    pub start: f32,
    pub sweep: f32,
    pub marker: f32,
}

pub fn arc(value: f32, range: Range<f32>) -> ArcGeometry;
```

A page still says only what it means, `gauge(progress).range(0.0..100.0)`, with no angles.

There is deliberately **no generic list of drawing commands**. It would start with lines
and arcs, then need clips, gradients, blur and text, and end as a small, worse Skia.

## Both systems, or it does not build

From the contract come a Swift protocol and a Kotlin interface, with the same data, the same
events and the same accessibility. An app that ships on both systems and draws only one of them
does not compile.

What must match is what the component **means**. The pixels, the gestures and the haptics are
free to feel at home where they are.

## Sampling on every frame

An animation may need Rust at every frame. That is allowed in one direction only: native
code calls Rust, on its own frame clock. Such a function must be

- pure, so that the same instant gives the same answer;
- synchronous, with no locks and no callbacks;
- free of allocation, taking and returning plain numbers.

Rust never pushes frames. What a call costs, JNI included, is measured in the second
milestone before anything is built on it.

## Accessibility

It is part of the contract, not something added later. A chart exposes its series and
values, a seating plan its seats and actions. A component that reaches a screen reader as a
picture is not finished.

## In the framework or in the app?

What many apps need, such as a chart or a gauge, belongs to Ferrux. What gives one app
its character belongs to that app, through the same contract.
