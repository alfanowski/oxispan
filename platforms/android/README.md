# Android renderer

A Kotlin library that turns the [protocol](../../docs/spec/protocol.md) into Jetpack Compose with
Material 3. Android 8 and later.

An app needs two lines of Kotlin, and the rest is Rust:

```kotlin
import dev.ferrux.FerruxActivity

class MainActivity : FerruxActivity()
```

To see one, open `examples/notes/android` in Android Studio and run it. Gradle builds the Rust side
by itself, once `rustup target add aarch64-linux-android` has been run.

**Written, not yet built.** Gradle has never built this, and none of it has run. `tools/check-android`
is what will say whether it works.

## How it is made

| File | Does |
| --- | --- |
| `Core` | Starts the Rust side and reads its batches, on the core thread |
| `Wire`, `Vocabulary` | The protocol, as Kotlin types |
| `Tree` | The app as it is now, as state that Compose observes |
| `Renderer` | Keeps the app while the device turns, and does what an action asks |
| `FerruxActivity` | The theme, and the first composable |
| `Screen` | Tabs and stacks |
| `Page` | Pages, sheets, and the lists inside them |
| `Items`, `Actions` | One composable for each kind of item |
| `Custom` | The item that holds an app's own drawing, and how it is read aloud |
| `Ask`, `AskFiles`, `AskSystem`, `AskPeople`, `Registry` | The ask shape, its session, its files, the core system screens, and the one registration modules use for screens and view content |
| `custom/Crossing`, `custom/Drawing` | What an app's own drawings and their bindings are made of |

Beside the library there are two more things, each for who needs it:

| Where | What |
| --- | --- |
| `chart` | The drawing of the `ferrux-chart` crate, in a module of its own: an app without charts does not carry it |
| `scan` | The ML Kit document scanner, for `scan`, in a module of its own: an app without it carries no Play services for scanning |
| `sign-in` | Google sign-in through Credential Manager, for `sign_in`, in a module of its own |
| `plugin` | The Gradle plugin `dev.ferrux.rust`, which builds an app's Rust side and writes its bindings |

- **Bytes are read on the core thread.** The main thread receives changes ready to apply.
- **Each node is observed by itself.** A new title runs again the composables that read that node,
  and no other.
- **Siblings are linked, not indexed**, as in the protocol. Placing a row costs the same in a list
  of ten and in one of ten thousand. A list whose order changed is then copied once per batch, for
  Compose to read.
- **Lists are lazy**, and keyed by node.
- **A batch is applied in one go on the main thread**, so no frame shows half of it.
- **`Left` is sent when a transition has ended.** A predictive back abandoned half way says nothing.
- **A field is never written to while the input method is composing**, and a write older than the
  last keystroke is dropped.
- **Turning the device keeps the app running.** When Android ends the process, the app starts again
  from Rust, and the state saved by the views is let go: it was kept by node, and the nodes are new.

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

Colours are the user's own from Android 12 on, and Material's before.

## Custom components

An app that has [components of its own](../../docs/spec/custom-components.md) adds one line, and a
drawing that is missing does not compile:

```kotlin
class MainActivity : FerruxActivity() {
    override val drawings get() = Drawings.all
}
```

`examples/theatre/android` has one, and a chart. The bindings of every app are in the package
`dev.ferrux.custom`, because the names of JNI functions contain it. An app that shrinks its code has
to keep the names of native methods, as the default Android rules do.

## Asking the system

The core library carries every ask screen that needs neither Play services nor an extra
permission: `share`, `browse` (Custom Tabs, `http` and `https` only), `pick_media`, `take_photo`,
`pick_file`, `compose_mail`, `compose_message`, `pick_contact`, `show_contact`, `add_event`,
`preview` and `add_pass`. Permissions the app did not declare are never requested: `pick_contact`
uses the API 37 Contact Picker, or a phone row picker on older systems, without `READ_CONTACTS`,
returning the contact's lookup key as identifier, and `show_contact` opens the card for that
lookup key. When the app declares `CAMERA`, `take_photo` asks for it through the session before
opening the camera; a no is `Denied`. Requests only iOS has answer `Refused(Unavailable)`.

Files are copied off the main thread into `cacheDir/ferrux`, emptied once per process before the
core starts. The library's `FileProvider` has authority `${applicationId}.ferrux.files` and
serves only that directory; the receiving app sees the original name through `FileProvider`'s
display name parameter, never the unique name on disk. For `share`, `preview` and `add_pass`, a
file already in the directory is used as it is, and any other file is copied into it off the
main thread keeping its name aside. Names and sizes from another app's provider are never used
to build a path.

Two optional modules can be linked by the app, and named in one line of `FerruxActivity`:

```kotlin
import dev.ferrux.FerruxActivity
import dev.ferrux.Module
import dev.ferrux.askscan.AskScan
import dev.ferrux.asksignin.AskSignIn

class MainActivity : FerruxActivity() {
    override val modules: List<Module> get() = listOf(AskScan, AskSignIn)
}
```

The module projects are `platforms/android/scan` and `platforms/android/sign-in`. A request whose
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
- The word for "Back" in its own languages, as the string `ferrux_back`. The other words that the
  renderer says come from Android and from Material, already translated.

## Versions

`libs.versions.toml` holds the newest stable versions that build against SDK 37.0. Compose 1.13 asks
for 37.1.

The icons are [Material Symbols](https://github.com/google/material-design-icons), under the Apache
License 2.0.

## Checked

`tools/check-android` runs the tests of the wire format and of the tree, then uses the app as a
person would: a predictive back, abandoned and completed, typing, a sheet dragged away, the controls
in the settings. In the theatre it takes a seat, and goes through the values of the chart. The
ask wire and session tests live in `src/test` and `src/androidTest` beside them and have not been
run by the agent that wrote them.
