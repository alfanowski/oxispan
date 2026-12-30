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
| Never | Touches a view | Waits for the core, except up to 1 s when the system asks for saved state |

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
- **The app lets a name go** with `forget(name)`: it is no longer restored or saved, and the next
  `kept` with that name starts from its initial value. Signals already handed out stay usable,
  but are no longer kept.
- **One store belongs to one `App` on its thread.** It is cleared when the app starts and when it
  is dropped; a second live `App` on the same thread is refused. From the moment the
  app is dropped the store is closing, its pages' destructors included: a `kept` asked then starts
  from its initial value and nothing saves it, and a launch is refused until the last destructor
  has finished. A `kept` asked for before the app starts is
  refused when the app launches: ask inside the builder passed to `App::launch` or
  `App::launch_from`.
- **No bytes make reading panic.** A value whose shape changed, bytes cut short or damaged,
  and bytes from another version fall back to the initial value. A name that was saved but never
  asked for waits instead: it keeps its bytes, is not replaced by an initial value, and is saved
  back unchanged. A name whose shape changed is reported once on stderr in a debug build, naming
  it. A value nested deeper than 128 levels is left out on writing, with the same debug report;
  reading applies the same limit. `f64` keeps its bits, `NaN` and infinities included.

`kept` is a codec of its own, not `Datum` and not part of any component fingerprint. It carries
`bool`, every integer (`u8`–`u128`, `usize`, `i8`–`i128`, `isize`), `f64`, `String`, `()`,
`Option`, `Vec`, tuples up to four, the protocol's `Date`, `Time`, `DateTime`, `Moment`, `Color`
and `Coordinate`, and the app's own structs and enums declared with `kept!` — a declarative macro
with no proc macro, which adds no derive to the type. The codec is hidden for `kept!` alone; a
type it cannot express is not a supported case.

Each saved entry carries a 64-bit FNV-1a hash of its value's shape, shared with the contract
fingerprints rather than copied. `Kept` describes its shape from the type's own name
(`stringify!`), its fields' or variants' names in order, and the shape of each field, nested
types included. The stack of open types is keyed by `TypeId`, so two types with one name in two
modules are two types; a type that contains itself through `Vec` or `Option` ends inside its own
description with how many levels up the open type it repeats. Renaming, reordering, adding or
changing the type of a field changes the hash; moving the type to another file does not.

The bytes are one message: magic `FRXK`, format version `2`, then for every entry its UTF-8 name,
8-byte shape hash, 8-byte value length and value bytes, then one 8-byte FNV-1a seal over everything
before it. If the seal is wrong, nothing is restored. This is enough because the bytes are the
app's private state, handed back by the system that kept them; a renderer must never take them
from another app (an Android intent, an iOS link). There are no markers, resynchronisation or
per-entry damage isolation, and no item limit: what passes the seal was written by our own
writer. Reading is still total: slices are checked, nothing is reserved from a count, and no
input panics. Entries restored but not yet asked for are saved back as they came, so a lazy page
is not lost when another page saves first. The format belongs to the core, not to the screen, and
changes only with its version byte.

The sealed message is at most 256 KiB, all entries together. Writing an entry stops at the first
piece that does not fit in the room left. Entries are taken in name order. In a release build an
entry that would take the sealed message over 256 KiB is left out, with its name written to stderr,
and the entries after it are still considered; a debug build panics instead, naming the entry. In a
debug build the first entry that takes the message over 50 KiB is reported with its name and the
total size. No log line ever carries the value. `App::save` takes the app exclusively: call it on
the core thread between turns, never inside `update` or an effect. It flushes pending effects and
returns the bytes of the kept values, leaving out those nested too deep, and in a release build
those over the size limit.
`App::launch_from` adopts them before the builder asks for its signals. `Runtime::save(patience)`
asks the core thread through the queue and returns `Option<Vec<u8>>`: `None` when the core thread
is gone or does not answer within `patience`, so a failed save is never stored as an empty one.
A late answer reaches nobody, and the next save works. A save ends the turn it meets: what came
before it is settled and shown, then the snapshot is taken, then the queue goes on. Called on its
own core thread — inside `show` or the continuation of `spawn` — it panics and says to ask from
another thread. The core does not write files itself.

The renderers ask when the system asks for the app's state, not after each turn. The main thread
waits at most 1 s for the core, with the app already off the screen. When the answer is late, the
renderer keeps the bytes of the save before, if any; the late answer is dropped, and the save
after it works. The bytes are opaque to the renderer.

