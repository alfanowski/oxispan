# Android renderer

A Kotlin library that turns the [protocol](../../docs/spec/protocol.md) into Jetpack Compose with
Material 3. Android 8 and later.

An app needs two lines of Kotlin, and the rest is Rust:

```kotlin
import dev.ferrux.FerruxActivity

class MainActivity : FerruxActivity()
```

To see one, open `examples/notes/android` in Android Studio and run it. Gradle builds the Rust side
by itself, once `rustup target add aarch64-linux-android` has been run. For the emulator of a computer
that is not ARM, add `x86_64-linux-android` too: Android Studio says which device a debug build is for,
and on the command line `-Pferrux.abi=x86_64` does. A release is for phones, and all of them are ARM.

**Run on an emulator, not yet on a phone.** CI runs the renderer's own tests there, the example
apps with their Rust, and the debug `notes` app through `ferrux dev` as source files are saved.

## How it is made

| File | Does |
| --- | --- |
| `Core` | Starts the Rust side and reads its batches, on the core thread |
| `Wire`, `Vocabulary` | The protocol, as Kotlin types |
| `Tree` | The app as it is now, as state that Compose observes |
| `Renderer` | Keeps the app while the device turns, and does what an action asks |
| `FerruxActivity` | The theme, and the first composable |
| `Screen` | Tabs, stacks, and the stack a collapsed split shares |
| `Pages`, `Split` | Sibling pages with tabs and a pager, and the adaptive split |
| `Page` | One page, its bar, and its sheets |
| `Content` | What a page holds: one filling view word, or its sections, grids, carousels and pull to refresh |
| `Items`, `Rows`, `Collections` | One composable for each kind of item; rows, grid cells and carousels |
| `Views` | The public descriptions of the view words, and the lifetime of their content |
| `Web`, `WebRule` | The core WebView with its settings, and the navigation rule as a pure function |
| `Pictures` | The one place a row's picture is loaded |
| `Feedback`, `Notice` | Badges and progress; the page's snackbar |
| `Actions` | Actions, menus, confirmations and tooltips |
| `Custom` | The item that holds an app's own drawing, and how it is read aloud |
| `Ask`, `AskFiles`, `AskSystem`, `AskPeople`, `Registry` | The ask shape, its session, its files, the core system screens, and the one registration modules use for screens and view content |
| `custom/Crossing`, `custom/Drawing` | What an app's own drawings and their bindings are made of |

Beside the library there are two more things, each for who needs it:

| Where | What |
| --- | --- |
| `scan` | The ML Kit document scanner, for `scan`, in a module of its own: an app without it carries no Play services for scanning |
| `sign-in` | Google sign-in through Credential Manager, for `sign_in`, in a module of its own |
| `video` | The Media3 Compose video view, for `video`, in a module of its own |
| `map` | The Google Maps Compose map view, for `map`, in a module of its own: the app brings its own Maps API key |
| `plugin` | The Gradle plugin `dev.ferrux.rust`, which builds an app's Rust side and writes its bindings |

- **Bytes are read on the core thread.** The main thread receives changes ready to apply.
- **Each node is observed by itself.** A new title runs again the composables that read that node,
  and no other.
- **Siblings are linked, not indexed**, as in the protocol. Placing a row costs the same in a list
  of ten and in one of ten thousand. A list whose order changed is then copied once per batch, for
  Compose to read.
- **Lists are lazy**, and keyed by node. Every page lays its groups out in one lazy grid, so no
  lazy list is nested in another of the same direction; a stand-in alone in its page fills it in
  one scrollable line.
- **A grid's columns follow the width and the text size.** A carousel is Material's uncontained
  carousel, with cards as wide as a grid cell. Material addresses its cells by index, so a cell's
  state and the visible position do not follow a node when cells move.
- **A row's actions open in Material's menu**, on a long press, or on a tap when the row leads
  nowhere; TalkBack, Voice Access and Switch Access still have each action by name.
- **A page has one notice host**, a Material snackbar above the keyboard and the floating button;
  a sheet's page has its own. Its time comes from the system's recommended accessibility timeout
  and runs only while the app is resumed.
- **A batch is applied in one go on the main thread**, so no frame shows half of it.
- **`Left` is sent when a transition has ended.** A predictive back abandoned half way says nothing.
- **A field is never written to while the input method is composing**, and a write older than the
  last keystroke is dropped.
