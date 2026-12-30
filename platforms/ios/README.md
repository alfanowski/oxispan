# iOS renderer

A Swift package that turns the [protocol](../../docs/spec/protocol.md) into UIKit. iOS 18 and
later.

An app needs two lines of Swift, and the rest is Rust:

```swift
import Oxispan

@main final class NotesApp: OxispanApp {}
```

To see one, open `examples/notes/ios/Notes.xcodeproj` and run it. Xcode builds the Rust side by
itself, once `rustup target add aarch64-apple-ios-sim` has been run.

## Hot reload

Build and run a debug build on one booted simulator, then from the repository root:

```sh
cargo run -p oxispan-dev -- notes --ios dev.oxispan.notes
```

Each save reloads the app from the core on this computer, keeping the state the tool holds. With
several simulators booted, set `IOS_SIMULATOR` to one's name or UDID. A real iPhone cannot reach
this computer's `127.0.0.1`, so only the simulator is supported. The iOS development connection has
been tested over a socket, not yet with an app on a simulator.

To see a save reload the notes app on a simulator, as a person would:

```sh
tools/reload-ios "iPhone 18 Pro" target/reload
```

It boots the named simulator if it is not booted, builds `NotesUITests`, and runs only
`ReloadTests/testASaveReloadsTheApp`; the test edits the notes source itself while the script
starts `oxispan-dev --ios dev.oxispan.notes` when the test is ready. The source is put back and
everything the script started is stopped whatever happens; on failure `<directory>` keeps the
tool's log, a screenshot and the app's log.

## How it is made

| File | Does |
| --- | --- |
| `Core` | Starts the Rust side and reads its batches, on the core thread |
| `Dev` | Connects a debug app to the dev tool on this computer; absent from release |
| `Wire`, `Vocabulary` | The protocol, as Swift types |
| `Tree` | The app as it is now, and who has to hear of a change |
| `Renderer` | Gives each screen its controller, and does what an action asks |
| `TabsController`, `StackController`, `PageController` | One controller for each kind of screen |
| `Cells` | One cell for each kind of item |
| `NoticeController` | A notice above the keyboard, dismissed by hand or by time |
| `PageChrome` | What every page has around its content: title, actions, search, sheet, notices |
| `PagesController`, `SplitController` | Pages side by side with a page control, and a split with a stand-in |
| `Ask`, `AskFiles`, `AskUIKit` | The ask shape, its files and the system screens that need only UIKit |
| `Registry` | The one registration optional modules use, for system screens and view content |
| `Views` | The protocol and host of a view that an optional module draws |
| `Custom`, `CustomCell` | What an app's own drawings are made of, and the cell that holds one |

To see components of an app's own, the seating plan and the chart, open
`examples/theatre/ios/Theatre.xcodeproj`.

- **Bytes are read on the core thread.** The main thread receives changes ready to apply.
- **Siblings are linked, not indexed**, as in the protocol. Moving a row costs the same in a
  list of ten and in one of ten thousand.
- **A changed row is reconfigured**, never reloaded, so its cell and its animations survive.
- **`Left` is sent when a transition has ended.** A back swipe abandoned half way says nothing.
- **A field is never written to while it holds marked text**, and a write older than the last
  keystroke is dropped.

## How a component chooses its look

The page says what it means, and the place decides the rest:

| Meaning | Where | Becomes |
| --- | --- | --- |
| `Action` | On a page | A bar button. The primary one is prominent |
| | In a section | A row in the tint colour, or red when it destroys something |
| `Confirm` | On an action | An action sheet that springs from the control |
| `Row` | In a list | Title above, detail below |
| | In a section | Title on one side, value on the other |
| `Empty`, `Failed`, `Loading` | Alone on a page | The whole page |
| | Beside other content | An item |

## Asking the system

The `Oxispan` target knows the request and answer shapes, the `Registry`, the usage check, the
file directory and the screens that need only UIKit (`share`, `take_photo`, `pick_file`,
`edit_video`, `define`), because UIKit is always linked. Every other system family is its own
optional product, so an app that does not ask for photos does not link PhotosUI, PassKit,
Contacts, EventKit and the rest:

| Product | Requests | Framework |
| --- | --- | --- |
| `OxispanAskSafari` | `browse` | SafariServices |
| `OxispanAskPhotos` | `pick_media` | PhotosUI |
| `OxispanAskVision` | `scan` | VisionKit |
| `OxispanAskMessages` | `compose_mail`, `compose_message` | MessageUI |
| `OxispanAskSignIn` | `sign_in` | AuthenticationServices |
| `OxispanAskPasses` | `add_pass` | PassKit |
| `OxispanAskLocation` | `current_location` | CoreLocation |
| `OxispanAskContacts` | `pick_contact`, `show_contact` | Contacts, ContactsUI |
| `OxispanAskEvents` | `add_event` | EventKit, EventKitUI |
| `OxispanAskMap` | `show_place`, `look_around` | MapKit |
| `OxispanAskPreview` | `preview` | QuickLook |

The view words draw with frameworks that are optional the same way:

| Product | Words | Framework |
| --- | --- | --- |
| `OxispanWeb` | `web` | WebKit |
| `OxispanVideo` | `video` | AVKit |
| `OxispanMap` | `map`, `pin` | MapKit |
| `OxispanLinkPreview` | `link_preview` | LinkPresentation |
| `OxispanDrawing` | `drawing` | PencilKit |

Every module conforms to `Module` and registers its screens or view content into the renderer's
own `Registry`. An app names the modules it links on `OxispanApp`; there is no global state:

```swift
import Oxispan
import OxispanAskPhotos
import OxispanWeb

@main final class NotesApp: OxispanApp {
    override var modules: [any Module.Type] { [AskPhotos.self, WebViews.self] }
}
```

The renderer asks each module in turn whether it has a screen for a request; a module answers
`nil` when it does not. A request whose family is not linked answers `Refused(Unavailable)`
without presenting anything. Before presenting a screen that needs a usage description, the
handler checks `Info.plist`; when the key is missing or empty it logs the precise key,
never the request, and answers `Refused(Unavailable)` instead of letting the system crash the app.

Run `tools/typecheck-ios` to type-check the core target, every optional target, and the theatre's
drawings, chart test and UI tests.

## Custom components

An app that has [components of its own](../../docs/spec/custom-components.md) adds one line, and a
drawing that is missing does not compile:

```swift
@main final class TheatreApp: OxispanApp {
    override var drawings: [any Drawing.Type] { Drawings.all }
}
```

## Checked

`tools/check-ios` uses the app as a person would: back swipes, abandoned ones too, typing, a
sheet dragged away, every control in the settings.

Each view word's content belongs to its node, so a reused cell only hosts its view. A kind
whose module is not named stops with a sentence that says to link its module and add it to
`OxispanApp.modules`.

## Type-check

```sh
tools/typecheck-ios
```
