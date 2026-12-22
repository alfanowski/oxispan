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
| `Views` | The registry optional frameworks register their cell with |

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

## Checked

`tools/check-ios` uses the app as a person would: back swipes, abandoned ones too, typing, a
sheet dragged away, every control in the settings.

## Optional frameworks

WebKit, AVKit, MapKit, LinkPresentation and PencilKit live in optional targets of the package.
An app imports and registers only the ones its pages use; an app that does not use one never
links it:

```swift
import Ferrux
import FerruxWeb

@main final class NotesApp: FerruxApp {
    override init() {
        WebViews.register()
        super.init()
    }
}
```

Each target registers its cell in `Sources/Ferrux/Views.swift`. The other modules expose
`VideoViews`, `MapViews`, `LinkPreviewViews` and `DrawingViews`.

## Type-check

```sh
dir=$(mktemp -d)
xcrun --sdk iphonesimulator swiftc -typecheck -swift-version 6 \
    -target arm64-apple-ios18.0-simulator -package-name Ferrux \
    -emit-module -module-name Ferrux -emit-module-path "$dir/Ferrux.swiftmodule" \
    -I platforms/ios/Sources/CFerrux platforms/ios/Sources/Ferrux/*.swift
for target in FerruxWeb FerruxVideo FerruxMap FerruxLinkPreview FerruxDrawing; do
    xcrun --sdk iphonesimulator swiftc -typecheck -swift-version 6 \
        -target arm64-apple-ios18.0-simulator -package-name Ferrux \
        -I "$dir" -I platforms/ios/Sources/CFerrux \
        platforms/ios/Sources/$target/*.swift
done
rm -rf "$dir"
```
