# Asking the system

Nineteen words share one shape. An action asks the system for something; the system shows its
own screen; one answer comes back. The request is a child node of the action, the renderer
handles the screen from start to finish, and there is no state in the app while it is open.

## One shape

`ask(title, request, then)` returns an ordinary `Action`, so its symbol, role, enabled state and
confirmation keep working. The confirmation is asked before the request. A request is a
`Request<A>`, the wire request and the type of its answer; a small private trait reads `A` from
an `Answer` for `()`, `File`, `Vec<File>`, `Contact`, `Place` and `Credential`. Each word is a
short function. Required things are parameters: `add_event(title, start, end)` has an optional
`.notes(..)`, `preview(first, rest)` takes at least one file, and `share` starts from one
`ShareItem` before `.text`, `.address` and `.files` add more. `compose_mail` and
`compose_message` build up their optional parts.

```rust
ask("Add a photo", pick_media(5), move |outcome| match outcome {
    Outcome::Done(files) => ..,
    Outcome::Cancelled => ..,
    Outcome::Refused(refusal) => .., // Denied, Unavailable, Failed
})
```

On the wire the action has an `Ask` child carrying the request. The renderer presents the
system screen, and answers once with an `Answered` event whose `id` is the `Ask` node. A
success payload of the wrong shape is refused as `Refused(Failed)`, never guessed; any files it
carried are deleted. Messages carry no artificial length or count limits: both sides are one
process, and every reader checks a length against the bytes that are left. Only what has no
meaning is refused, such as a place off the earth or a media limit of zero.

Requests only one system has (`define`, `current_location`, `edit_video`, `show_place`,
`look_around`) are still passed to `ask`: their request type carries the platform, so `ask`
returns `OnlyOn<Action>` and the page says what the other system shows. `sign_in` takes the
nonce the app chose and returns the credential with its authorization code. `show_contact`
asks for contacts access before reading the card. `pick_contact` returns the person's phone
numbers and postal addresses too. `add_event(title, start, end)` carries the title, start and
end, with optional notes.
`take_photo` and `edit_video` answer with one `File`; `pick_media`, `pick_file` and `scan`
answer with `Vec<File>`. The full list and its answers are in
[the vocabulary](vocabulary.md#asking-the-system).

## Open screens

The renderer owns the open session by `Ask` node, from the tap to the answer. A second tap on
the same action while its screen is open does nothing. The session is kept until one answer
arrives; a presentation dismissed by a swipe or any other way answers `Cancelled` in one place
for every screen. Every screen dismisses before it answers, so the next request can present at
once; an answer that arrives after its session is over is discarded together with its files.
If the controller is already presenting something, the request answers `Refused(Unavailable)`
instead of doing nothing.

## Files

Files never cross the wire as bytes. A file answer carries a path, a content type and the
original name. Each copy has a unique name on disk; the path names it, and the original name is
carried separately. The renderer moves or copies each picked file into a directory of Ferrux's
own inside the temporary directory (`temporaryDirectory/ferrux` on iOS) and sends its path in
the answer. A file the system has already copied for us (`asCopy: true`) is moved, not copied
again. A photo taken with the camera is named `photo.jpg`; the unique name is the one on disk.
JPEG encoding of a whole scan and file copies happen off the main thread.

Ownership is explicit:

- **The app owns a file from the moment it receives it** in `Outcome::Done(file)` or
  `Outcome::Done(files)`. A received file lives until the app starts again, when the renderer
  empties the directory; whoever wants to keep it moves or copies it somewhere it controls
  before then. The core never deletes a delivered file.
- **An answer that never reaches the app is deleted by the core.** That includes a wrong-shaped
  answer, which the `Ask` listener discards before its callback sees it, and any answer whose
  `Ask` node was removed while its system screen was open. The core thread is single-threaded:
  removing a node drops its `Mounted` and unregisters its listener before any later event is
  dispatched. `Host::dispatch` finds no listener for the removed node, discards the `Answered`
  event and deletes every path in it. If the runtime is already gone when an event is handed
  over, `Runtime::dispatch` deletes its files too. A handler that fails while copying files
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
that needs one, the iOS handler checks `Info.plist`; if the key is missing or its value is
empty, it writes the exact key to the log, never the request, and answers `Refused(Unavailable)`
without presenting.

| Request | Key |
| --- | --- |
| `take_photo`, `scan` | `NSCameraUsageDescription` |
| `current_location` | `NSLocationWhenInUseUsageDescription` |
| `show_contact` | `NSContactsUsageDescription` |

`show_contact` also asks the system for contacts access when the app has not been granted it
yet; a refusal answers `Refused(Denied)`. `pick_media` uses `PHPickerViewController`,
`pick_contact` uses `CNContactPickerViewController` and `add_event` uses
`EKEventEditViewController`, none of which needs a usage description on current iOS.

## Optional Swift products

Linking PassKit, Contacts, EventKit, MapKit, CoreLocation, PhotosUI, VisionKit, MessageUI,
AuthenticationServices, WebKit, AVKit, LinkPresentation, PencilKit or a similar framework
affects App Store review and the app's privacy manifest. The `Ferrux` target therefore knows
only the request and answer shapes, the `Registry`, the usage check and the file directory, plus
the screens that need only UIKit, which is always linked. Each other framework family is a
separate optional Swift product whose type conforms to `Module` and registers its request
handler or view content into the renderer's `Registry`. An app names the modules it links in
`FerruxApp.modules`; there is one registration for system screens and view words alike. Each
module is asked in turn for a request's screen and answers `nil` when it does not have one; a
request whose family is not linked has no screen and answers `Refused(Unavailable)`, and a view
word whose module is not named stops with one sentence that says to link its module and name it
in `FerruxApp.modules`. The products and an example are in
[`platforms/ios/README.md`](../../platforms/ios/README.md#asking-the-system). `sign_in` uses
Apple's own `ASAuthorizationAppleIDButton` wherever its action appears, in the bar and in a
section alike; the button follows the appearance and is made again when that changes. `pay` is
not offered: a payment needs a server round trip and a design of its own
([decision 8](../decisions/0008-asking-the-system.md)).
