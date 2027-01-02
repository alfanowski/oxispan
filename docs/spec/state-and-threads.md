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
| Where it keeps them | the activity's saved instance state `Bundle`, under `dev.oxispan.kept` | an `NSUserActivity` in the scene session's restoration activity, `userInfo["kept"]`, not eligible for Handoff |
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

`oxispan-dev` builds the app with `cargo rustc --lib --crate-type cdylib`, starts
itself again as a child that loads that library through the `loader` feature of
`oxispan-ffi`, and watches every file cargo's dep-info names by looking every
50 ms. With no renderer connected, a save only builds the library; the next
renderer starts from the newest build.

With `--android <package>` it also joins one Android device: it needs the debug
build of the package installed. It first asks the phone which activity the
package's launcher opens, with `cmd package resolve-activity --brief`, and takes
the last non-empty line only when it is the package followed by a class name of
letters, digits, `_`, `.` and `$`; a debug build with an `applicationIdSuffix`
therefore works, and anything else stops saying the package is not on the device
or has nothing its launcher can open, so install its debug build. That happens
before any port is touched or the app is stopped. It then removes any reverse
port it remembers leaving for this serial and package, in one small file under
the cargo target directory, before making `adb reverse` for its own port; a
port not in that file is never touched, and a failed removal is ignored. It
writes its port there after the reverse and, if starting the app fails, removes
both port and file; a missing or unreadable file means nothing to remove, and a
failed write is ignored. It then stops the app and starts the resolved activity
with one extra, `dev.oxispan.dev`, holding `<port>:<64 lowercase hex digits>`,
quoting the component for the phone's shell. Without that extra a debug app runs
its own core, as a release build always does. There is no signal handler: a
Ctrl-C leaves this run's reverse on the phone until the next start for the same
serial and package removes it. More than one connected device stops with a
sentence naming `ANDROID_SERIAL`. The secret is on the device's command line for
a moment, in the `am start` call and in the app's intent. That is acceptable
because it only opens a port of this computer, for this run, and only debug
builds read it.

With `--ios <bundle>` it joins one booted iOS simulator through `xcrun simctl`:
the debug build of the bundle has to be installed, and `simctl launch
--terminate-running-process` starts it with `SIMCTL_CHILD_OXISPAN_DEV` holding
`<port>:<64 lowercase hex digits>`, which the app reads as `OXISPAN_DEV`. The
secret is in the launched app's environment, not in its arguments, for the same
reason and with the same limits. More than one booted simulator stops with a
sentence naming `IOS_SIMULATOR`; no booted simulator, or a named one that is not
booted, stops with a sentence that says a real iPhone cannot reach this
computer's `127.0.0.1`. A real iPhone is not supported for that reason: it
cannot reach this computer's loopback address.

To see a save reload the notes app on a simulator, run
`tools/reload-ios "<simulator>" <directory>`. It boots the named simulator if it is not booted,
builds and starts only `ReloadTests/testASaveReloadsTheApp`, and starts the tool with
`--ios dev.oxispan.notes` when the test is ready. The test, skipped without the variable the
script passes, edits the notes source itself; the script puts the source back and stops what it
started whatever happens, and shuts the simulator down only if it booted it. On failure the
directory keeps the tool's log, a screenshot and the app's log.

A renderer gets a core for as long as that connection lives. A good hello starts
a new core from the last kept bytes, with node ids and batch numbers from 1, and
the ids, batch numbers and tree belong to that connection. When its renderer
leaves, its core is asked for its kept bytes and stopped. There is no history
replayed to a later renderer.

When a new library is built while a renderer connected, its child process loads
the library and says it is ready while the old core keeps answering. Only then
is the old core asked for its kept bytes and stopped, and the new core starts
from them. A library that does not load leaves the old core running, as a failed
build does: cargo's message is shown, and the old app stays as it is. A core
that stops says why on the terminal; the next save starts another. Kept bytes
are saved twice on every reload: when the change is noticed, in case the core
dies, and again at the swap. A save costs about 15 µs.

**Ids and the splice.** Each core counts its ids from 1, so `oxispan-protocol`
moves every id of a batch into the renderer's range and brings an event for the
current core back to its local id. An event for an earlier core reaches nobody.
Ids never wrap; running out ends the session with a sentence. The first batch of a
new core becomes one ordinary batch: `Remove` for what the old tree had under the
root, then the new tree with its moved ids. The renderer sees no difference, and
whatever the old page had open ends as it does when a page goes. Batch numbers go
on across cores of one connection without a gap.

**The wire to a renderer.** The tool listens on TCP `127.0.0.1` only, on a port it
prints on standard error with a fresh 32-byte secret:

```text
oxispan dev: listening on 127.0.0.1:54321 secret <64 hex digits>
```

The newest renderer with the right secret takes the place of the one before, so
a restarted app does not wait for a dead socket to be noticed. Until its secret
is right a connection holds nothing and keeps nobody out; at most 16 unproven
connections are kept, the oldest closed when another arrives. The renderer
speaks first. Its hello is the 32 raw secret bytes, then `WIRE_VERSION` as one
byte, then a little-endian `u16` count of contracts and, for each, a little-endian
`u16` name length, the UTF-8 name and the little-endian `u64` fingerprint of its
bindings. A wrong secret closes the connection without a word, and the secret is
compared in constant time before anything after it is read. The whole hello has
one 5 second deadline, not one for each read. A wrong version or contract gets
one framed answer with payload byte 1 followed by a UTF-8 sentence naming what to
run and that the app is rebuilt in Android Studio or Xcode, then the connection
closes. A good hello gets one framed answer with payload byte 0 and nothing else.
The answer byte says without guessing that a frame is a sentence and not a batch.
Contracts are asked of the loaded library before its core starts, so nothing
starts for a refused renderer. After a good answer both ways are frames: a
little-endian `u32` length, at most 16 MiB, then those bytes unchanged (a batch
one way, an event the other). A frame over the limit closes the connection. A
write to a renderer that does not read within 500 ms fails, disconnects it, and
says so on the terminal, so a phone stopped in a debugger cannot hold up the
session.

