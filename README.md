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
  <a href="docs/catalog/README.md">Catalogue</a> &nbsp;&nbsp;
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

### 1. State knows who reads it

A `Signal` holds a value. A property described with a closure becomes an effect, and remembers
the signals it read:

```rust
let count = Signal::new(2);

let title = {
    let count = count.clone();
    move || format!("{} notes", count.get())
};
let add = move || count.update(|count| *count += 1);

page(title).action(action("Add", add))
```

Changing `count` marks one effect, the title. The page is never described again and there is no
tree to compare. Ten changes in one turn still make one batch.

### 2. A turn becomes bytes

The user taps *Add*. The renderer sends three bytes:

```text
01        protocol version
00        Activated
03        node 3, the action
```

The handler runs, the effect runs, and one operation comes back:

```text
01        protocol version
02        batch number 2
01        one operation
01        Set
02        node 2, the page
00        its title
07 33 20 6e 6f 74 65 73        "3 notes"
```

There are five operations in all: `Create`, `Set`, `Clear`, `Place` and `Remove`. No JSON, no
reflection, and no generated code to keep in step. A test holds these very bytes.
[The whole protocol](docs/spec/protocol.md) fits on one page.

### 3. The cost follows the change

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/figures/change-dark.svg">
  <img src="docs/figures/change-light.svg" alt="Changing one row sends 15 or 16 bytes whether the list has 10 rows or 10,000. Sending the whole page again would take 368,335 bytes at 10,000 rows." width="100%">
</picture>

Rows are matched by key, and a row is described again only if its data changed. When a list is
reordered, the longest run already in order stays still and only the others move.

The core does compare the items of a list that changed, one by one: the bytes are constant, that
work is not. And these are sizes, not speed. Nothing has run on a phone, so there is no speed to
claim. The [roadmap](docs/roadmap.md) says what will be measured, and which results would end
the project.

### 4. Each thread owns its things

| | Core thread, Rust | Main thread, UIKit or Compose |
| --- | --- | --- |
| **Owns** | State, logic, the tree of meanings | Views, scrolling, gestures, animation, the text being typed |
| **Never** | Touches a view | Waits for the core |

Signals cannot leave the core thread, and the compiler checks it, so there are no locks. Slow
work goes elsewhere and comes back:

```rust
spawn(
    || std::fs::read_to_string("names.txt"),   // on another thread
    move |file| names.set(parse(file)),        // back on the core thread
);
```

Typing is the classic trap: a late answer from the core must not erase a letter. Each field
counts its own edits, each write carries the count it was based on, and
[a stale write is dropped](docs/spec/protocol.md#text).

## What the compiler will not let you forget

| If you forget | You get |
| --- | --- |
| What a list shows when it is empty, or fails | A compile error |
| What the user can do after a failure | A compile error |
| What a picture shows, for whoever cannot see it | A compile error |
| To stay on the core thread with a signal | A compile error |

## The elements

These 21 components are written and tested in the core:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/figures/components-dark.svg">
  <img src="docs/figures/components-light.svg" alt="The 21 components in five families: structure, content, input, actions and states. All of them work in the core." width="100%">
</picture>

They are the beginning. **The goal is every native component of both systems**, and that list is
not written from memory: 124 views and controllers from the iOS SDK and 219 composables from
Material 3 and Compose Foundation, each with its place in the [catalogue](docs/catalog/README.md).
Together they make 73 words, since many are the same meaning in a different look.

When only one system has a component, its word will ask what to show on the other.
[Ferrux will not guess](docs/decisions/0007-every-native-component.md).

## Your own components

**Rust thinks, native draws.** For what no system has:

| | Written in | How often |
| --- | --- | --- |
| Scales, geometry, state, what a touch means | Rust | Once |
| Pixels, gestures, animation, accessibility | Swift and Kotlin | Once each |

The two sides meet in a typed contract. If one platform is missing, the app does not build. Both
must mean the same thing, and each may feel at home. This part is
[designed, not written](docs/spec/custom-components.md).

## Where it stands

| | |
| --- | --- |
| Signals, effects, the core thread | Written and tested |
| Wire protocol | Written and tested, corrupted messages included |
| First 21 components, in the core | Written and tested |
| Reference renderer, without a screen | Written and tested |
| iOS renderer, in UIKit | Next |
| Android renderer, in Jetpack Compose | Not started |
| The other 52 words | Not started |
| Custom components, hot reload | Designed |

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
│   ├── catalog     every native component, and where it goes
│   ├── spec        precise enough to write a renderer from
│   ├── decisions   why it is this way, and what would change our mind
│   └── roadmap.md
└── tools
    ├── check       everything CI checks, in one command
    ├── catalog     looks for native components we forgot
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