- **Turning the device keeps the app running.** When Android ends the process, the app starts again
  from Rust, and the state saved by the views is let go: it was kept by node, and the nodes are new.
- **A debug build can run its core on the computer.** With one phone or emulator connected and the
  debug build installed, run from the repository root:

  ```sh
  cargo run -p ferrux-dev -- notes --android dev.ferrux.notes
  ```

  The tool builds the Rust side on the computer, makes `adb reverse` for its port, stops the app and
  starts it with one extra, `dev.ferrux.dev`, holding the port and a fresh secret. Without the
  extra a debug app runs its own core, as a release build always does. Each save shows on the
  device, with the open sheet and the text in it still there. More than one device needs
  `ANDROID_SERIAL`.

  All of this lives in `platforms/android/src/debug/kotlin`; a release build has only `::Core` as
  its opener. `DevLine.kt` speaks the hello and the frames and has no Android type in it, so a
  plain JVM test drives it over a real socket; `DevCore.kt` is the `Link`, reading and decoding on
  its own thread, applying on the main one, and writing queued events on a sender thread so the
  main thread never waits. `save()` returns null: in development the state lives in the tool. When
  the connection ends, a refusal, the tool gone or a bad frame, the screen stays as it is and the
  sentence is logged and shown in a Toast; nothing crashes and nothing is retried, because running
  the tool again starts the app. The secret is on the device's command line for a moment, in the
  tool's `am start` call and in the intent; that is acceptable because it only opens a port of
  this computer, for this run, and only debug builds read it. A debug build adds the `INTERNET`
  permission for this loopback socket.

  `tools/reload-android <directory>` runs this on the connected device in CI: it starts the tool,
  opens the sheet, types half a note, changes the sheet title in the source, checks the new title
  with the draft still there, breaks the source and checks that the app still answers, then mends
  it. It prints the time from the save to the change on the screen as `uiautomator` sees it.
- **A view word in a section has one height from the renderer**, and alone in a filled page it takes
  the whole room, inside the page's padding, without the lazy grid or pull to refresh: the web page
  and the video stay clear of the bars, and the map fills the page and gives the padding to its
  controls. A view that leaves composition or the foreground pauses; one that comes back resumes
  where it was. `LinkPreview` and `Drawing` are iOS words, so their `Elsewhere` child stands for
  them.

## How a component chooses its look

The page says what it means, and the place decides the rest:

| Meaning | Where | Becomes |
| --- | --- | --- |
| `Tabs` | | A navigation bar, or a rail when the window is wide |
| `Action` | On a page, primary | A floating button, hidden while it is disabled |
| | On a page, others | An icon in the top bar. After the third, an overflow menu |
| | In a sheet, primary | A filled button beside the title |
| | In a section | A filled, tonal or outlined button, by role |
| `Confirm` | On an action | An `AlertDialog` |
| `Choice` | In a section | An exposed dropdown menu |
| `DatePicker` | In a section | Its value, which opens Material's dialog |
| `Empty`, `Failed`, `Loading` | Alone on a page | The whole page |
| | Beside other content | An item |
| `Grid` | On a page | A lazy grid; beside sections, its cells share the page's grid |
| `Carousel` | On a page | An uncontained carousel along one line, cards as wide as a grid cell |
| `Pages` | | A primary scrollable tab row under the page bar and a horizontal pager; a swipe is reported once it settles |
| `Split` | Wide | A list-detail scaffold |
| | Collapsed | A stack |
| `Progress` | In a section | A linear bar, its title and percentage spoken together |
| `Web`, `Video`, `Map` | Alone filling a page | The whole page, inside its padding |
| | In a section | The page's width; `Web` and `Map` 4:3, `Video` 16:9 |
| `LinkPreview`, `Drawing` | Anywhere | The child of their `Elsewhere` |
| `Notice` | On a page | A snackbar above the keyboard and the floating button |
| `Badge` | On a row or a tab | The count; zero shows nothing |
| `Tip` | On an action | Material's tooltip, which already gives TalkBack its help |
| `Refresh` | On a collection | A pull-to-refresh box; one pull asks every refreshable collection on the page |

Colours are the user's own from Android 12 on, and Material's before.

## Views

