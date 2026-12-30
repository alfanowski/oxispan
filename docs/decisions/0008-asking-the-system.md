# 8. Asking the system for something

**Status:** accepted, December 2026

## Context

About twenty catalogue words are the same interaction: an action asks the system for something,
the system shows its own screen, and one answer comes back. Without a shared shape each would
add its own state, its own event and its own way of carrying files, and each would find its own
way to leak a file or crash on a missing usage description.

Linking PassKit, Contacts, EventKit and the rest also costs an app in App Store review even
when no page uses them. Most apps need only a few of those frameworks.

## Decision

One shape, `ask`, builds an ordinary `Action` with a child `Ask` node carrying a small typed
request. A request is a `Request<A>`: its wire request, the type of its answer, and the kind of
action it makes. One private trait reads `A` from an `Answer` for `()`, `File`, `Vec<File>`,
`Contact`, `Place` and `Credential`. Each word is a short function; only `share`,
`compose_mail`, `compose_message` and `add_event` have a builder. The outcome is `Done`,
`Cancelled` or `Refused(Denied | Unavailable | Failed)`. Requests that only iOS has carry that
in their type, so `ask` returns `OnlyOn<Action>` for them without a different signature. The
renderer handles the system screen completely and answers once with an `Answered` event; the
app keeps no state while it is open. The wire tags are `Kind::Ask = 60`, `PropKey::Request =
50` and event tag 30, with closed request and answer payloads. Messages carry no artificial
length or count limits: both sides are one process, and readers bound every length by the bytes
that are left. Only what has no meaning is refused, such as a place off the earth, a media
limit of zero, or an event that ends before it starts.

`sign_in` takes the nonce the app chose and returns the credential with its token and, when the
system gives one, its authorization code. On iOS it uses Apple's own button wherever the action
appears, in the bar and in a section alike; on Android it uses Credential Manager with Google's
button flow (`GetSignInWithGoogleOption`), reads the app's server client id from manifest
meta-data, identifies the account by the unique id in the ID token's payload, and leaves the
authorization code absent because Google gives an ID token instead; the app's server still has
to verify that token. `pick_contact` carries phone numbers and postal addresses;
`show_contact` asks for contacts access before reading the card on iOS, while on Android it
opens the system card by the contact's lookup key without asking and `pick_contact` uses the
Android 17 Contact Picker or, on older systems, the phone-row picker without `READ_CONTACTS`.
`add_event` carries the title, start, end and notes instead of opening an empty editor.
`take_photo` and `edit_video` answer with one `File`; only requests that can return several do.
Android answers `Nothing` for screens that cannot report whether the user finished, never an
invented `Cancelled`.

**Payment is deliberately absent.** `pay` used to answer `Done` after the sheet authorized a
payment, throwing the `PKPayment` away and telling the app to deliver the goods when no money
had moved. A real payment is not one answer: the token has to go to a server, the server has to
decide and settle, and its verdict has to come back to the still-open sheet. That is a
request-and-verdict conversation of its own, so `pay` is removed from Rust, the wire and Swift
and the catalogue keeps it as not done.

Files are copied or moved by the renderer into a Oxispan directory inside the temporary directory
on iOS or the cache directory on Android and arrive as paths with content type and original name,
never as bytes in an event. A file the system already copied for us (`asCopy: true`) is moved,
not copied again. JPEG encoding of a whole scan and file copies happen off the main thread. On
Android names and sizes from another app's provider are untrusted and never build a path, and
the library's own `FileProvider` exposes only that directory. For `share`, `preview` and
`add_pass`, a file already in that directory is used as it is and any other file is copied into
it off the main thread keeping its name aside; the receiving app sees the original name through
the `FileProvider`'s display name parameter, never the unique name on disk. The app owns a file
from the moment it receives it. The core deletes files of answers it cannot deliver (wrong
shape, removed page, gone runtime), and the renderer clears the directory at the next start. The
full rules are in [the system specification](../spec/system.md).

Before presenting on iOS, the renderer checks the needed usage description in `Info.plist`; a
missing one answers `Refused(Unavailable)` and logs the exact key instead of crashing. On Android
the library adds no permission of its own; when an app declares `CAMERA`, `take_photo` asks for
it through the same session before opening the camera, and a no is `Refused(Denied)`. The
renderer owns the open session by node,
from the tap to the answer; a second tap meanwhile does nothing, and a dismissal of any kind is
one `Cancelled` answer handled in one place for every screen, with no associated objects.
Presenting on a controller that already presents answers `Refused(Unavailable)` rather than
doing nothing. On Android the session outlives the activity in the renderer's view model, its
pending result is registered with `ActivityResultRegistry` under a key made from the node, not
the instance, and is registered again when the activity is made again; an answer nobody waits
for discards its files.

One `Module`/`Registry` pair serves every optional screen on each system: the Swift package has
a `Module` protocol and each app names its modules in `OxispanApp.modules`; the Android library
has a `Module` interface and each app names its modules in one overridable `modules` line of
`OxispanActivity`. Each renderer creates its own `Registry` from them; there is no global state
and no `install()`. Each module is asked in turn whether it has a screen for a request and
answers `nil` or null when it does not. The same registry holds the view words' composables on
iOS and takes the same registrations on Android as the views arrive. On iOS UIKit is always
linked, so the screens that need only UIKit live in the core target; every other framework
family is an optional product. On Android the core library carries the screens that need neither
Play services nor an extra permission, and ML Kit scanning and Google sign-in are optional
Gradle modules. Without the product or module, its requests answer `Refused(Unavailable)`, and
its framework is never linked. Collaboration, shared albums, games, identity and music
subscription are left out because they need objects of the app's own.

## Costs

- One more child node and event to decode. With limits gone, memory spent reading a message
  follows the size of the message itself.
- A renderer that wants an optional family must ship its product or module and name it in
  `modules`.
- Copying or moving picked files costs disk and a cleanup pass at every launch.
- A wrong-shaped success payload becomes `Refused(Failed)` rather than a renderer bug the core
  can point at.

## What would change our mind

If apps mostly link most families anyway, the package split stops paying for itself. If system
screens start returning structured data beyond the six answer payloads, those payloads grow
instead of being smuggled through files. `pay` returns when a design can keep a sheet open
across the server's verdict.
