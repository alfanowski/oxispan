# Custom components

Implemented in Rust and in both renderers. [`examples/theatre`](../../examples/theatre) has two of
them: a seating plan and a line chart. What it costs on a frame has not been measured: that is
the [second milestone](../roadmap.md).

**Rust thinks. Native draws.**

## Where does it go?

Ask in this order:

1. **Does the system already have it?** Use the vocabulary.
2. **Is it mathematics, state or time?** Rust.
3. **Is it seen, touched or read aloud?** Swift and Kotlin.

| | Rust | Swift and Kotlin |
| --- | --- | --- |
| Chart (in the example) | Domains, ticks, visible window, points worth drawing, nearest point | Axes, labels, scrubbing, haptics, audio graph |
| Gauge | Range, sweep, marker position | Arc, text, colours, fill animation |
| Waveform | Peaks, visible window, playhead position | Strokes, scrubbing, haptics |
| Seating plan | Where each seat is, which one is under a finger | Outlines, colours, taps, the words for a screen reader |

Formatting a number or a date is native too: each system knows the user's language and calendar.

## One declaration

This is the seating plan of [`examples/theatre`](../../examples/theatre):

```rust
oxispan::record! {
    /// One place to sit.
    pub struct Seat {
        pub name: String,
        pub taken: bool,
    }
}

oxispan_ffi::component! {
    /// A theatre seen from above, to choose a seat.
    pub struct SeatingPlan {
        pub seats: Vec<Seat>,
        pub columns: u32,
        pub chosen: Option<u32>,
    }

    drawn {
        ios: "../ios/App/SeatingPlanView.swift",
        android: "../android/src/main/kotlin/dev/oxispan/theatre/SeatingPlanView.kt",
    }

    /// Each seat: its name, and whether it is free. A free one can be chosen.
    spoken: parts,

    pub enum SeatingPlanEvent {
        /// A free seat was touched.
        Chosen { seat: u32 },
    }

    places {
        pub struct Place { left: f64, top: f64, side: f64 }
    }

    geometry {
        /// Where `seat` is.
        fn place(seat: u32, columns: u32) -> Place;
    }
}
```

| Part | Says | May hold |
| --- | --- | --- |
| The `struct` | What the component shows | `bool`, `f64`, `u32`, `String`, a `record!`, `Vec` and `Option` of these |
| `drawn` | The two sources that draw it | Both, always |
| `spoken` | How it is read aloud | `parts` or `values` |
| The `enum` | What the user can do, once it is finished | Cases with named fields, of the same types |
| `places` | What geometry gives back, when it is more than a number | `f64` fields |
| `geometry` | The mathematics that native code may ask for | `f64`, `u32`, `&[f64]`, `&mut [f64]` |

There is deliberately **no generic list of drawing commands**. It would start with lines
and arcs, then need clips, gradients, blur and text, and end as a small, worse Skia.

## Both systems, or it does not build

What must match is what the component **means**. The pixels, the gestures and the haptics are
free to feel at home where they are. Four checks hold the sides together:

| Mistake | Found by | Says |
| --- | --- | --- |
| One system is left out of `drawn` | Rust, whichever system is being built | ``Android does not draw `SeatingPlan`: a component is drawn on both systems, so add `android: "…"` `` |
| A source is there, but draws something else | Rust, the same | ``nothing in ../android/…/SeatingPlanView.kt is a `SeatingPlanDrawing` `` |
| A drawing misses a member, or its data has changed | Swift or Kotlin | The missing member |
| The bindings are older than the library, or newer | The renderer, when the app starts | ``the bindings of SeatingPlan are not those of the Rust library: run `cargo run -p theatre --bin bindings`, then build again`` |

The first two only look for the file and for the name in it. That is enough to stop an app from
growing on one system alone, and the third does the rest when each system is built.

The last one is there because C and JNI do not notice that a function has got other parameters. So
each contract has a **fingerprint**: a hash of its names, its types and their order, without the
comments. The library exports its own, `oxispan_contract_SeatingPlan`, the bindings hold the one they
were written from, and the renderer compares the two before it uses anything of the component.

