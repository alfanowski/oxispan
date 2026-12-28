# State and threads

## Two threads

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../figures/turn-dark.svg">
  <img src="../figures/turn-light.svg" alt="A tap reaches the core as an event and comes back as a batch of changes, while the main thread keeps drawing frames." width="100%">
</picture>

| | Core thread | Main thread |
| --- | --- | --- |
| Runs | State, logic, descriptions | UIKit or Compose |
| Owns | Signals, the tree of meanings | Views, scroll position, text being typed, animations |
| Never | Touches a view | Waits for the core |

The core is single-threaded on purpose. Signals cannot leave their thread, which the
compiler checks, so there are no locks and no half-updated state to see.

`Runtime` owns the core thread. Events that pile up while it works share the next turn.

Slow work goes elsewhere and comes back: `spawn(work, then)` runs `work` on another thread, and
`then` with its result on the core thread. Only `then` can touch signals, and the compiler makes
sure of it.

A panic in `work` loses that work and nothing else. A panic on the core thread ends the process:
a crash is reported and the app starts again, while a screen without its core would stay up and
answer nothing.

## Signals and effects

A `Signal` holds a value. An `Effect` runs again when a signal it read has changed.

- Changing a signal runs nothing. Effects wait for the end of the turn, so ten changes
  give one batch and nobody sees the fifth.
- Setting an equal value wakes nobody.
- An effect follows what its *last* run read. A branch not taken costs nothing.
- Older effects run first. A parent is older than its children, so it can remove one
  before it runs on state that is no longer there.
- Effects that keep waking each other are reported as an error.

There are no derived signals yet. A closure does the same job, and memoising one is
worth adding only when a measurement asks for it.

## Kept state

Some state has to outlive the core and the process. `kept("draft", String::new())` returns an
ordinary `Signal<String>`, with one word more than `Signal::new`:

```rust
let draft = kept("draft", String::new());
```

- **The store owns the value from the first call.** Dismissing the page that asked does not take
  it away; asking again with the same name and type gives the same signal back. A name that
  repeats per item carries the item's key, for example `format!("note/{id}/draft")`.
- **A name has one type in one run.** Asking for the same name with another type is an error of
  the app and panics with the name and both types.
- **The app lets a name go** with `forget(name)`: it is no longer saved, and the next `kept` with
  that name starts from its initial value. Signals already handed out stay usable, but are no
  longer kept.
- **Reading and writing never panic.** A value whose type changed, a name nobody asked for, a
  future version, and bytes cut short or damaged all fall back to the initial value for that name
  only, where the framing allows the other names to survive. Nothing stale is written again: the
  next save contains every name asked for in this core, and only those. `f64` keeps its bits,
  `NaN` and infinities included.

`kept` is a codec of its own, not `Datum` and not part of any component fingerprint. It carries
`bool`, every integer (`u8`–`u128`, `usize`, `i8`–`i128`, `isize`), `f64`, `String`, `()`,
`Option`, `Vec`, tuples up to twelve, and the app's own structs and enums declared with
`kept!` — a declarative macro, with no proc macro involved.

The bytes are a versioned envelope: magic `FRXK`, format version `1`, an entry count, and one
length-framed entry per name holding the UTF-8 name, the UTF-8 Rust type name, and the encoded
value. An entry whose type name does not match the type asking for it is ignored. The format
belongs to the core, not to the screen, and changes only with its version byte.

`App::save` returns the bytes on the core thread after effects have settled;
`App::launch_from(bytes, || ..)` adopts them before the app asks for its signals.
`Runtime::save` asks the core thread for the bytes, after its effects have settled, and returns
them to the caller; `Runtime::start_from(bytes, launch, show)` adopts them before `launch` runs.
The bytes are rendered by the renderer, written atomically to app storage when the app goes to
the background or on a debounced change, and passed back before the next start. The core does
not write files itself.

> [!WARNING]
> These bytes sit on disk in the clear. Do not keep passwords, tokens or other secrets with
> `kept`: they belong in the system credential store, not in app state.

## A turn

1. The renderer dispatches an event, or background work hands over a result.
2. Handlers change signals.
3. Effects run until none is left.
4. The changes leave as one batch. If nothing changed, nothing is sent.

## Lists

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../figures/change-dark.svg">
  <img src="../figures/change-light.svg" alt="Changing one row sends 15 or 16 bytes whether the list has 10 rows or 10,000. Sending the whole page again would take 368,336 bytes at 10,000 rows." width="100%">
</picture>

A list compares items, not views. Items are matched by key; `row` is called again only
for those that changed, and only properties that differ are sent.

This costs one comparison per item each time the list changes. The result is one op, but
finding it still walks the list. Every row is also created up front, even far off the
screen.

**Designed:** the renderer reports the visible range, and the core describes only the rows
around it. The danger is a fast fling: UIKit wants a cell at once, and one that is not
ready is a hole on the screen. The [first milestone](../roadmap.md) measures both ways
before choosing.

## Hot reload

Prototyped, not in the repository yet, and it decides whether anyone enjoys using this.

Pages are already data, so a development build can run the core on the computer and speak the
same protocol to the app. Changing Rust code then replaces only the core: the app stays open and
gets one ordinary batch, which removes the old tree and creates the new one. No code is ever
loaded on the phone, and the renderer does not know that anything happened.

| 20 edits to a page's title, one after the other | Median | Worst |
| --- | --- | --- |
| Cargo | 373 ms | 624 ms |
| New process, up to its first batch | 204 ms | 299 ms |
| UIKit | 52 ms | 91 ms |
| From the save to the screen | 634 ms | 889 ms |

Measured with the notes example as a Mac Catalyst app, on a busy Mac with 10 cores, without the
delay by which the example pretends to load, and without the 25 ms or so it takes to notice a
save. Nearly all of the second row is macOS checking a file it has never run. Simulators, phones
and Android have not been tried.

**Kept state:** `kept` owns the value from the first call and writes versioned, checked bytes;
the same bytes bring the app back after a reload or after the system has killed it. Still to do:
the tool must ask the old core for those bytes before it dies, the renderer must persist them,
and no `ffi` function exposes saving or starting from bytes yet.