| | Android | iOS |
| --- | --- | --- |
| Asks when | `onSaveInstanceState`, after `onStop` | `stateRestorationActivity(for:)` |
| Where it keeps them | the activity's saved instance state `Bundle`, under `dev.ferrux.kept` | an `NSUserActivity` in the scene session's restoration activity, `userInfo["kept"]`, not eligible for Handoff |
| Reads them when | `onCreate` reads that one `Bundle` entry before `super.onCreate` and gives it to the renderer | the first `sceneWillEnterForeground` reads `session.stateRestorationActivity` and starts the renderer; Apple says it may not be immediately available at connection, depending on the app's protection class and the device's lock state, and a locked phone has not been tried |
| Killed by the system, then returned | comes back | comes back |
| Swiped away, force stopped | fresh | fresh |
| Rebooted | fresh | comes back from disk; not stated by Apple |
| Crash in the foreground | state lost | state deleted at launch |
| Configuration change | skipped: the `ViewModel` and its core survive; every field settles before a real save | the same window and renderer stay |
| Outside bytes | only `onCreate`'s `Bundle`; never intent extras | only the session's own restoration activity; never `connectionOptions` |

What comes back is every `kept` value, including values that were saved and never asked for yet.
Scroll position, focus, the cursor, open system screens and asks, and any state not declared with
`kept` do not come back; node ids change, so Compose's saved view state is dropped. On Android,
every field settles its typed text before the core saves it. An app that needs a draft larger than
the limit, or one that must survive a crash in the foreground, keeps it in its own files.

> [!WARNING]
> These bytes stay in the system's saved state in the clear. Do not keep passwords, tokens or
> other secrets with `kept`: they belong in the system credential store, not in app state.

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

The computer's side works; neither phone has connected to it yet. Run it from the
repository root:

```sh
cargo run -p ferrux-dev -- notes
```

`ferrux-dev` builds the app with `cargo rustc --lib --crate-type cdylib`, starts
itself again as a child that loads that library through the `loader` feature of
`ferrux-ffi`, and keeps the renderer running. A save in any file cargo's dep-info
names is noticed by looking at those files every 50 ms. The old core is asked for
its kept bytes with `ferrux_save` while the new library is being built, and again
before the swap if it moved; a late or dead old core leaves the last bytes in use.
The new core starts from those bytes. If the build fails, cargo's message is shown
and the old core and app stay as they are. A dead child says why on the terminal;
the next save starts another.

**Ids and the splice.** Each core counts its ids from 1, so `ferrux-protocol`
moves every id of a batch into the renderer's range and brings an event for the
current core back to its local id. An event for an earlier core reaches nobody.
Ids never wrap; running out ends the session with a sentence. The first batch of a
new core becomes one ordinary batch: `Remove` for what the old tree had under the
root, then the new tree with its moved ids. The renderer sees no difference, and
whatever the old page had open ends as it does when a page goes. Batch numbers go
on across cores without a gap.

**The wire to a renderer.** The tool listens on TCP `127.0.0.1` only, on a port it
prints on standard error with a fresh 32-byte secret:

```text
ferrux dev: listening on 127.0.0.1:54321 secret <64 hex digits>
```

It serves one renderer at a time; another connection is closed. The renderer
speaks first. Its hello is the 32 raw secret bytes, then `WIRE_VERSION` as one
byte, then a little-endian `u16` count of contracts and, for each, a little-endian
`u16` name length, the UTF-8 name and the little-endian `u64` fingerprint of its
bindings. A wrong secret closes the connection without a word, and the secret is
compared in constant time before anything after it is read. A wrong version or
contract gets one length-prefixed UTF-8 sentence naming what to run, then the
connection closes. After a good hello both ways are frames: a little-endian `u32`
length, at most 16 MiB, then those bytes unchanged (a batch one way, an event the
other). A frame over the limit closes the connection. After a good hello the tool
replays the session's batches from batch 1, then follows with new ones, so a
renderer that reconnects sees the whole tree.

**Measured on this Mac, with the headless renderer.** Twenty edits of the title in
`examples/notes/src/pages.rs`, one after the other, from the save returning to the
batch applied by the headless renderer:

| 20 reloads, ms | Median | Worst |
| --- | --- | --- |
| Noticing the save (50 ms poll) | 40 | 54 |
| Cargo (`cargo rustc`, cdylib, debug) | 214 | 220 |
| New process, load, first batch | 202 | 279 |
| Send, decode and apply | 0.4 | 0.6 |
| **From save to applied** | **463** | **513** |

Nearly all of the third row is macOS checking a library it has not seen before;
the prototype measured the same 185 ms for a first `dlopen` and 1 ms for a later
one. The test builds `notes` in a temporary copy of the workspace and runs the
real tool and real socket; run it with
`cargo test -p ferrux-dev --test reloads -- --ignored --nocapture` (about 20 s on
a quiet Mac). Both phones are still to connect: nothing here has been tried on a
simulator, an emulator or a device. Kept state across reloads is now asked for
before the old core is replaced; the renderers still save it to the system's
saved state when the app leaves the screen.