`Web` is in the core library, because `android.webkit.WebView` is part of the system. Its
navigation follows the spec's rule in a pure function over the scheme and host the system parsed:
the address host and the additional hosts stay inside, only http(s) opens, an outside link opens
in the browser only when the navigation carried a gesture, a redirect keeps whether the
navigation it came from carried one, the navigation that loads the app's address may follow any
http(s) redirect and the host where it ends joins the inside ones, and a new window arrives as a main-frame
navigation, so it stays inside when its host does and follows the outside rule otherwise. A form
POST is judged again when its page starts, and stopped if outside, leaving the page where it was.
There is no JavaScript interface, no file or content access, no mixed content and no third-party
cookies; Safe Browsing stays on and a certificate error always cancels: one for the main frame
fails the page, and one for a subresource only cancels that resource. JavaScript itself is on. A
page that cannot load shows the same stand-in as `Failed`, with Refresh; a renderer process that
ends destroys the WebView and shows the same stand-in. Back goes back in the WebView history while
there is any, then leaves the page with predictive back intact. A WebView is destroyed when its
node goes, when the activity is destroyed, and when its renderer process goes; across a turn the
WebView saves and restores its own state, history and scroll.

`persistent` uses WebView's default profile. A non-persistent `Web` gets a profile of its own only
where the installed WebView supports profiles (`androidx.webkit`, `WebViewFeature.MULTI_PROFILE`):
the profile is named for that node, kept while it lives, and deleted when it goes (profiles left by
a killed process are deleted on the next start; the system deletes some profile data
asynchronously). Where profiles are missing, Android has no way to separate one WebView's cookies
and storage from the shared WebView store without clearing what persistent pages use, so Ferrux
leaves the data in the shared store and clears nothing: there a non-persistent page is not private
from persistent ones.

`Video` and `Map` are optional modules:

```kotlin
import dev.ferrux.FerruxActivity
import dev.ferrux.Module
import dev.ferrux.map.MapViews
import dev.ferrux.video.VideoViews

class MainActivity : FerruxActivity() {
    override val modules: List<Module> get() = listOf(VideoViews, MapViews)
}
```

`video` uses Media3's ready-made Material Compose `Player`, with its own slider, times and error
text, not `PlayerView` in an `AndroidView`. A source is an asset in `res/raw`, named as in Rust,
or an http(s) address; an asset name with no file is refused with a log and the shared stand-in. At
the end of a video `Played(false)` is sent, and playing again starts from the beginning. One player
belongs to each node and is released when the node goes; its position is kept when the view leaves
composition and across turns. `Played` is sent only for the user's own play and pause, never for
what the renderer pauses or what ExoPlayer pauses for audio focus or a noisy output, which ExoPlayer
handles.

`map` uses Google Maps Compose. The app brings its own key in its own manifest, inside
`<application>`, as Google requires:

```xml
<meta-data android:name="com.google.android.geo.API_KEY" android:value="..." />
```

Ferrux holds no key, and Google may charge for Maps SDK use. Without Play services or without the
key the map shows the stand-in that says it is not available, from the module's string resource,
and logs what is missing once. Pins are keyed by node; choosing one sends `Activated` every time,
even when it was already chosen; the camera fits the places first with the margin in dp and then
belongs to the user, across turns too. The Maps SDK gives its markers their titles for
accessibility; TalkBack on the pins still has to be tried on a device. Pins are not clustered: Maps
Compose clustering in `maps-compose-utils` draws markers through a second renderer.

Their module projects are `platforms/android/video` and `platforms/android/map`, included by the
app as projects beside the library. A `Video` without the `video` module, or a `Map` without the
`map` module, stops with a message that names the module and the line to write in
`FerruxActivity`.

## Custom components

An app that has [components of its own](../../docs/spec/custom-components.md) adds one line, and a
drawing that is missing does not compile:

```kotlin
class MainActivity : FerruxActivity() {
    override val drawings get() = Drawings.all
}
```

`examples/theatre/android` has both: a seating plan and a chart. The bindings of every app are
in the package `dev.ferrux.custom`, because the names of JNI functions contain it. An app that
shrinks its code has to keep the names of native methods, as the default Android rules do.

