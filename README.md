<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/figures/hero-dark.svg">
    <img src="docs/figures/hero-light.svg" alt="ferrux" width="100%">
  </picture>
</p>

<h3 align="center">Say what it means. Each platform falls into line.</h3>

<p align="center">
  Apps in Rust, drawn by real UIKit and real Jetpack Compose.
</p>

<p align="center">
  <a href="#how-it-works">How it works</a> &nbsp;&nbsp;
  <a href="docs/spec/README.md">Specification</a> &nbsp;&nbsp;
  <a href="docs/decisions/README.md">Decisions</a> &nbsp;&nbsp;
  <a href="docs/roadmap.md">Roadmap</a>
</p>

<br>

Bring a magnet near iron filings and nobody has to place them one by one. Ferrux works
like that. You describe a page by its meaning, once, and each system arranges itself around
it with its own components, its own motion, its own manners.

```rust
page("Notes")
    .action(action("Add", add).symbol(Symbol::Add).role(Role::Primary))
    .content(
        list(&notes, |note| note.id, note_row).otherwise(
            empty("No notes yet"),
            failed("Couldn't load your notes", action("Try again", reload)),
        ),
    )
```

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/figures/platforms-dark.svg">
  <img src="docs/figures/platforms-light.svg" alt="The same page on iOS and on Android. The primary action becomes a bar button on one and a floating button on the other." width="100%">
</picture>

No padding, no fonts, no colours, and [no way to add them](docs/decisions/0002-no-graphic-parameters.md).
Forget to say what an empty list shows, and it does not compile.

> [!IMPORTANT]
> **You cannot build an app with this yet.** The Rust core works and is tested. The iOS and
> Android renderers are not written.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/figures/turn-dark.svg">
  <img src="docs/figures/turn-light.svg" alt="A tap on Add reaches the core as a 3 byte event. The handler, the signal and the effect run on the core thread, and 4 changes in 32 bytes come back. The main thread keeps drawing frames throughout." width="100%">
</picture>

**Rust decides, native touches.** State and logic live on their own thread. Scrolling,
gestures, animation and the text being typed belong to the system, and by design never wait
for Rust.

**Only what changed travels.** Each property knows which state it reads, so there is no
tree to compare:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/figures/change-dark.svg">
  <img src="docs/figures/change-light.svg" alt="Changing one row sends 15 or 16 bytes whether the list has 10 rows or 10,000. Sending the whole page again would take 368,335 bytes at 10,000 rows." width="100%">
</picture>

These are sizes, not speed: nothing has run on a phone, so there is no speed to claim. The
[roadmap](docs/roadmap.md) says what will be measured, and which results would end the
project.

**Custom components think in Rust and draw in native.** A chart's scales and geometry are
written and tested once. Its pixels, gestures and accessibility are Swift and Kotlin, so it
feels right on both. [How that will work](docs/spec/custom-components.md).

## The elements

Everything is made of 21 components. One is admitted only if both systems already have their
own.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/figures/components-dark.svg">
  <img src="docs/figures/components-light.svg" alt="The 21 components in five families: structure, content, input, actions and states. The 12 that work in the core are filled." width="100%">
</picture>

## Try it

With Rust 1.90 or later:

```sh
git clone https://github.com/alfanowski/ferrux.git && cd ferrux
cargo run -p notes
```

A small notes app starts without a screen, and prints what a renderer would build and what
every change costs:

```text
── One of them changes · 1 op, 15 bytes
App
  Stack
    Page "Notes"
      Action "Add" [Add] (Primary)
      List
        Row "Shopping list" · 32 words ›
        Row "Packing" · 50 words ›
```

## Find your way

```text
ferrux
├── crates
│   ├── ui          the components: what an app imports
│   ├── core        signals and effects
│   ├── protocol    what crosses to the renderers
│   └── headless    the reference renderer, without a screen
├── platforms
│   ├── ios         UIKit: not started
│   └── android     Jetpack Compose: not started
├── examples
│   └── notes       the app above
├── docs
│   ├── spec        precise enough to write a renderer from
│   ├── decisions   why it is this way, and what would change our mind
│   └── roadmap.md
└── tools
    ├── check       everything CI checks, in one command
    └── figures     draws the pictures on this page from the real code
```

## Is it for you?

**Yes**, if you want an app that feels at home on each system, with its state and logic in one
place, and you can wait.

**No**, if it has to look the same everywhere, or lives in custom layouts. Flutter does the
first very well, and native code the second.

Others are on this road. [Crux](https://github.com/redbadger/crux) shares the logic and leaves
you the interface. [WaterUI](https://docs.rs/crate/waterui),
[NativeKit](https://github.com/nativekit-rs/nativekit) and [RealNative](https://realnative.dev/)
go from Rust to native components too. [Valdi](https://github.com/Snapchat/Valdi) does it from
TypeScript. Go and look at them.

## Contributing

At this stage a good argument against a [decision](docs/decisions/README.md) is worth more than
a feature. [Here is how](.github/CONTRIBUTING.md).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option. Contributions are accepted
under the same terms.