## A component of your own

1. **Declare it**, as above, and write the geometry as `const fn`s of the same names.

2. **Write the bindings.** Add a binary that calls `oxispan_bindings`, as
   [`bindings.rs`](../../examples/theatre/src/bin/bindings.rs) does, and run it. It writes a C
   header, a Swift file and a Kotlin file. Keep them in the repository, and have Xcode and Gradle
   run the binary before they compile. In Gradle the `dev.oxispan.rust` plugin does it, when
   `rust { bindings = "bindings" }` names the binary. With `--check` the binary only says whether
   the files are up to date.

3. **Draw it twice.** `SeatingPlanView` is a `UIView` in Swift and an `object` in Kotlin. Both
   are a `SeatingPlanDrawing`:

   | Member | Does |
   | --- | --- |
   | `show`, `Draw` | Shows the data. The view knows its own height, given its width |
   | `report` | Tells the core what the user did |
   | `partCount`, `part` | What a screen reader can reach |

4. **Register the drawings.** `Drawings.all` is in the bindings and names every drawing that the
   app needs, so one that is missing does not compile.

   ```swift
   @main final class TheatreApp: OxispanApp {
       override var drawings: [any Drawing.Type] { Drawings.all }
   }
   ```

   ```kotlin
   class MainActivity : OxispanActivity() {
       override val drawings get() = Drawings.all
   }
   ```

   In Xcode, the header is the app's bridging header.

5. **Put it on a page.** The title is not optional: it is what a screen reader says first.

   ```rust
   section().item(custom("Seats", plan).on_event(choose))
   ```

`plan` is a signal or a closure that gives a `SeatingPlan`, and `choose` receives a
`SeatingPlanEvent`. A page still says only what it means, with no angles and no colours.

## What crosses

A component is a node of kind `Custom`. Its data crosses whole when any part of it changes, and
not at all when none does. Its events come back typed. The bytes are in the
[protocol](protocol.md#custom-components).

Values describe themselves, so a renderer without a screen can show a component it knows nothing
about:

```text
Custom "Seats" SeatingPlan [[["A1", yes], ["A2", yes], … 40 in all], 8, []]
```

## Geometry

Native code calls Rust, on its own frame clock. Rust never pushes frames. Each function becomes a
C function, `oxispan_SeatingPlan_place`, with a typed one in front of it in Swift and in Kotlin.

A geometry function is a **`const fn`**, and the compiler refuses any other. So nobody has to
promise that it is pure: a `const fn` cannot allocate, lock, do I/O or read a clock. It can still
be slow, or panic, which stops the app: keep it total.

- Its numbers come in as numbers, or as slices that belong to the caller.
- What it writes goes into a buffer of the caller's, who can keep it from one frame to the next.
- Its name is one word, because JNI spells `_` in another way.
- No argument has the name of its function.

In Kotlin the buffers are `Numbers`, outside the Java heap, so nothing is copied on the way. A
line is read off the wire straight into one.

## Accessibility

It is part of the contract, not something added later. The word after `spoken` says what the
component is for whoever cannot see it:

| | Is | VoiceOver and TalkBack |
| --- | --- | --- |
| `parts` | Several things, such as seats | Find each one by touch, and do what it does |
| `values` | One thing with many values, such as a line | Go through them with a swipe up or down, as with a slider |

The drawing gives the words and the place of each part, and the renderer does the rest, the same
for every component. On iOS a component can also be heard: `audioGraph` describes it to
VoiceOver. Android has nothing like it.

On Android each of the `parts` is a node of its own, always there: fine for hundreds, not for
thousands.

A component that reaches a screen reader as a picture is not finished.

## In the framework or in the app?

Nothing that draws belongs to Oxispan: every pixel, touch and movement comes from a component
whose look and behaviour Apple or Google decided
([decision 10](../decisions/0010-oxispan-draws-nothing.md)). What an app needs and no system
has, such as a chart or a gauge, is a custom component of that app. The contract is the same:
the chart and the seating plan of the example use nothing that an app cannot use.