In development the hello carries the name and bindings fingerprint of every entry in
`Drawings.all`, and the tool refuses a fingerprint that does not match its Rust library. Geometry
still runs in the app's own `libferrux.so`: a change to a geometry function needs the Android app
built and installed again, because the tool rebuilds only its computer-side library. A change to
the component declaration or a geometry signature also needs
`cargo run -p <app> --bin bindings` and an app rebuild, or the tool refuses the hello.

## Asking the system

The core library carries every ask screen that needs neither Play services nor an extra
permission: `share`, `browse` (Custom Tabs, `http` and `https` only), `pick_media`, `take_photo`,
`pick_file`, `compose_mail`, `compose_message`, `pick_contact`, `show_contact`, `add_event`,
`preview` and `add_pass`. Permissions the app did not declare are never requested: `pick_contact`
uses the API 37 Contact Picker, or a phone row picker on older systems, without `READ_CONTACTS`,
returning the contact's lookup key as identifier, and `show_contact` opens the card for that
lookup key. When the app declares `CAMERA`, `take_photo` asks for it through the session before
opening the camera; a no is `Denied`. Requests only iOS has answer `Refused(Unavailable)`.

Files are copied off the main thread into `cacheDir/ferrux`, emptied when the
process starts. The library's `FileProvider` has authority `${applicationId}.ferrux.files` and
serves only that directory; the receiving app sees the original name through `FileProvider`'s
display name parameter, never the unique name on disk. For `share`, `preview` and `add_pass`, a
file already in the directory is used as it is, and any other file is copied into it off the
main thread keeping its name aside. Names and sizes from another app's provider are never used
to build a path.

Two optional modules answer requests that need Play services, and are named in one line of
`FerruxActivity`:

```kotlin
import dev.ferrux.FerruxActivity
import dev.ferrux.Module
import dev.ferrux.askscan.AskScan
import dev.ferrux.asksignin.AskSignIn

class MainActivity : FerruxActivity() {
    override val modules: List<Module> get() = listOf(AskScan, AskSignIn)
}
```

Their module projects are `platforms/android/scan` and `platforms/android/sign-in`. A request whose
module is not linked answers `Refused(Unavailable)`. `sign-in` uses Google's button flow
(`GetSignInWithGoogleOption`), reads the Google server client id from the app manifest's
meta-data `dev.ferrux.server_client_id` and passes the app's nonce to Google; missing meta-data
logs the key, never the request, and answers `Refused(Unavailable)`. The credential's identifier
is the account's unique id from the ID token's payload, Google's ID token is in `token`, and
there is no authorization code. The app's server still has to verify the token.

## What an app brings

- The Rust side in the package as `libferrux.so`. The plugin does it, once `rust { }` says the name of
  the library: `examples/notes/android/build.gradle.kts` shows how.
- `android:theme="@style/Ferrux"`, so that the window has the right background before the first page.
- Pictures as drawables, with the name they have in Rust. Nothing in Kotlin mentions them, so
  resource shrinking has to be told to keep them.
- The words the system does not lend, in its own languages: `ferrux_back`, `ferrux_remove`,
  `ferrux_dismiss`, `ferrux_actions`, `ferrux_refresh`, `ferrux_bad_address` and
  `ferrux_page_failed`. The `video` and `map` modules carry `ferrux_video_unavailable` and
  `ferrux_map_unavailable` for their stand-ins. The other words that the renderer says come from
  Android and from Material, already translated.

## Versions

`libs.versions.toml` holds the newest stable versions that build against SDK 37.0. Compose 1.13 asks
for 37.1. Material Adaptive Layout 1.3.0 is the newest stable release of that library; it is built
against Compose 1.9 and asks for compile SDK 37.0. Media3 is 1.11.2, androidx.webkit 1.18.0, and
Maps Compose 8.0.0, the newest release built with a Kotlin the module type-checker reads.

The icons are [Material Symbols](https://github.com/google/material-design-icons), under the Apache
License 2.0.

## Checked

`tools/check-android` runs the tests of the wire format and of the tree, then uses the app as a
person would: a predictive back, abandoned and completed, typing, a sheet dragged away, the controls
in the settings. In the theatre it takes a seat, and goes through the values of the chart. CI does
the same on an emulator. Then `tools/come-back-android` does what no test inside an app can: it
types half a note, lets Android close the app from behind, opens it, and looks for the text.
`tools/reload-android` saves a change in the source while the notes app runs and looks for it on
the screen with the sheet and its draft still there.
