# Asking the system

About twenty words share one shape. An action asks the system for something; the system shows
its own screen; one answer comes back. The request is a child node of the action, the renderer
handles the screen from start to finish, and there is no state in the app while it is open.

## One shape

`ask(title, request, then)` returns an ordinary `Action`, so its symbol, role, enabled state and
confirmation keep working. The confirmation is asked before the request. The request is a small
typed value implementing the sealed `Request` trait, whose associated `Answer` type fixes what
`then` receives:

```rust
ask("Add a photo", pick_media().up_to(5), move |outcome| match outcome {
    Outcome::Done(files) => ..,
    Outcome::Cancelled => ..,
    Outcome::Refused(refusal) => .., // Denied, Unavailable, Failed
})
```

On the wire the action has an `Ask` child carrying the request. The renderer presents the
system screen, and answers once with an `Answered` event whose `id` is the `Ask` node. A
success payload of the wrong shape is refused as `Refused(Failed)`, never guessed; any files it
carried are deleted.

Requests only one system has (`define`, `current_location`, `edit_video`, `show_place`,
`look_around`) return `OnlyOn<Action>`, so the page says what the other system shows. The full
list and its answers are in [the vocabulary](vocabulary.md#asking-the-system).

## Files

Files never cross the wire as bytes. A file answer carries a path, a content type and the
original name. The renderer copies each picked file into a directory of Ferrux's own inside the
temporary directory (`temporaryDirectory/ferrux` on iOS) and sends its path in the answer.

Ownership is explicit:

- **The app owns a file from the moment it receives it** in `Outcome::Done(files)`. The core
  never deletes a delivered file; the app deletes it when it is finished, or copies it somewhere
  it controls if it wants to keep it.
- **An answer that never reaches the app is deleted by the core.** That includes a wrong-shaped
  answer, which the `Ask` listener discards before its callback sees it, and any answer whose
  `Ask` node was removed while its system screen was open. The core thread is single-threaded:
  removing a node drops its `Mounted` and unregisters its listener before any later event is
  dispatched. `Host::dispatch` finds no listener for the removed node, discards the `Answered`
  event and deletes every path in it. If the runtime is already gone when an event is handed
  over, `Runtime::dispatch` deletes its files too. A presenter that fails while copying files
  deletes the partial copies before answering `Refused(Failed)`.
- **What was never delivered, or was left by a crash, is deleted at the next start.** At launch,
  before the core starts, the iOS renderer removes the `ferrux` temporary directory and recreates
  it empty (once per process). A process killed between copying and delivering, or between
  delivery and the app moving the file away, leaves its files there and they are gone at the next
  start.

Hence, if the page goes away while a system screen is open, the answer is dropped by the core
and its files are deleted: the listener is gone with the node, and the core's dispatch path is
the only path that hands files to the app. If the process dies before that, the startup reset
removes them.

## Usage descriptions

The system kills an app presented with a missing usage description. Before presenting a screen
that needs one, the iOS presenter checks `Info.plist`; if the key is missing or its value is
empty, it writes the request and the exact key to the log and answers `Refused(Unavailable)`
without presenting.

| Request | Key |
| --- | --- |
| `take_photo`, `scan` | `NSCameraUsageDescription` |
| `current_location` | `NSLocationWhenInUseUsageDescription` |
| `show_contact` | `NSContactsUsageDescription` |

`pick_media` uses `PHPickerViewController`, `pick_contact` uses `CNContactPickerViewController`
and `add_event` uses `EKEventEditViewController`, none of which needs a usage description on
current iOS.

## Optional Swift products

Linking PassKit, Contacts, EventKit, MapKit, CoreLocation, PhotosUI, VisionKit, MessageUI,
AuthenticationServices or a similar framework affects App Store review and the app's privacy
manifest. The `Ferrux` target therefore knows only the request and answer shapes, the
`AskRegistry` and the file directory. Each system family is a separate optional Swift product
that registers its presenters with the registry. A request whose family is not linked has no
presenter and answers `Refused(Unavailable)`. The products and the launch call are listed in
[`platforms/ios/README.md`](../../platforms/ios/README.md#asking-the-system).
