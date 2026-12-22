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
| `Views` | The registry optional frameworks register their content with, and the host of it |
| `Custom`, `CustomCell` | What an app's own drawings are made of, and the cell that holds one |

`FerruxChart` is a library apart, for apps that use the `ferrux-chart` crate. To see it, and a
component of an app's own, open `examples/theatre/ios/Theatre.xcodeproj`.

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

## Custom components

An app that has [components of its own](../../docs/spec/custom-components.md) adds one line, and a
drawing that is missing does not compile:

```swift
@main final class TheatreApp: FerruxApp {
    override var drawings: [any Drawing.Type] { Drawings.all }
}
```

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

Each target registers its content in `Sources/Ferrux/Views.swift`. The other modules expose
`VideoViews`, `MapViews`, `LinkPreviewViews` and `DrawingViews`. Each word's content belongs to
its node, so a reused cell only hosts its view.

## Type-check

```sh
tools/typecheck-ios
```
