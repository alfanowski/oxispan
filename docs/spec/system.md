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
nonce the app chose and returns the credential with its token and, when the system gives one,
its authorization code. On iOS, `show_contact` asks for contacts access before reading the
card; on Android it opens the system card without asking. `pick_contact` returns the person's
phone numbers and postal addresses too. `add_event(title, start, end)` carries the title, start
and end, with optional notes.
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

On Android the session lives in the renderer's view model, which outlives the activity. Each
pending activity result is registered with the activity's `ActivityResultRegistry` under a key
made from the `Ask` node's id, not from the activity instance, and is registered again when the
activity is made again; the next instance attaches to the open sessions. A result that arrives
after the process died is discarded, and the next start has already deleted its files. An
answer whose session is gone or was already answered is discarded together with its files, and
a session lets go of its activity when the activity is destroyed. A `Confirm` is asked first; a
tap while the screen is open does nothing.

A `Credential` prints as `Credential { .. }`: neither the token nor the person can end up in a log
by way of `{:?}`.

## Files

Files never cross the wire as bytes. A file answer carries a path, a content type and the
original name. Each copy has a unique name on disk; the path names it, and the original name is
carried separately. The renderer moves or copies each picked file into a directory of Oxispan's
own (`temporaryDirectory/oxispan` on iOS, `cacheDir/oxispan` on Android) and sends its path in
the answer. A file the system has already copied for us (`asCopy: true`) is moved, not copied
again. A photo taken with the camera is named `photo.jpg`; the unique name is the one on disk.
JPEG encoding of a whole scan and file copies happen off the main thread.

On Android a name or size coming from another app's provider is untrusted: a copy's path is a
fresh unique name whose suffix comes only from the content type, never from the provider's name
or size. The original name is untrusted on both systems, and the core cuts it down to its last
component before the app sees it: `../settings.json` arrives as `settings.json`, and a name with
nothing left arrives as `file`. A failed copy deletes its partial file and any copies already made for the same answer.
The library declares a `FileProvider` of its own, with authority `${applicationId}.oxispan.files`,
exposing only `cacheDir/oxispan`; sharing, previewing, passes and the camera reach files through
it, and the receiving app sees the original name through `FileProvider`'s display name parameter,
never the unique name on disk. For `share`, `preview` and `add_pass`, a file already in the
directory is used as it is; any other file is copied into it off the main thread, keeping its
name aside, and then shown. The Android renderer never trusts an incoming `Intent` or `Uri`.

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
  before the core starts, the renderer empties its `oxispan` directory once per process: the
  temporary directory on iOS, the cache directory on Android. A process killed between copying
  and delivering, or between delivery and the app moving the file away, leaves its files there
  and they are gone at the next start.

Hence, if the page goes away while a system screen is open, the answer is dropped by the core
and its files are deleted: the listener is gone with the node, and the core's dispatch path is
the only path that hands files to the app. If the process dies before that, the next start
removes them.

## Usage descriptions

On iOS, the system kills an app presented with a missing usage description. Before presenting a
screen that needs one, the iOS handler checks `Info.plist`; if the key is missing or its value
is empty, it writes the exact key to the log, never the request, and answers
`Refused(Unavailable)` without presenting.

| Request | Key |
| --- | --- |
| `take_photo`, `scan` | `NSCameraUsageDescription` |
| `current_location` | `NSLocationWhenInUseUsageDescription` |
| `show_contact` | `NSContactsUsageDescription` |

On iOS, `show_contact` also asks the system for contacts access when the app has not been granted
it yet; a refusal answers `Refused(Denied)`. `pick_media` uses `PHPickerViewController`,
`pick_contact` uses `CNContactPickerViewController` and `add_event` uses
`EKEventEditViewController`, none of which needs a usage description on current iOS.

On Android the library adds no permission of its own and never asks for `READ_CONTACTS`.
`pick_contact` uses the system Contact Picker on Android 17 (API 37) and later
(`ContactsPickerSessionContract.ACTION_PICK_CONTACTS`), requesting the name, phone numbers and
postal addresses; its session URI is read once without `READ_CONTACTS`. On older systems it picks
a phone row (`ACTION_PICK` on `Phone.CONTENT_URI`) and reads that row's name and number without a
permission, adding the person's other numbers and addresses only when the app already holds
`READ_CONTACTS`. A picked contact's identifier is always its lookup key, and `show_contact` opens
the system contact card for that lookup key without asking for contacts access. An app that
declares `CAMERA` in its manifest is asked for it through the same session before `take_photo`
opens the camera; a no is `Refused(Denied)`. An app that does not declare it needs no camera
permission for the capture intent.

## Android screens

Android reports whether the user finished only for the pickers, the camera, the contacts picker
and the scanner. Every screen that returns no result — `share`, `browse`, `compose_mail`,
`compose_message`, `show_contact`, `add_event`, `preview` and `add_pass` — answers `Done(Nothing)`
once it has opened, never an invented `Cancelled`. An intent nobody handles is
`Refused(Unavailable)`.

