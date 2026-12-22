# iOS renderer

A Swift package that turns the [protocol](../../docs/spec/protocol.md) into UIKit. iOS 18 and
later.

An app needs two lines of Swift, and the rest is Rust:

```swift
import Ferrux

@main final class NotesApp: FerruxApp {}
```

To see one, open `examples/notes/ios/Notes.xcodeproj` and run it. Xcode builds the Rust side by
itself, once `rustup target add aarch64-apple-ios-sim` has been run.

## How it is made

| File | Does |
| --- | --- |
| `Core` | Starts the Rust side and reads its batches, on the core thread |
| `Wire`, `Vocabulary` | The protocol, as Swift types |
| `Tree` | The app as it is now, and who has to hear of a change |
| `Renderer` | Gives each screen its controller, and does what an action asks |
| `TabsController`, `StackController`, `PageController` | One controller for each kind of screen |
| `Cells` | One cell for each kind of item |
| `Ask`, `AskFiles` | The ask shape, its registry, usage checks and file copies |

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

The `Ferrux` target knows only the request shape, the `AskRegistry`, the usage check and the
file directory. Every system family is its own optional product, so an app that does not ask
for photos does not link PhotosUI, PassKit, Contacts, EventKit and the rest:

| Product | Requests | Framework |
| --- | --- | --- |
| `FerruxAskUIKit` | `share`, `take_photo`, `pick_file`, `edit_video`, `define` | UIKit |
| `FerruxAskSafari` | `browse` | SafariServices |
| `FerruxAskPhotos` | `pick_media` | PhotosUI |
| `FerruxAskVision` | `scan` | VisionKit |
| `FerruxAskMessages` | `compose_mail`, `compose_message` | MessageUI |
| `FerruxAskSignIn` | `sign_in` | AuthenticationServices |
| `FerruxAskPasses` | `pay`, `add_pass` | PassKit |
| `FerruxAskLocation` | `current_location` | CoreLocation |
| `FerruxAskContacts` | `pick_contact`, `show_contact` | Contacts, ContactsUI |
| `FerruxAskEvents` | `add_event` | EventKit, EventKitUI |
| `FerruxAskMap` | `show_place`, `look_around` | MapKit |
| `FerruxAskPreview` | `preview` | QuickLook |

An app that wants a family adds that product to its target and calls its `install()` once,
before a page can ask for it:

```swift
import Ferrux
import FerruxAskPhotos

@main final class NotesApp: FerruxApp {
    override func application(
        _: UIApplication,
        didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        AskPhotos.install()
        return true
    }
}
```

A request whose family is not linked answers `Refused(Unavailable)` without presenting
anything. Before presenting a screen that needs a usage description, the presenter checks
`Info.plist`; when the key is missing or empty it logs the precise key and request, and answers
`Refused(Unavailable)` instead of letting the system crash the app.

The `Ferrux` module is type-checked first into a temporary `.swiftmodule`; each optional family
is then checked against it:

```sh
set -e
tmp=$(mktemp -d)
xcrun --sdk iphonesimulator swiftc -emit-module -emit-module-path "$tmp/Ferrux.swiftmodule" \
  -swift-version 6 -target arm64-apple-ios18.0-simulator -module-name Ferrux \
  -I platforms/ios/Sources/CFerrux platforms/ios/Sources/Ferrux/*.swift
for target in FerruxAskUIKit FerruxAskSafari FerruxAskPhotos FerruxAskVision \
  FerruxAskMessages FerruxAskSignIn FerruxAskPasses FerruxAskLocation \
  FerruxAskContacts FerruxAskEvents FerruxAskMap FerruxAskPreview; do
  xcrun --sdk iphonesimulator swiftc -typecheck \
    -swift-version 6 -target arm64-apple-ios18.0-simulator -module-name "$target" \
    -I platforms/ios/Sources/CFerrux -I "$tmp" \
    "platforms/ios/Sources/$target/"*.swift
done
rm -rf "$tmp"
```

## Checked

`tools/check-ios` uses the app as a person would: back swipes, abandoned ones too, typing, a
sheet dragged away, every control in the settings.