**Android.** All of this is in `platforms/android/src/debug/kotlin`; a release build has no
development code at all, and its one opener of that name is `::Core`. The activity asks that opener
with its intent and knows nothing else. An extra that is there but cannot be read says so and does
not fall back to the app's own core. `DevLine.kt` speaks the hello and frames, with no Android type
in it, so a plain JVM test drives it over a real socket. Its `readFrame` gives the payload or null
at a clean end, and everything else, a refusal included, is an `IOException` carrying the sentence;
it checks a frame's length before allocating the payload. `DevCore.kt` is the `Link`: it reads and
decodes batches on a thread of its own, applies them on the main thread as `Core` does, and sends
events through an ordered queue on a sender thread so the main thread never blocks. `save()`
returns null: in development the state lives in the tool. When the connection ends (a refusal, the
tool gone, a bad frame) the screen stays as it is and the sentence goes to the log and to a
`Toast`; nothing crashes and nothing is retried, because running the tool again starts the app. An
activity that the system recreates finds the same extra and connects again; if the tool is gone it
says so.

**iOS.** The same wire and answer byte are in `platforms/ios/Sources/Oxispan/Dev.swift`, all inside
`#if DEBUG`: `DevWire` speaks the hello and frames, `DevLine` reads a frame only after checking its
length against the limit, and `DevCore` is the `CoreSink`. It runs one structured task that reads
and writes through an `AsyncStream` of events, and the task holds the sink only weakly, so dropping
the sink closes the socket; cancelling is never reported as a failure. `openCore` in `Core.swift`
is the one place that chooses between it and `Core`; the renderer knows nothing else, and only a
debug build reads the environment. Network.framework is the transport: one send and one receive
stream per connection stay ordered, and `NWConnection` is
`Sendable`, so there is no lock or thread of its own and the main thread only waits in suspension.
The answer has the same 10 s limit as Android for the same reason. `save()` returns null, and the
scene's kept bytes are neither used nor overwritten with an empty activity: when a save is null,
`stateRestorationActivity` keeps the scene's previous activity. An unreadable `OXISPAN_DEV` says so
and does not fall back to the app's own core. When the connection ends the screen stays as it is
and the sentence goes to `os.Logger` (subsystem `dev.oxispan`, category `dev`); there is no alert or
view of ours, and nothing is retried because running the tool again starts the app.

**Custom components in development.** The hello carries every entry of `Drawings.all` with the
name and bindings fingerprint of its component, so the tool refuses an app whose bindings do not
match the Rust library. On iOS the fingerprint is `Shown.origin.bindings`, and
`Drawing.checkOrigin` stays as it was. Geometry still comes from the app's own library (`.so` on
Android, `.a` on iOS). A change to a geometry function needs the app built and installed again,
because the tool rebuilds only its computer-side library. A change to the component declaration or
a geometry signature also needs `cargo run -p <app> --bin bindings` and an app rebuild, or the tool
refuses the hello with the contract sentence.

**What has run.** The computer's side has been run with the headless renderer in tests and over
the real socket. The tool's `adb` calls were tried against a fake `adb`, and its `xcrun simctl`
calls against a fake `xcrun`, that answer each case. On Android, `DevLineTest` runs on the plain JVM
over a real socket: the hello bytes, frames split one byte at a time, a length over the limit, a
refusal, the end of the stream, and a thousand events leaving in order. `tools/reload-android` runs
on the emulator in CI. On iOS, `tools/reload-ios` runs on a simulator in
CI, and `DevTests` covers what it cannot: the same vectors from
`tools/dev/vectors/dev.txt`, frames one byte at a time and cut in the length or payload, a length
over the limit refused before allocating, a refusal including an empty one, a clean end in memory
and on a real socket, a refused port, a batch after the answer wait, cancellation, a thousand events
in order over a real socket, and the development sink's drop, failure, timeout, nil save and
unreadable value cases. `tools/typecheck-ios` checks the package with and without `-DDEBUG`, and
that the release module has no development types. No physical phone has connected to the tool yet.

**Measured on this Mac, with the headless renderer.** Twenty title edits of a
small test app, one after the other, at 1-minute load 2.5. The gap is from the
last event the old core answered to the first batch of the new one, while
events keep being sent during the reload:

| 20 reloads, ms | Median | Worst |
| --- | ---: | ---: |
| Gap, old answer to first new batch | 3.6 | 3.7 |
| Noticing the save (50 ms poll) | 27 | 36 |
| Cargo (`cargo rustc`, cdylib, debug) | 136 | 145 |
| New process, load, first batch | 184 | 232 |
| **From save to applied** | **352** | **395** |

Then twenty title edits of `notes`, its page title in the source, from save to
applied, at 1-minute load 2.5:

| 20 reloads of `notes`, ms | Median | Worst |
| --- | ---: | ---: |
| Noticing the save (50 ms poll) | 33 | 55 |
| Cargo (`cargo rustc`, cdylib, debug) | 217 | 223 |
| New process, load, first batch | 210 | 290 |
| **From save to applied** | **469** | **527** |

Nearly all of the load row is macOS checking a library it has not seen before.
The tests build the app in a temporary copy of the workspace and run the real
tool and real socket; run them with
`cargo test -p oxispan-dev --test reloads -- --ignored --nocapture` (about 9 and
12 s on a quiet Mac).