| Request | Android screen | What comes back |
| --- | --- | --- |
| `share` | `ACTION_SEND` or `ACTION_SEND_MULTIPLE` in a chooser, files through the `FileProvider` | `Nothing` once the chooser opens; `Failed` when there is nothing to share or a copy fails |
| `browse` | `CustomTabsIntent`, `http` and `https` only | `Nothing`; a bad address is `Failed`, no browser `Unavailable` |
| `pick_media` | the photo picker, single or multiple with the limit respected | `Files`, or `Cancelled` when nothing is picked |
| `take_photo` | `TakePicture` into a new file in `oxispan`, after asking for a declared `CAMERA` permission | `File` named `photo.jpg`, or `Cancelled`; `Denied` when the declared permission is refused |
| `pick_file` | `OpenDocument` or `OpenMultipleDocuments` | `Files`, or `Cancelled` |
| `scan` | optional `scan` module: ML Kit document scanner | `Files` named `scan-1.jpg` and up, or `Cancelled`; missing module or scanner is `Unavailable` |
| `compose_mail` | `ACTION_SENDTO` with an encoded `mailto:` address, subject and body | `Nothing` |
| `compose_message` | `ACTION_SENDTO` with encoded `smsto:` recipients and body | `Nothing` |
| `pick_contact` | the API 37 Contact Picker, or a phone row picker on older systems | `Contact` whose identifier is the lookup key, or `Cancelled` |
| `show_contact` | `ACTION_VIEW` of the contact card by lookup key | `Nothing` |
| `add_event` | `ACTION_INSERT` on `CalendarContract.Events.CONTENT_URI` with title, start, end and notes | `Nothing`; the calendar app does not report whether it was saved |
| `preview` | `ACTION_VIEW` of one file through the `FileProvider` | `Nothing`; more than one file is `Unavailable` because `ACTION_VIEW` shows one; `Failed` when there is no file or a copy fails |
| `sign_in` | optional `sign-in` module: Credential Manager with Google's button flow (`GetSignInWithGoogleOption`), the nonce passed through | `Credential` whose identifier is the account's unique id from the ID token (`sub`), with Google's ID token in `token` and no authorization code (`code` is null); missing module or server client id is `Unavailable`; the app's server still has to verify the token |
| `add_pass` | `ACTION_VIEW` of the pass through the `FileProvider`, with its own content type | `Nothing`; no wallet app is `Unavailable`; `Failed` when the pass cannot be copied |
| `define`, `current_location`, `edit_video`, `show_place`, `look_around` | never shown on Android; the page shows their `Elsewhere` | `Refused(Unavailable)` if one reaches the wire |

## Optional products and modules

On iOS, linking PassKit, Contacts, EventKit, MapKit, CoreLocation, PhotosUI, VisionKit,
MessageUI, AuthenticationServices, WebKit, AVKit, LinkPresentation, PencilKit or a similar
framework affects App Store review and the app's privacy manifest. The `Oxispan` target therefore
knows only the request and answer shapes, the `Registry`, the usage check and the file directory,
plus the screens that need only UIKit, which is always linked. Each other framework family is a
separate optional Swift product whose type conforms to `Module` and registers its request handler
or view content into the renderer's `Registry`. An app names the modules it links in
`OxispanApp.modules`; there is one registration for system screens and view words alike. Each
module is asked in turn for a request's screen and answers `nil` when it does not have one; a
request whose family is not linked has no screen and answers `Refused(Unavailable)`, and a view
word whose module is not named stops with one sentence that says to link its module and name it
in `OxispanApp.modules`. The products and an example are in
[`platforms/ios/README.md`](../../platforms/ios/README.md#asking-the-system). `sign_in` uses
Apple's own `ASAuthorizationAppleIDButton` wherever its action appears, in the bar and in a
section alike; the button follows the appearance and is made again when that changes.

On Android the core library carries every screen that needs neither Play services nor an extra
permission; its files go through the core `FileProvider` and `browse` uses Custom Tabs. Two
optional Gradle modules mirror the Swift products: `:oxispan-scan` registers `scan` (ML Kit
document scanner) and `:oxispan-signin` registers `sign_in` (Credential Manager with Google). An
app includes the module it links and names it in one line of `OxispanActivity`:

```kotlin
override val modules: List<Module> get() = listOf(AskScan, AskSignIn)
```

The renderer creates its own `Registry`, each module registers its request handler and will
register its view composables in the same registry, and a request whose module is not linked
answers `Refused(Unavailable)`. An app without either module carries no Play services. `sign_in`
reads the server client id from the app manifest's meta-data `dev.oxispan.server_client_id`; a
missing key logs the key, never the request, and answers `Refused(Unavailable)`. Android has no
special sign-in button requirement. `pay` is not offered
on either system: a payment needs a server round trip and a design of its own
([decision 8](../decisions/0008-asking-the-system.md)).
